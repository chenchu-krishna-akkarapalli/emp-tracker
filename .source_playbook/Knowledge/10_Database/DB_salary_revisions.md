# Database Table — salary_revisions

Revisions proposed for salary hikes.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `old_salary_id (INTEGER REFERENCES employee_salaries)`
- `new_annual_ctc (REAL)`
- `proposed_by (INTEGER REFERENCES employees)`
- `status (TEXT)`
- `justification (TEXT)`
- `sanctioned_at (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
- [[DB_employee_salaries]]
