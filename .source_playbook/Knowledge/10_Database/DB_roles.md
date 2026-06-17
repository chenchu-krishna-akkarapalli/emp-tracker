# Database Table — roles

Clearances bitwise roles table.

## Schema Columns
- `id (INTEGER PK)`
- `name (TEXT UNIQUE)`
- `description (TEXT)`
- `is_system (INTEGER)`
- `clearance_mask (INTEGER)`
- `attendance_mask (INTEGER)`
- `leave_clearance_mask (INTEGER)`
- `shift_clearance_mask (INTEGER)`
- `timesheet_clearance_mask (INTEGER)`
- `payroll_clearance_mask (INTEGER)`
- `department_id (INTEGER)`
- `rank_level (INTEGER)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)

