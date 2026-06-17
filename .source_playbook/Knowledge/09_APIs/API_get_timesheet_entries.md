# API Endpoint — get_my_timesheet_entries

Category: Timesheets
Endpoint URL: `GET /api/v1/timesheets/entries`
Tauri Command: `get_my_timesheet_entries`

## Parameters & Payload Format
- **Request Data:** `Query { start_date: String, end_date: String }`
- **Response Data:** `Vec<TimesheetEntryDto { id: i64, employee_id: i64, task_id: i64, date_string: String, hours: f64, notes: Option<String>, status: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_timesheet_entries]]
