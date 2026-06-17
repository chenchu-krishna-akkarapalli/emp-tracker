# API Endpoint — initiate_exit

Category: Exits
Endpoint URL: `POST /api/v1/exit/initiate`
Tauri Command: `initiate_exit`

## Parameters & Payload Format
- **Request Data:** `ExitInitiateReq { employee_id: i64, category: String, reason: String, last_working_day: String }`
- **Response Data:** `String (Request ID)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_exit_requests]], [[DB_exit_clearances]]
