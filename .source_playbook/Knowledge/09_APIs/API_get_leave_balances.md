# API Endpoint — get_leave_balances

Category: Leave
Endpoint URL: `GET /api/v1/leave/balances`
Tauri Command: `get_leave_balances`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<LeaveBalanceDto { leave_type: String, balance: f64, updated_at: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_leave_balances]]
