# API Endpoint — get_collaboration_channels

Category: Collaboration
Endpoint URL: `GET /api/v1/collaboration/channels`
Tauri Command: `get_collaboration_channels`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<ChannelDto { id: i64, name: String, department_id: Option<i64> }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_channels]]
