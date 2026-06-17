# Database Table — exit_clearances

Tracks signatures for exit offboarding clearances by departments (IT, Finance, HR, Operations).

## Schema Columns
- `id (INTEGER PK)`
- `exit_request_id (INTEGER REFERENCES exit_requests)`
- `department (TEXT)`
- `signed_off_by (INTEGER REFERENCES employees)`
- `signed_off_at (TEXT)`
- `status (TEXT)`

## Relations (Graph Links)
- [[DB_exit_requests]]
- [[DB_employees]]
