# Database Table — course_enrollments

Employee course enrollments, status, and course progress.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `course_id (INTEGER REFERENCES courses)`
- `progress (REAL)`
- `status (TEXT)`
- `completed_at (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
- [[DB_courses]]
