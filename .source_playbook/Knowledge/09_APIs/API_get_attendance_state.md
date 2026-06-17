# API Endpoint — get_attendance_state

Category: Attendance
Endpoint URL: `GET /api/v1/attendance/state`
Tauri Command: `get_attendance_state`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `AttendanceStateDto { last_event_type: Option<String>, last_occurred_at: Option<String>, queued: u32, synced_total: u32, device_type: Option<String>, device_os: Option<String>, device_specs: Option<String>, ip_address: Option<String>, latitude: Option<f64>, longitude: Option<f64>, chain_verified: bool }`

## Database Connections (Graph Links)
- **Database Table:** [[DB_punch_queue]]
