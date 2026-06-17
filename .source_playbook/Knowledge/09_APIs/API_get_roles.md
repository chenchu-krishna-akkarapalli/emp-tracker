# API Endpoint — list_roles

Category: RBAC Security
Endpoint URL: `GET /api/v1/rbac/roles`
Tauri Command: `list_roles`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<RoleDto { id: i64, name: String, description: String, is_system: bool, clearance_mask: u32, attendance_mask: u32, leave_clearance_mask: u32, shift_clearance_mask: u32, timesheet_clearance_mask: u32, payroll_clearance_mask: u32 }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_roles]]
