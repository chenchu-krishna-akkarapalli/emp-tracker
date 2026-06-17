# API Endpoint — send_secure_thread_message

Category: Helpdesk
Endpoint URL: `POST /api/v1/helpdesk/tickets/{id}/message`
Tauri Command: `send_secure_thread_message`

## Parameters & Payload Format
- **Request Data:** `SendMessageReq { message_encrypted: String }`
- **Response Data:** `i64 (Message ID)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_helpdesk_threads]]
