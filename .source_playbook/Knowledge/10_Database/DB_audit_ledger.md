# Database Table — audit_ledger

Sequential, hash-chained ledger log for tamper-detection of employee record modifications (AEGIS G7).

## Schema Columns
- `id (INTEGER PK)`
- `actor_id (INTEGER)`
- `module (TEXT)`
- `action (TEXT)`
- `before_hash (TEXT)`
- `after_hash (TEXT)`
- `prev_hash (TEXT)`
- `entry_hash (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
