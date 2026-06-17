# Database Table — employee_salaries

Binds active CTC annual compensation structures to employees.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `structure_id (INTEGER REFERENCES salary_structures)`
- `annual_ctc (REAL)`
- `effective_from (TEXT)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
- [[DB_salary_structures]]
