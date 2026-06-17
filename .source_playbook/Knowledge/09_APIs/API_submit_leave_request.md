# API Endpoint — submit_leave_request

Category: Leave
Endpoint URL: `POST /api/v1/leave/request`
Tauri Command: `submit_leave_request`

## Parameters & Payload Format
- **Request Data:** `SubmitLeaveRequest { leave_type: String, start_date: String, end_date: String, days: f64, reason: String }`
- **Response Data:** `String (Request ID)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_leave_requests]]
