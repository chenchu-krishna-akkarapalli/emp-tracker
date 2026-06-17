# API Endpoint — get_active_broadcasts

Category: Collaboration
Endpoint URL: `GET /api/v1/collaboration/broadcasts`
Tauri Command: `get_active_broadcasts`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<BroadcastDto { id: i64, sender_id: i64, title: String, content: String, created_at: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_broadcasts]]
