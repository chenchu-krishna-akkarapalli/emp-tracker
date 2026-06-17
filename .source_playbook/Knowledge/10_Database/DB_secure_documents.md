# Database Table — secure_documents

Stores metadata of vault documents, encryption hashes, and client e-signatures (ChaCha20-Poly1305).

## Schema Columns
- `id (INTEGER PK)`
- `employee_id (INTEGER REFERENCES employees)`
- `title (TEXT)`
- `document_type (TEXT)`
- `file_hash (TEXT)`
- `signature (TEXT)`
- `signed_at (TEXT)`
- `status (TEXT)`
- `created_at (TEXT)`
- `updated_at (TEXT)`

## Relations (Graph Links)
- [[DB_employees]]
