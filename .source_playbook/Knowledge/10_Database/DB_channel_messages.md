# Database Table — channel_messages

Sanitized chat messages inside channels.

## Schema Columns
- `id (INTEGER PK)`
- `channel_id (INTEGER REFERENCES channels)`
- `sender_id (INTEGER REFERENCES employees)`
- `message_sanitized (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_channels]]
- [[DB_employees]]
