-- employee-tracker hub — timesheets & project hour sync (PLAYBOOK_TIMESHEETS_TRACKING)
-- Creates projects, project_tasks, project_allocations, and timesheet_entries tables,
-- and adds timesheet_clearance_mask to employees table.

BEGIN;

-- ── timesheet clearance column ────────────────────────────────────────────────
ALTER TABLE employees ADD COLUMN IF NOT EXISTS timesheet_clearance_mask BIGINT NOT NULL DEFAULT 1;

-- ── projects table ──────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS projects (
    id            BIGSERIAL PRIMARY KEY,
    name          TEXT NOT NULL UNIQUE,
    customer_name TEXT NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── project tasks table ─────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS project_tasks (
    id           BIGSERIAL PRIMARY KEY,
    project_id   BIGINT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    is_billable  INTEGER NOT NULL DEFAULT 1,
    billing_rate DOUBLE PRECISION NOT NULL DEFAULT 0.0,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(project_id, name)
);

-- ── project allocations table ───────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS project_allocations (
    project_id  BIGINT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    PRIMARY KEY(project_id, employee_id)
);

-- ── timesheet entries table ─────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS timesheet_entries (
    id          BIGSERIAL PRIMARY KEY,
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    task_id     BIGINT NOT NULL REFERENCES project_tasks(id) ON DELETE CASCADE,
    date_string TEXT NOT NULL CHECK(length(date_string) = 10),
    hours       DOUBLE PRECISION NOT NULL CHECK(hours > 0.0 AND hours <= 24.0),
    notes       TEXT,
    status      TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft', 'submitted', 'approved', 'rejected')),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(employee_id, task_id, date_string)
);

-- ── seed default project, tasks, and allocations ────────────────────────────
INSERT INTO projects (id, name, customer_name)
VALUES (10, 'HR System Implementation', 'Acme Corp')
ON CONFLICT (name) DO NOTHING;

INSERT INTO project_tasks (id, project_id, name, is_billable, billing_rate)
VALUES 
    (101, 10, 'Backend Development', 1, 150.0),
    (102, 10, 'Testing', 1, 100.0),
    (103, 10, 'Internal Meetings', 0, 0.0)
ON CONFLICT (project_id, name) DO NOTHING;

COMMIT;
