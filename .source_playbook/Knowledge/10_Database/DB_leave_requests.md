# Database Table — leave_requests

Log of submitted, pending, and approved leave records.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `leave_type (TEXT)`
- `start_date (TEXT)`
- `end_date (TEXT)`
- `days (REAL)`
- `loss_of_pay_days (REAL)`
- `status (TEXT)`
- `reason (TEXT)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
