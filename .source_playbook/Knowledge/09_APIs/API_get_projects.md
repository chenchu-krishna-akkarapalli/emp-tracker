# API Endpoint — get_my_projects

Category: Timesheets
Endpoint URL: `GET /api/v1/timesheets/projects`
Tauri Command: `get_my_projects`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<ProjectDto { id: i64, name: String, customer_name: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_projects]], [[DB_project_allocations]]
