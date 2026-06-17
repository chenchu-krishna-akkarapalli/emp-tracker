# API Endpoint — commit_rota_assignment

Category: Shifts
Endpoint URL: `POST /api/v1/shifts/assignments`
Tauri Command: `commit_rota_assignment`

## Parameters & Payload Format
- **Request Data:** `CommitRotaAssignment { employee_id: i64, shift_id: Option<i64>, date_string: String, slot_mask: u32, override_conflict: bool }`
- **Response Data:** `String (Assignment ID)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_rota_assignments]]
