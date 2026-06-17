# Database Table — helpdesk_tickets

Tracks confidential HR tickets, category, SLA deadlines, and status.

## Schema Columns
- `id (INTEGER PK)`
- `title (TEXT)`
- `category (TEXT)`
- `status (TEXT)`
- `sla_deadline (TEXT)`
- `is_anonymous (INTEGER)`
- `encrypted_payload (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)

