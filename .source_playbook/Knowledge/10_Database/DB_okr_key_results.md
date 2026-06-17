# Database Table — okr_key_results

Key results associated with OKR objectives.

## Schema Columns
- `id (INTEGER PK)`
- `objective_id (INTEGER REFERENCES okr_objectives)`
- `title (TEXT)`
- `start_value (REAL)`
- `target_value (REAL)`
- `current_value (REAL)`
- `weight (REAL)`
- `progress (REAL)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_okr_objectives]]
