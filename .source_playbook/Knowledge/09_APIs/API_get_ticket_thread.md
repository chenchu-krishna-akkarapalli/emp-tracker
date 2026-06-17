# API Endpoint — get_ticket_thread

Category: Helpdesk
Endpoint URL: `GET /api/v1/helpdesk/tickets/{id}/thread`
Tauri Command: `get_ticket_thread`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<HelpdeskThreadDto { id: i64, ticket_id: i64, sender_id: i64, message_encrypted: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_helpdesk_threads]]
