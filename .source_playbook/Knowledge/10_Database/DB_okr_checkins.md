# Database Table — okr_checkins

Tracks progress checkins for key results.

## Schema Columns
- `id (INTEGER PK)`
- `kr_id (INTEGER REFERENCES okr_key_results)`
- `checked_in_by (INTEGER REFERENCES employees)`
- `value (REAL)`
- `notes (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_okr_key_results]]
- [[DB_employees]]
