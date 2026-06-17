# Database Table — metric_snapshots

Aggregated historical metrics snapshots for radar charts.

## Schema Columns
- `id (INTEGER PK)`
- `metric_key (TEXT)`
- `period_stamp (TEXT)`
- `dimension_hash (TEXT)`
- `value (REAL)`
- `dimensions_json (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)

