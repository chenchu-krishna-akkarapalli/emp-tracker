# API Endpoint — convert_intern_to_employee

Category: Recruitment
Endpoint URL: `POST /api/v1/people/interns/{id}/convert`
Tauri Command: `convert_intern_to_employee`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `ConversionResultDto { success: bool, employee_code: String }`

## Database Connections (Graph Links)
- **Database Table:** [[DB_interns]], [[DB_employees]]
