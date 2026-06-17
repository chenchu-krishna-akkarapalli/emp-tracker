# Database Table — okr_objectives

OKRs objectives mapped to employees/departments.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `department_id (INTEGER)`
- `title (TEXT)`
- `target_year (INTEGER)`
- `target_quarter (INTEGER)`
- `progress (REAL)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
