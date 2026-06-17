-- RBAC Tree scope partitioning (rbac_tree_architecture_design.md §3.4 + §4)
-- Adds platform/departmental role scoping, parent-role inheritance, and the platform
-- role taxonomy (Super Admin / IT Admin / Admin). Idempotent — safe to re-run and to
-- apply in-place on an existing volume.

BEGIN;

-- Scope partition + parent-role inheritance columns.
ALTER TABLE roles ADD COLUMN IF NOT EXISTS scope VARCHAR(50) NOT NULL DEFAULT 'departmental';
ALTER TABLE roles ADD COLUMN IF NOT EXISTS parent_role_id BIGINT REFERENCES roles(id) ON DELETE SET NULL;

-- Classify existing roles by whether they are bound to a department:
--   department-bound  → 'departmental'
--   unbound (NULL)    → 'platform'
UPDATE roles SET scope = 'departmental' WHERE department_id IS NOT NULL;
UPDATE roles SET scope = 'platform'     WHERE department_id IS NULL;

-- Platform role taxonomy — cross-contextual, not bound to any branch/department
-- (department_id IS NULL). Seeded as system roles so they can't be deleted.
INSERT INTO roles (name, description, scope, department_id, is_system, rank_level,
                   clearance_mask, attendance_mask, leave_clearance_mask,
                   shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask)
VALUES
  ('Super Admin', 'Full root access across the system; overrides all constraints.',
   'platform', NULL, true, 100, 15, 15, 15, 15, 15, 15),
  ('IT Admin', 'Manage system settings, audit logging, integrations, hardware clocks.',
   'platform', NULL, true, 90, 15, 15, 15, 15, 15, 1),
  ('Admin', 'Standard platform-wide administration and global reporting.',
   'platform', NULL, true, 80, 15, 1, 1, 1, 1, 1)
ON CONFLICT (name) DO UPDATE SET
    scope = 'platform',
    department_id = NULL,
    is_system = true,
    description = excluded.description;

-- Integrity constraints (added after data is made consistent so they never fail to
-- attach). Platform roles must have NULL department; departmental roles must have one.
ALTER TABLE roles DROP CONSTRAINT IF EXISTS chk_role_scope;
ALTER TABLE roles ADD CONSTRAINT chk_role_scope CHECK (scope IN ('platform', 'departmental'));

ALTER TABLE roles DROP CONSTRAINT IF EXISTS chk_role_scope_department;
ALTER TABLE roles ADD CONSTRAINT chk_role_scope_department CHECK (
    (scope = 'platform' AND department_id IS NULL) OR
    (scope = 'departmental' AND department_id IS NOT NULL)
);

CREATE INDEX IF NOT EXISTS idx_roles_parent ON roles(parent_role_id);

COMMIT;
