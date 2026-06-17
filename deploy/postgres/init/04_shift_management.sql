-- employee-tracker hub — shift & rota management sync (PLAYBOOK_SHIFT_MANAGEMENT)
-- Creates the shift_templates and rota_assignments tables, and adds the
-- shift_clearance_mask to the employees table.
--
-- Idempotent by construction: safe on fresh init and on re-apply:
--   docker compose exec -T postgres psql -U hrms -d employee_tracker \
--     -f /docker-entrypoint-initdb.d/04_shift_management.sql

BEGIN;

-- ── ESS shift clearance column ────────────────────────────────────────────────
ALTER TABLE employees ADD COLUMN IF NOT EXISTS shift_clearance_mask BIGINT NOT NULL DEFAULT 1;

-- ── shift templates table ────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS shift_templates (
    id         BIGSERIAL PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE,
    slot_mask  BIGINT NOT NULL,
    color      TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── rota assignments table ───────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS rota_assignments (
    id                BIGSERIAL PRIMARY KEY,
    employee_id       BIGINT NOT NULL REFERENCES employees(id),
    shift_id          BIGINT REFERENCES shift_templates(id) ON DELETE SET NULL,
    date_string       TEXT NOT NULL CHECK(length(date_string) = 10),
    slot_mask         BIGINT NOT NULL,
    override_conflict INTEGER NOT NULL DEFAULT 0,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(employee_id, date_string)
);

-- ── seed default shift templates if empty ───────────────────────────────────
INSERT INTO shift_templates (id, name, slot_mask, color)
VALUES 
    (1, 'General', 130560, 'cyan'),
    (2, 'Night', 1073741824, 'violet'),
    (3, 'Evening', 4177920, 'amber')
ON CONFLICT (name) DO NOTHING;

COMMIT;
