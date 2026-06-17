# API Endpoint — get_leave_requests

Category: Leave
Endpoint URL: `GET /api/v1/leave/requests`
Tauri Command: `get_leave_requests`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<LeaveRequestDto { id: i64, employee_id: i64, leave_type: String, start_date: String, end_date: String, days: f64, loss_of_pay_days: f64, status: String, reason: String, created_at: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_leave_requests]]
