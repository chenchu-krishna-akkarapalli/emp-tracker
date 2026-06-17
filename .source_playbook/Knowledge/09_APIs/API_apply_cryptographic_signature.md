# API Endpoint — apply_cryptographic_signature

Category: Documents
Endpoint URL: `POST /api/v1/documents/sign`
Tauri Command: `apply_cryptographic_signature`

## Parameters & Payload Format
- **Request Data:** `SignReq { document_id: i64, signature: String }`
- **Response Data:** `Void`

## Database Connections (Graph Links)
- **Database Table:** [[DB_secure_documents]] (Fires callbacks to [[DB_onboarding_tasks]] if applicable)
