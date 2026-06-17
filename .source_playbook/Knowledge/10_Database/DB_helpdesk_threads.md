# Database Table — helpdesk_threads

Secure, encrypted communication threads for helpdesk tickets.

## Schema Columns
- `id (INTEGER PK)`
- `ticket_id (INTEGER REFERENCES helpdesk_tickets)`
- `sender_id (INTEGER)`
- `message_encrypted (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_helpdesk_tickets]]
