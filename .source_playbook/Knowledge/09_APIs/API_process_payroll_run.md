# API Endpoint — process_payroll_run

Category: Payroll
Endpoint URL: `POST /api/v1/payroll/periods/{id}/process`
Tauri Command: `process_payroll_run`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `ProcessResultDto { processed: u32, status: String }`

## Database Connections (Graph Links)
- **Database Table:** [[DB_payroll_entries]], [[DB_employees]]
