# Database Table — payroll_entry_adjustments

Manual revisions made by administrators with audit logs.

## Schema Columns
- `id (INTEGER PK)`
- `entry_id (INTEGER REFERENCES payroll_entries)`
- `adjusted_by (INTEGER REFERENCES employees)`
- `field_name (TEXT)`
- `old_value (REAL)`
- `new_value (REAL)`
- `justification (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_payroll_entries]]
- [[DB_employees]]
