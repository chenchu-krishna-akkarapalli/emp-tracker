-- 16_departments_projects_admin.sql
-- Web/Android parity for the Department + Project/Task-checklist management
-- surfaces (desktop SQLite migrations v21+v22). Idempotent: auto-runs on a fresh
-- volume and is safe to re-apply live via `docker exec ... psql -f -`.

BEGIN;

-- ── Schema parity ────────────────────────────────────────────────────────────

-- Department head + budget (RBAC ERD §3.3). DOUBLE PRECISION (not NUMERIC) to
-- match the SQLite REAL column so the hub can read budget_limit straight into f64.
ALTER TABLE departments ADD COLUMN IF NOT EXISTS department_head_id BIGINT REFERENCES employees(id) ON DELETE SET NULL;
ALTER TABLE departments ADD COLUMN IF NOT EXISTS budget_limit DOUBLE PRECISION NOT NULL DEFAULT 0.0;

-- Per-task checklists (is_done as INTEGER to mirror the is_billable 1/0 convention).
CREATE TABLE IF NOT EXISTS task_checklist_items (
    id          BIGSERIAL PRIMARY KEY,
    task_id     BIGINT NOT NULL REFERENCES project_tasks(id) ON DELETE CASCADE,
    label       TEXT NOT NULL,
    is_done     INTEGER NOT NULL DEFAULT 0,
    position    INTEGER NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_task_checklist_task ON task_checklist_items(task_id);

-- ── Backend-driven nav registration ──────────────────────────────────────────
-- The component only renders once it's reachable via permissions → role_permissions
-- for the signed-in role. component_path MUST match the frontend COMPONENT_MAP key.

INSERT INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order) VALUES
(17, 1, NULL, 'Departments',   'departments',   '/dashboard/departments',            'core-hr/DepartmentsView',      7),
(27, 2, NULL, 'Project Admin', 'project-admin', '/dashboard/time/project-admin',     'timesheets/ProjectAdminView',  7)
ON CONFLICT (module_id, slug) DO UPDATE SET
    name = excluded.name,
    frontend_url = excluded.frontend_url,
    component_path = excluded.component_path,
    display_order = excluded.display_order;

INSERT INTO permissions (id, component_id, action) VALUES
(171, 17, 'READ'), (172, 17, 'CREATE'), (173, 17, 'UPDATE'), (174, 17, 'DELETE'),
(271, 27, 'READ'), (272, 27, 'CREATE'), (273, 27, 'UPDATE'), (274, 27, 'DELETE')
ON CONFLICT DO NOTHING;

-- Departments → HR Admin (101) only (ESSAccess::MANAGER_REVIEW).
-- Project Admin → HR Admin (101) + Project Manager (102) (TimesheetClearance::MANAGE_PROJECTS).
INSERT INTO role_permissions (role_id, permission_id) VALUES
(101, 171), (101, 172), (101, 173), (101, 174),
(101, 271), (101, 272), (101, 273), (101, 274),
(102, 271), (102, 272), (102, 273), (102, 274)
ON CONFLICT DO NOTHING;

COMMIT;
