# Database Table — payroll_periods

Stores billing month intervals, execution modes (auto/manual), and run states.

## Schema Columns
- `id (INTEGER PK)`
- `period_label (TEXT UNIQUE)`
- `start_date (TEXT)`
- `end_date (TEXT)`
- `process_mode (TEXT)`
- `status (TEXT)`
- `readiness_checked_at (TEXT)`
- `auto_release_at (TEXT)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)

