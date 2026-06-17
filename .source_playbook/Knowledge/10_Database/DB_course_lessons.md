# Database Table — course_lessons

Lessons associated with courses.

## Schema Columns
- `id (INTEGER PK)`
- `course_id (INTEGER REFERENCES courses)`
- `title (TEXT)`
- `content_url (TEXT)`
- `display_order (INTEGER)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_courses]]
