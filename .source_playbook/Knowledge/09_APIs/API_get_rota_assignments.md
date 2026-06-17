# API Endpoint — get_rota_assignments

Category: Shifts
Endpoint URL: `GET /api/v1/shifts/assignments`
Tauri Command: `get_rota_assignments`

## Parameters & Payload Format
- **Request Data:** `Query { start_date: String, end_date: String }`
- **Response Data:** `Vec<RotaAssignmentDto { id: i64, employee_id: i64, shift_id: Option<i64>, date_string: String, slot_mask: u32, override_conflict: bool }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_rota_assignments]]
