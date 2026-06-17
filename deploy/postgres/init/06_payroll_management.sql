-- Migration 06: Payroll Management (PLAYBOOK_PAYROLL_MANAGEMENT)
-- Runs once on hub startup via Docker init scripts. Idempotent (IF NOT EXISTS).

ALTER TABLE employees ADD COLUMN IF NOT EXISTS payroll_clearance_mask BIGINT NOT NULL DEFAULT 1;

-- ① Salary structure templates
CREATE TABLE IF NOT EXISTS salary_structures (
    id          BIGSERIAL PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE,
    basic_pct   NUMERIC(5,4) NOT NULL DEFAULT 0.40,
    hra_pct     NUMERIC(5,4) NOT NULL DEFAULT 0.20,
    special_pct NUMERIC(5,4) NOT NULL DEFAULT 0.30,
    pt_monthly  NUMERIC(10,2) NOT NULL DEFAULT 200.00,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ② Per-employee CTC assignment (versioned; latest effective_from wins)
CREATE TABLE IF NOT EXISTS employee_salaries (
    id             BIGSERIAL PRIMARY KEY,
    employee_id    BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    structure_id   BIGINT NOT NULL REFERENCES salary_structures(id),
    annual_ctc     NUMERIC(14,4) NOT NULL DEFAULT 0,
    effective_from DATE NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(employee_id, effective_from)
);

-- ③ Monthly pay periods
CREATE TABLE IF NOT EXISTS payroll_periods (
    id                   BIGSERIAL PRIMARY KEY,
    period_label         TEXT NOT NULL UNIQUE,
    start_date           DATE NOT NULL,
    end_date             DATE NOT NULL,
    process_mode         TEXT NOT NULL DEFAULT 'auto'
        CHECK(process_mode IN ('auto','manual','hybrid')),
    status               TEXT NOT NULL DEFAULT 'draft'
        CHECK(status IN ('draft','processing','review','approved','releasing','paid')),
    readiness_checked_at TIMESTAMPTZ,
    auto_release_at      TIMESTAMPTZ,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ④ Per-employee pay entries (immutable post-approval via trigger)
CREATE TABLE IF NOT EXISTS payroll_entries (
    id                BIGSERIAL PRIMARY KEY,
    period_id         BIGINT NOT NULL REFERENCES payroll_periods(id) ON DELETE CASCADE,
    employee_id       BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    gross_salary      NUMERIC(14,4) NOT NULL DEFAULT 0,
    basic_pay         NUMERIC(14,4) NOT NULL DEFAULT 0,
    hra               NUMERIC(14,4) NOT NULL DEFAULT 0,
    special_allowance NUMERIC(14,4) NOT NULL DEFAULT 0,
    lop_days          NUMERIC(6,2)  NOT NULL DEFAULT 0,
    lop_deduction     NUMERIC(14,4) NOT NULL DEFAULT 0,
    pf_employee       NUMERIC(14,4) NOT NULL DEFAULT 0,
    esi_employee      NUMERIC(14,4) NOT NULL DEFAULT 0,
    pt                NUMERIC(14,4) NOT NULL DEFAULT 0,
    tds               NUMERIC(14,4) NOT NULL DEFAULT 0,
    net_salary        NUMERIC(14,4) NOT NULL DEFAULT 0,
    prev_net_salary   NUMERIC(14,4),
    variance_pct      NUMERIC(8,4),
    anomaly_flags     TEXT NOT NULL DEFAULT '',
    readiness_score   INTEGER NOT NULL DEFAULT 0,
    status            TEXT NOT NULL DEFAULT 'draft'
        CHECK(status IN ('draft','reviewed','approved','paid')),
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(period_id, employee_id)
);

-- Prevent UPDATE/DELETE on approved/paid entries (immutability gate)
CREATE OR REPLACE FUNCTION payroll_entries_immutability() RETURNS TRIGGER AS $$
BEGIN
    IF OLD.status IN ('approved','paid') THEN
        RAISE EXCEPTION 'payroll_entries: locked — period is % (immutable)', OLD.status;
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_payroll_entries_immutable ON payroll_entries;
CREATE TRIGGER trg_payroll_entries_immutable
    BEFORE UPDATE OR DELETE ON payroll_entries
    FOR EACH ROW EXECUTE FUNCTION payroll_entries_immutability();

-- ⑤ Manual adjustment audit ledger (append-only)
CREATE TABLE IF NOT EXISTS payroll_entry_adjustments (
    id            BIGSERIAL PRIMARY KEY,
    entry_id      BIGINT NOT NULL REFERENCES payroll_entries(id) ON DELETE CASCADE,
    adjusted_by   BIGINT NOT NULL REFERENCES employees(id),
    field_name    TEXT NOT NULL,
    old_value     NUMERIC(14,4) NOT NULL,
    new_value     NUMERIC(14,4) NOT NULL,
    justification TEXT NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- No UPDATE/DELETE on adjustments
CREATE OR REPLACE FUNCTION payroll_adjustments_append_only() RETURNS TRIGGER AS $$
BEGIN
    RAISE EXCEPTION 'payroll_entry_adjustments is append-only — no mutations allowed';
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_payroll_adjustments_immutable ON payroll_entry_adjustments;
CREATE TRIGGER trg_payroll_adjustments_immutable
    BEFORE UPDATE OR DELETE ON payroll_entry_adjustments
    FOR EACH ROW EXECUTE FUNCTION payroll_adjustments_append_only();

-- ⑥ Payslip release tracker
CREATE TABLE IF NOT EXISTS payslip_releases (
    id          BIGSERIAL PRIMARY KEY,
    period_id   BIGINT NOT NULL REFERENCES payroll_periods(id) ON DELETE CASCADE,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    released_by BIGINT NOT NULL REFERENCES employees(id),
    released_at TIMESTAMPTZ,
    scheduled_at TIMESTAMPTZ,
    status      TEXT NOT NULL DEFAULT 'pending'
        CHECK(status IN ('pending','scheduled','released')),
    UNIQUE(period_id, employee_id)
);

-- ⑦ Tax declarations
CREATE TABLE IF NOT EXISTS tax_declarations (
    id            BIGSERIAL PRIMARY KEY,
    employee_id   BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    fiscal_year   TEXT NOT NULL,
    section_80c   NUMERIC(14,4) NOT NULL DEFAULT 0,
    section_80d   NUMERIC(14,4) NOT NULL DEFAULT 0,
    hra_exemption NUMERIC(14,4) NOT NULL DEFAULT 0,
    declared_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(employee_id, fiscal_year)
);

-- ⑨ Hub-only SMTP email log
CREATE TABLE IF NOT EXISTS email_log (
    id               BIGSERIAL PRIMARY KEY,
    employee_id      BIGINT REFERENCES employees(id) ON DELETE SET NULL,
    recipient_email  TEXT NOT NULL,
    subject          TEXT NOT NULL,
    kind             TEXT NOT NULL,
    status           TEXT NOT NULL DEFAULT 'queued'
        CHECK(status IN ('queued','sent','failed')),
    error_msg        TEXT,
    sent_at          TIMESTAMPTZ,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Seed: Standard salary structure
INSERT INTO salary_structures (id, name, basic_pct, hra_pct, special_pct, pt_monthly)
VALUES (1, 'Standard', 0.40, 0.20, 0.30, 200.00)
ON CONFLICT (name) DO NOTHING;

-- Seed: Assign 6,00,000 CTC to demo employees
INSERT INTO employee_salaries (employee_id, structure_id, annual_ctc, effective_from)
SELECT
    e.id,
    1,
    600000.00,
    '2026-01-01'::DATE
FROM employees e
WHERE e.employee_code IN ('EMP-0001','EMP-9000','EMP-1000','EMP-2000','EMP-3000')
ON CONFLICT (employee_id, effective_from) DO NOTHING;

-- Grant EXECUTE_PAY_RUN + REVIZE_CONFIG to EMP-9000 and EMP-1000
UPDATE employees SET payroll_clearance_mask = 15 WHERE employee_code IN ('EMP-9000', 'EMP-1000');
