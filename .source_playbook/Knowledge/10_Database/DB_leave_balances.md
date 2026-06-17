# Database Table — leave_balances

Leave balances mapped by employee ID and category type.

## Schema Columns
- `employee_id (INTEGER REFERENCES employees)`
- `leave_type (TEXT)`
- `balance (REAL)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
