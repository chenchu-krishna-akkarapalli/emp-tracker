# Database Table — project_tasks

Individual project task activities with hourly rates.

## Schema Columns
- `id (INTEGER PK)`
- `project_id (INTEGER REFERENCES projects)`
- `name (TEXT)`
- `is_billable (INTEGER)`
- `billing_rate (REAL)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_projects]]
