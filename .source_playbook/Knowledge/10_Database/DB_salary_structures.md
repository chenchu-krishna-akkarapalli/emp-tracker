# Database Table — salary_structures

Configures standard pay parameters (basic, HRA, special allowances, PT).

## Schema Columns
- `id (INTEGER PK)`
- `name (TEXT UNIQUE)`
- `basic_pct (REAL)`
- `hra_pct (REAL)`
- `special_pct (REAL)`
- `pt_monthly (REAL)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)

