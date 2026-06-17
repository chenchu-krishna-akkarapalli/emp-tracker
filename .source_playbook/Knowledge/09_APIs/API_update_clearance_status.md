# API Endpoint — update_clearance_status

Category: Exits
Endpoint URL: `POST /api/v1/exit/clear`
Tauri Command: `update_clearance_status`

## Parameters & Payload Format
- **Request Data:** `ClearanceReq { exit_request_id: i64, department: String }`
- **Response Data:** `Void`

## Database Connections (Graph Links)
- **Database Table:** [[DB_exit_clearances]] (Triggers [[DB_employees]] Terminated state when all cleared)
