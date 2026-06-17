# API Endpoint — submit_helpdesk_ticket

Category: Helpdesk
Endpoint URL: `POST /api/v1/helpdesk/tickets`
Tauri Command: `submit_helpdesk_ticket`

## Parameters & Payload Format
- **Request Data:** `SubmitTicketReq { title: String, category: String, is_anonymous: bool, encrypted_payload: String, sla_deadline: String }`
- **Response Data:** `i64 (Ticket ID)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_helpdesk_tickets]]
