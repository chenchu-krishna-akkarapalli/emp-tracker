# API Endpoint — publish_peer_recognition

Category: Engagement
Endpoint URL: `POST /api/v1/engagement/recognition`
Tauri Command: `publish_peer_recognition`

## Parameters & Payload Format
- **Request Data:** `PublishReq { recipient_code: String, badge_type: String, message: String }`
- **Response Data:** `Void`

## Database Connections (Graph Links)
- **Database Table:** [[DB_peer_recognitions]]
