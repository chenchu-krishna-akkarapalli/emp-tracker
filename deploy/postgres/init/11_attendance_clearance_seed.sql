-- employee-tracker hub — attendance clearance backfill
-- The `attendance_mask` column itself is created in 07_rbac_roles.sql (DEFAULT 1).
-- This script aligns the demo seed masks with the SQLite core seeds so the HR Live
-- Monitor gate (AttendanceClearance::ADJUST_TIMELOGS = 0b0100) resolves identically
-- across surfaces. Idempotent — safe to re-run.
--
--   EMP-0001 (Engineering Manager) → 3  = CAN_PUNCH | BYPASS_GEOFENCE
--   EMP-9000 (HR Administrator)    → 15 = full attendance authority (incl. ADJUST_TIMELOGS)

BEGIN;
UPDATE employees SET attendance_mask = 3  WHERE employee_code = 'EMP-0001';
UPDATE employees SET attendance_mask = 15 WHERE employee_code = 'EMP-9000';
COMMIT;
