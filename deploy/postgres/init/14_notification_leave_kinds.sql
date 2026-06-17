-- employee-tracker hub — extend notifications.kind for leave events (Bug bug-1 §3)
-- Fresh volumes get the widened CHECK directly from 06_payroll_management.sql; this
-- migration widens it on EXISTING volumes so leave_applied / leave_approved /
-- leave_rejected notifications can be persisted (the live feed already works over SSE
-- without persistence). Idempotent: drop-if-exists then re-add.

BEGIN;

ALTER TABLE notifications DROP CONSTRAINT IF EXISTS notifications_kind_check;

ALTER TABLE notifications ADD CONSTRAINT notifications_kind_check
    CHECK (kind IN (
        'payslip_released', 'payroll_approved', 'tax_reminder', 'system',
        'leave_applied', 'leave_approved', 'leave_rejected'
    ));

COMMIT;
