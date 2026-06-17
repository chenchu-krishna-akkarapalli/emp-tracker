# API Endpoint — get_secure_documents

Category: Documents
Endpoint URL: `GET /api/v1/documents/list`
Tauri Command: `get_secure_documents`

## Parameters & Payload Format
- **Request Data:** `Query { employee_id: i64 }`
- **Response Data:** `Vec<SecureDocumentDto { id: i64, employee_id: i64, title: String, document_type: String, file_hash: String, signature: Option<String>, signed_at: Option<String>, status: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_secure_documents]]
