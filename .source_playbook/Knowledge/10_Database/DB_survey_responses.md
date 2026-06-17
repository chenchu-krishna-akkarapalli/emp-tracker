# Database Table — survey_responses

Anonymized survey response logs.

## Schema Columns
- `id (INTEGER PK)`
- `survey_id (INTEGER REFERENCES surveys)`
- `response_data (TEXT)`
- `created_at (TEXT)`

## Relations (Graph Links)
- [[DB_surveys]]
