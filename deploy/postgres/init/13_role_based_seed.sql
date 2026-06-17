-- employee-tracker hub — role-based demo seed (Bug testing-1)
-- Three distinct roles, replacing the old EMP-0001/EMP-9000 demo accounts. Masks,
-- emails, ids and password MUST match the SQLite seed (src-tauri/src/storage.rs
-- seed_if_empty) exactly.
--
--   Mask order: clearance, attendance, leave, shift, timesheet, payroll
--   HR Administrator EMP-1000 — full authority (15 everywhere)
--   Project Manager  EMP-2000 — clr15, att5 (punch+adjust), leave7, shift7, ts7, pay1
--   Team Lead        EMP-3000 — clr7,  att1 (punch),         leave3, shift1, ts1, pay1
--   Executive Dir    EMP-5000 — clr15, att1 (punch),         leave15, shift1, ts15, pay15

BEGIN;

INSERT INTO employees
    (id, employee_code, full_name, email, department_id, branch_id, role_id,
     clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask,
     timesheet_clearance_mask, payroll_clearance_mask, password_hash, status)
VALUES
    (1000, 'EMP-1000', 'Krishna HR Admin',
     'Krishna.hr@gmail.com', 10, 1, 101,
     15, 15, 15, 15, 15, 15,
     '$argon2id$v=19$m=65536,t=3,p=4$WKLJu3eQUp/mRhwPE4G0fQ$yLY7cin1CzlCxFAA5OkyTn5d3NMA5nUqJwTAxeXp9EQ', 'active'),
    (2000, 'EMP-2000', 'Ravi Project Manager',
     'krishnanord@gmail.com', 20, 1, 102,
     15, 5, 7, 7, 7, 1,
     '$argon2id$v=19$m=65536,t=3,p=4$1U4oPO5mXLvUYP64ensPZQ$IeLIIuqlO6QMRYjXisHuakgv1pH+yQsJ41tIv22pH6A', 'active'),
    (3000, 'EMP-3000', 'Meera Team Lead',
     'krishnacancan143@gmail.com', 20, 1, 103,
     7, 1, 3, 1, 1, 1,
     '$argon2id$v=19$m=65536,t=3,p=4$9cy51GZjspcN6RFuAKxgQQ$rYfUdAFdQ4XEtXUJI1o0XIjI9r+N8xWBsJgJNAk/hzI', 'active'),
    (5000, 'EMP-5000', 'David Executive',
     'akkarapallichenchukrishna@gmail.com', 10, 1, 105,
     15, 1, 15, 1, 15, 15,
     '$argon2id$v=19$m=65536,t=3,p=4$LDR869lR0c07jH6HGyoXng$pyEQRbgzSOpQgkDVH5F+wpRsr6wWBFGTFzsIhSQ72IY', 'active')
ON CONFLICT (employee_code) DO UPDATE SET
    full_name = excluded.full_name,
    email = excluded.email,
    department_id = excluded.department_id,
    branch_id = excluded.branch_id,
    role_id = excluded.role_id,
    clearance_mask = excluded.clearance_mask,
    attendance_mask = excluded.attendance_mask,
    leave_clearance_mask = excluded.leave_clearance_mask,
    shift_clearance_mask = excluded.shift_clearance_mask,
    timesheet_clearance_mask = excluded.timesheet_clearance_mask,
    payroll_clearance_mask = excluded.payroll_clearance_mask,
    password_hash = excluded.password_hash,
    status = 'active';

-- Default leave balances for the accounts
INSERT INTO leave_balances (employee_id, leave_type, balance)
SELECT id, lt.leave_type, lt.bal
FROM employees e
CROSS JOIN (VALUES ('CasualLeave', 10.0), ('SickLeave', 10.0),
                   ('EarnedLeave', 0.0), ('LossOfPay', 0.0)) AS lt(leave_type, bal)
WHERE e.employee_code IN ('EMP-1000', 'EMP-2000', 'EMP-3000', 'EMP-5000')
ON CONFLICT DO NOTHING;

-- Seed project allocations for Asha (EMP-1000) and Ravi (EMP-2000)
INSERT INTO project_allocations (project_id, employee_id)
VALUES 
    (10, 1000),
    (10, 2000)
ON CONFLICT DO NOTHING;

-- Retire the legacy demo accounts where they linger (existing volumes): they can't be
-- hard-deleted because punch_events is append-only and FK-references them, so they are
-- deactivated instead — login (status='active') and active rosters exclude them.
UPDATE employees SET status = 'terminated' WHERE employee_code IN ('EMP-0001', 'EMP-9000');

COMMIT;
