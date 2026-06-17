# Database Table — onboarding_tasks

Checklists for onboardees gated by department ownership bitmasks.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `task_name (TEXT)`
- `department_mask (INTEGER)`
- `status (TEXT)`
- `dependency_id (INTEGER REFERENCES onboarding_tasks)`
- `document_id (INTEGER REFERENCES secure_documents)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
- [[DB_secure_documents]]
