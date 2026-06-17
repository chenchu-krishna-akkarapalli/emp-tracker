# Database Table — permissions

Dynamic permissions mapped to UI components and actions.

## Schema Columns
- `id (INTEGER PK)`
- `component_id (INTEGER REFERENCES ui_components)`
- `action (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_ui_components]]
