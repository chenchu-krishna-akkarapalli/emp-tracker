# Database Table — project_allocations

Maps employees to specific projects.

## Schema Columns
- `project_id (INTEGER REFERENCES projects)`
- `employee_id (INTEGER REFERENCES employees)`

## Relations (Graph Links)
- [[DB_projects]]
- [[DB_employees]]
