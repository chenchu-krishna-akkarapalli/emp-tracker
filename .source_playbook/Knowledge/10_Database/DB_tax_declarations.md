# Database Table — tax_declarations

Stores tax declarations (80C, 80D, HRA exemptions) submitted by employees.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `fiscal_year (TEXT)`
- `section_80c (REAL)`
- `section_80d (REAL)`
- `hra_exemption (REAL)`
- `declared_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
