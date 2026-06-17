# API Endpoint — get_my_profile

Category: Core HR
Endpoint URL: `GET /api/v1/profile`
Tauri Command: `get_my_profile`

## Parameters & Payload Format
- **Request Data:** `None (Bearer Token)`
- **Response Data:** `ProfileDto { employee_code: String, full_name: String, email: String, department: Option<String>, designation: Option<String>, phone: Option<String>, personal_address: Option<String>, bank_token_masked: Option<String>, clearance: u32, leave_clearance: u32, shift_clearance: u32, timesheet_clearance: u32, updated_at: String }`

## Database Connections (Graph Links)
- **Database Table:** [[DB_employees]]
