# API Endpoint — get_attendance_monitor

Category: Attendance
Endpoint URL: `GET /api/v1/attendance/monitor`
Tauri Command: `get_attendance_monitor`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<MonitorMemberDto { employee_id: i64, employee_code: String, full_name: String, status: String, last_punch_type: Option<String>, last_punch_time: Option<String>, ip_address: Option<String> }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_employees]], [[DB_punch_queue]]
