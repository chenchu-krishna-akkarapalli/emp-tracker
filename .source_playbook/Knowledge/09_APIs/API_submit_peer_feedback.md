# API Endpoint — submit_peer_feedback

Category: Performance
Endpoint URL: `POST /api/v1/performance/feedback`
Tauri Command: `submit_peer_feedback`

## Parameters & Payload Format
- **Request Data:** `SubmitFeedbackReq { employee_id: i64, cycle_id: i64, feedback_text: String, rating: f64 }`
- **Response Data:** `Void`

## Database Connections (Graph Links)
- **Database Table:** [[DB_peer_feedback]]
