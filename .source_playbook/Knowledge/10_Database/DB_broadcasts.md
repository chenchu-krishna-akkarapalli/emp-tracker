# Database Table — broadcasts

System-wide broadcasts dispatch log.

## Schema Columns
- `id (INTEGER PK)`
- `sender_id (INTEGER REFERENCES employees)`
- `title (TEXT)`
- `content (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
