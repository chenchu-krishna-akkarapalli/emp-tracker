# Database Table — ai_usage_telemetry

AI provider credits usage telemetry logs.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `model_name (TEXT)`
- `token_input (INTEGER)`
- `token_output (INTEGER)`
- `cost (REAL)`
- `context (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
