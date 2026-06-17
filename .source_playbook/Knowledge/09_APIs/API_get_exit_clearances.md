# API Endpoint — get_exit_clearances

Category: Exits
Endpoint URL: `GET /api/v1/exit/clearances`
Tauri Command: `get_exit_clearances`

## Parameters & Payload Format
- **Request Data:** `Query { exit_request_id: i64 }`
- **Response Data:** `Vec<ExitClearanceDto { id: i64, exit_request_id: i64, department: String, signed_off_by: Option<i64>, signed_off_at: Option<String>, status: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_exit_clearances]]
