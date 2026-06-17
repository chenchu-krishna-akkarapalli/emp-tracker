# API Endpoint — get_interns

Category: Recruitment
Endpoint URL: `GET /api/v1/people/interns`
Tauri Command: `get_interns`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<InternDto { id: i64, name: String, email: String, start_date: String, end_date: String, status: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_interns]]
