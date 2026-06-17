# Database Table — peer_feedback

Scrambled peer feedback and anonymous 360 reviews.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `cycle_id (INTEGER REFERENCES performance_cycles)`
- `feedback_scrambled (TEXT)`
- `rating (REAL)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
- [[DB_performance_cycles]]
