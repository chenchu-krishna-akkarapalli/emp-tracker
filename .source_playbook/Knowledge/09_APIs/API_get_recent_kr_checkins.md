# API Endpoint — get_recent_kr_checkins

Category: OKRs
Endpoint URL: `GET /api/v1/okr/kr/{id}/checkins`
Tauri Command: `get_recent_kr_checkins`

## Parameters & Payload Format
- **Request Data:** `Path { id: i64 }`
- **Response Data:** `Vec<OkrCheckinDto { id: i64, kr_id: i64, checked_in_by: i64, value: f64, notes: Option<String>, created_at: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_okr_checkins]]
