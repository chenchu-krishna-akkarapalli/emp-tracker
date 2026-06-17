# API Endpoint — submit_timesheet_entry

Category: Timesheets
Endpoint URL: `POST /api/v1/timesheets/entries`
Tauri Command: `submit_timesheet_entry`

## Parameters & Payload Format
- **Request Data:** `SubmitTimesheetEntry { task_id: i64, date_string: String, hours: f64, notes: Option<String> }`
- **Response Data:** `String (Entry ID)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_timesheet_entries]]
