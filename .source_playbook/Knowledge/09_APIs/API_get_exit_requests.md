# API Endpoint — get_exit_requests

Category: Exits
Endpoint URL: `GET /api/v1/exit/requests`
Tauri Command: `get_exit_requests`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<ExitRequestDto { id: i64, employee_id: i64, category: String, reason: String, last_working_day: String, status: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_exit_requests]]
