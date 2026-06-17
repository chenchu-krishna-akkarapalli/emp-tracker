# Database Table — kra_records

Performance key result areas, weights, and scores.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `cycle_id (INTEGER REFERENCES performance_cycles)`
- `title (TEXT)`
- `weight (REAL)`
- `score (REAL)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
- [[DB_performance_cycles]]
