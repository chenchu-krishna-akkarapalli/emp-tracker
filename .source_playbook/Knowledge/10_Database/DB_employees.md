# Database Table — employees

Holds the master employee profiles, encrypted PII, status, and bitmask clearance flags.

## Schema Columns
- `id (BIGSERIAL/INTEGER PK)`
- `employee_code (TEXT UNIQUE)`
- `full_name (TEXT)`
- `email (TEXT UNIQUE)`
- `department (TEXT)`
- `designation (TEXT)`
- `phone (TEXT)`
- `personal_address_enc (TEXT)`
- `bank_token_enc (TEXT)`
- `clearance_mask (INTEGER)`
- `attendance_mask (INTEGER)`
- `leave_clearance_mask (INTEGER)`
- `shift_clearance_mask (INTEGER)`
- `timesheet_clearance_mask (INTEGER)`
- `payroll_clearance_mask (INTEGER)`
- `role_id (INTEGER REFERENCES roles)`
- `status (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_roles]]
