# Database Table — expense_claims

Logs individual expense receipts, claims, amounts, and violation checks.

## Schema Columns
- `id (INTEGER PK)`
- `trip_id (INTEGER REFERENCES travel_trips)`
- `employee_id (INTEGER REFERENCES employees)`
- `category (TEXT)`
- `amount (REAL)`
- `currency (TEXT)`
- `receipt_file_hash (TEXT)`
- `compliance_status (TEXT)`
- `justification (TEXT)`
- `reimbursed_at (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_travel_trips]]
- [[DB_employees]]
