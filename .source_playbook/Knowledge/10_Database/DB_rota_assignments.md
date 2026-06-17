# Database Table — rota_assignments

Shift calendar rosters assigning shift templates to employees on specific dates.

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `shift_id (INTEGER REFERENCES shift_templates)`
- `date_string (TEXT)`
- `slot_mask (INTEGER)`
- `override_conflict (INTEGER)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
- [[DB_shift_templates]]
