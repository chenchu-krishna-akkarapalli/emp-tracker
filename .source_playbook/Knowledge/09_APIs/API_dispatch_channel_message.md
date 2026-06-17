# API Endpoint — dispatch_channel_message

Category: Collaboration
Endpoint URL: `POST /api/v1/collaboration/channels/{id}/messages`
Tauri Command: `dispatch_channel_message`

## Parameters & Payload Format
- **Request Data:** `SendMessageReq { message_encrypted: String }`
- **Response Data:** `i64 (Message ID)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_channel_messages]]
