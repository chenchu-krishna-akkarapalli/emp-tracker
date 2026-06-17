# Database Table — broadcast_reads

Tracks read acknowledgment logs of broadcasts by employees.

## Schema Columns
- `broadcast_id (INTEGER REFERENCES broadcasts)`
- `employee_id (INTEGER REFERENCES employees)`
- `read_at (TEXT)`

## Relations (Graph Links)
- [[DB_broadcasts]]
- [[DB_employees]]
