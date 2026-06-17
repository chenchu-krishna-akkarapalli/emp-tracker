-- RBAC Roles & Permissions (PLAYBOOK_RBAC_SECURITY)
-- Named role templates with per-module bitmask permission spaces.
-- Mirrors SQLite v8 migration.

CREATE TABLE roles (
    id                      BIGSERIAL PRIMARY KEY,
    name                    TEXT NOT NULL UNIQUE CHECK (char_length(name) BETWEEN 1 AND 50),
    description             TEXT NOT NULL DEFAULT '',
    is_system               BOOLEAN NOT NULL DEFAULT false,
    clearance_mask          BIGINT NOT NULL DEFAULT 0,
    attendance_mask         BIGINT NOT NULL DEFAULT 0,
    leave_clearance_mask    BIGINT NOT NULL DEFAULT 0,
    shift_clearance_mask    BIGINT NOT NULL DEFAULT 0,
    timesheet_clearance_mask BIGINT NOT NULL DEFAULT 0,
    payroll_clearance_mask  BIGINT NOT NULL DEFAULT 0,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

ALTER TABLE employees ADD COLUMN IF NOT EXISTS attendance_mask BIGINT NOT NULL DEFAULT 1;
ALTER TABLE employees ADD COLUMN IF NOT EXISTS role_id BIGINT REFERENCES roles(id);
CREATE INDEX IF NOT EXISTS idx_employees_role ON employees (role_id);

-- Seed built-in HR role with full permissions (0b1111 = 15 across all 6 spaces)
INSERT INTO roles (id, name, description, is_system,
                   clearance_mask, attendance_mask, leave_clearance_mask,
                   shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask)
VALUES (101,
        'HR Administrator', 'Built-in HR administrator role with full access across all modules.',
        true, 15, 15, 15, 15, 15, 15)
ON CONFLICT (name) DO NOTHING;

-- Assign HR role to the HR admin seed employee
UPDATE employees SET role_id = 101
WHERE employee_code = 'EMP-9000';
