# API Endpoint — register_kr_checkin

Category: OKRs
Endpoint URL: `POST /api/v1/okr/kr/{id}/checkin`
Tauri Command: `register_kr_checkin`

## Parameters & Payload Format
- **Request Data:** `CheckinReq { score: f64, comment: String }`
- **Response Data:** `i64 (Checkin ID)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_okr_checkins]], [[DB_okr_key_results]] (Triggers progress OKR cascade formulas up to objectives)
