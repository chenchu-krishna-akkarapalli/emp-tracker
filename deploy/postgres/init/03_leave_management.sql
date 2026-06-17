-- employee-tracker hub — leave management sync (PLAYBOOK_LEAVE_MANAGEMENT)
-- Creates the leave_balances and leave_requests tables, and adds the
-- leave_clearance_mask to the employees table.
--
-- Idempotent by construction: safe on fresh init and on re-apply:
--   docker compose exec -T postgres psql -U hrms -d employee_tracker \
--     -f /docker-entrypoint-initdb.d/03_leave_management.sql

BEGIN;

-- ── ESS leave clearance column ──────────────────────────────────────────────
ALTER TABLE employees ADD COLUMN IF NOT EXISTS leave_clearance_mask BIGINT NOT NULL DEFAULT 3;

-- ── leave balances table ───────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS leave_balances (
    employee_id          BIGINT NOT NULL REFERENCES employees(id),
    leave_type           TEXT NOT NULL CHECK(leave_type IN ('CasualLeave', 'SickLeave', 'EarnedLeave', 'LossOfPay')),
    balance              REAL NOT NULL DEFAULT 0.0,
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY(employee_id, leave_type)
);

-- ── leave requests table (stateful workflow table — not append-only) ─────────
CREATE TABLE IF NOT EXISTS leave_requests (
    id                   BIGSERIAL PRIMARY KEY,
    employee_id          BIGINT NOT NULL REFERENCES employees(id),
    leave_type           TEXT NOT NULL CHECK(leave_type IN ('CasualLeave', 'SickLeave', 'EarnedLeave', 'LossOfPay')),
    start_date           TEXT NOT NULL,
    end_date             TEXT NOT NULL,
    days                 REAL NOT NULL,
    loss_of_pay_days     REAL NOT NULL DEFAULT 0.0,
    status               TEXT NOT NULL CHECK(status IN ('Draft', 'PendingManager', 'Approved', 'Rejected')),
    reason               TEXT NOT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── seed leave balances for existing employees if empty ────────────────────
INSERT INTO leave_balances (employee_id, leave_type, balance)
SELECT id, 'CasualLeave', 10.0 FROM employees ON CONFLICT DO NOTHING;

INSERT INTO leave_balances (employee_id, leave_type, balance)
SELECT id, 'SickLeave', 10.0 FROM employees ON CONFLICT DO NOTHING;

INSERT INTO leave_balances (employee_id, leave_type, balance)
SELECT id, 'EarnedLeave', 0.0 FROM employees ON CONFLICT DO NOTHING;

INSERT INTO leave_balances (employee_id, leave_type, balance)
SELECT id, 'LossOfPay', 0.0 FROM employees ON CONFLICT DO NOTHING;

COMMIT;
