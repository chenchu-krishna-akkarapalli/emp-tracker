# API Endpoint — get_anonymous_feedback_cohort

Category: Performance
Endpoint URL: `GET /api/v1/performance/feedback/cohort`
Tauri Command: `get_anonymous_feedback_cohort`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<PeerFeedbackDto { id: i64, rating: f64, feedback_scrambled: String, created_at: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_peer_feedback]] (Enforces cohort size floor limit of >= 5 distinct records)
