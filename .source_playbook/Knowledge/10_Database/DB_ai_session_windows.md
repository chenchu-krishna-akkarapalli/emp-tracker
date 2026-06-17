# Database Table — ai_session_windows

Tracks active session usage budgets for AI floating assistant.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `session_start (TEXT)`
- `session_end (TEXT)`
- `budget_consumed (REAL)`
- `is_active (INTEGER)`

## Relations (Graph Links)
- [[DB_employees]]
