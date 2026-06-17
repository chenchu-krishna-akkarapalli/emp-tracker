# Database Table — punch_queue

Offline-first attendance punches with client device signatures and boot-clock timestamps.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `event_type (TEXT)`
- `occurred_at (TEXT)`
- `device_sig (TEXT)`
- `device_fp (TEXT)`
- `device_os (TEXT)`
- `device_specs (TEXT)`
- `ip_address (TEXT)`
- `latitude (REAL)`
- `longitude (REAL)`
- `device_type (TEXT)`
- `created_at (TEXT)`
- `synced_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
