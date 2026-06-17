# API Endpoint — get_channel_messages

Category: Collaboration
Endpoint URL: `GET /api/v1/collaboration/channels/{id}/messages`
Tauri Command: `get_channel_messages`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<ChannelMessageDto { id: i64, channel_id: i64, sender_id: i64, message_sanitized: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_channel_messages]]
