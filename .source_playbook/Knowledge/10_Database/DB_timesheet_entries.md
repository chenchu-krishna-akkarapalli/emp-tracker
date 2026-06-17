# Database Table — timesheet_entries

Individual timesheet hours submitted for client billing.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `task_id (INTEGER REFERENCES project_tasks)`
- `date_string (TEXT)`
- `hours (REAL)`
- `notes (TEXT)`
- `status (TEXT)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
- [[DB_project_tasks]]
