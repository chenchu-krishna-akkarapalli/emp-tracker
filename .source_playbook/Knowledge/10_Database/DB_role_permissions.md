# Database Table — role_permissions

Maps permissions to roles.

## Schema Columns
- `role_id (INTEGER REFERENCES roles)`
- `permission_id (INTEGER REFERENCES permissions)`

## Relations (Graph Links)
- [[DB_roles]]
- [[DB_permissions]]
