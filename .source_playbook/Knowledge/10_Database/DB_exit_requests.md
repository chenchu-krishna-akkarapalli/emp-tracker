# Database Table — exit_requests

Stores exit request notices and resignations.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER UNIQUE REFERENCES employees)`
- `category (TEXT)`
- `reason (TEXT)`
- `last_working_day (TEXT)`
- `status (TEXT)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
