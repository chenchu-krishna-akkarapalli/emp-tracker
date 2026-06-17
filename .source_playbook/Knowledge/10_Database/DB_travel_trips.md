# Database Table — travel_trips

Travel trips submitted by employees.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `purpose (TEXT)`
- `destination (TEXT)`
- `start_date (TEXT)`
- `end_date (TEXT)`
- `status (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
