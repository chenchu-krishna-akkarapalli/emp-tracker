# Database Table — candidates

Stores candidates sourced via the Recruitment module prior to Core HR onboarding conversion.

## Schema Columns
- `id (BIGSERIAL/INTEGER PK)`
- `name (TEXT)`
- `email (TEXT UNIQUE)`
- `onboarding_stage (TEXT)`
- `mapped_equipment (TEXT JSON)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)

