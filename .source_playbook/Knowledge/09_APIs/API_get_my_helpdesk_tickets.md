# API Endpoint — get_my_helpdesk_tickets

Category: Helpdesk
Endpoint URL: `GET /api/v1/helpdesk/tickets`
Tauri Command: `get_my_helpdesk_tickets`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<HelpdeskTicketDto { id: i64, title: String, category: String, status: String, sla_deadline: String, is_anonymous: bool, encrypted_payload: String, created_at: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_helpdesk_tickets]]
