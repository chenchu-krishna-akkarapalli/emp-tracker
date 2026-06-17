# Database Table — ui_components

Component registry master seeds.

## Schema Columns
- `id (INTEGER PK)`
- `module_id (INTEGER)`
- `parent_component_id (INTEGER REFERENCES ui_components)`
- `name (TEXT)`
- `slug (TEXT)`
- `frontend_url (TEXT)`
- `component_path (TEXT)`
- `display_order (INTEGER)`
- `created_at (TEXT)`

## Relations (Graph Links)

