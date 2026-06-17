# API Endpoint — convert_candidate_to_employee

Category: Recruitment
Endpoint URL: `POST /api/v1/recruitment/convert`
Tauri Command: `convert_candidate_to_employee`

## Parameters & Payload Format
- **Request Data:** `ConvertReq { candidate_id: i64 }`
- **Response Data:** `String (New Employee Code)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_candidates]], [[DB_employees]]
