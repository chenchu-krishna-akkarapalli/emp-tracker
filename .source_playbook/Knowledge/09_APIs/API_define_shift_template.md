# API Endpoint — define_shift_template

Category: Shifts
Endpoint URL: `POST /api/v1/shifts/templates`
Tauri Command: `define_shift_template`

## Parameters & Payload Format
- **Request Data:** `DefineShiftTemplate { name: String, slot_mask: u32, color: String }`
- **Response Data:** `String (Template ID)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_shift_templates]]
