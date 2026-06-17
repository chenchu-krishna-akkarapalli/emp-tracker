# Database Table — peer_recognitions

Badge and appreciation achievements feed.

## Schema Columns
- `id (INTEGER PK)`
- `sender_id (INTEGER REFERENCES employees)`
- `recipient_id (INTEGER REFERENCES employees)`
- `badge_type (TEXT)`
- `message (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
