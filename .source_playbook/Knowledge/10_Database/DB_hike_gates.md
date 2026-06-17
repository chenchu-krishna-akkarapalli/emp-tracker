# Database Table — hike_gates

Multi-tier sanction approvals for proposed salary hikes.

## Schema Columns
- `id (INTEGER PK)`
- `revision_id (INTEGER REFERENCES salary_revisions)`
- `manager_id (INTEGER REFERENCES employees)`
- `rank_level (INTEGER)`
- `approved (INTEGER)`
- `signature_hash (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_salary_revisions]]
- [[DB_employees]]
