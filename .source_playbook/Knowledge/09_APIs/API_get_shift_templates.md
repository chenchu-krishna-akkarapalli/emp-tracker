# API Endpoint — get_shift_templates

Category: Shifts
Endpoint URL: `GET /api/v1/shifts/templates`
Tauri Command: `get_shift_templates`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<ShiftTemplateDto { id: i64, name: String, slot_mask: u32, color: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_shift_templates]]
