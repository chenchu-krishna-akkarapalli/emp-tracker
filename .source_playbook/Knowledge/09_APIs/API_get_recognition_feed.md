# API Endpoint — get_recognition_feed

Category: Engagement
Endpoint URL: `GET /api/v1/engagement/recognition`
Tauri Command: `get_recognition_feed`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<PeerRecognitionDto { id: i64, sender_id: i64, recipient_id: i64, badge_type: String, message: String, created_at: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_peer_recognitions]]
