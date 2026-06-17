# API Endpoint — apply_profile_self_service_update

Category: Core HR
Endpoint URL: `PUT /api/v1/profile`
Tauri Command: `apply_profile_self_service_update`

## Parameters & Payload Format
- **Request Data:** `ProfileUpdate { phone: Option<String>, personal_address: Option<String>, bank_token: Option<String> }`
- **Response Data:** `ProfileDto`

## Database Connections (Graph Links)
- **Database Table:** [[DB_employees]] (Also writes to [[DB_audit_ledger]])
