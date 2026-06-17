# API Endpoint — get_payroll_periods

Category: Payroll
Endpoint URL: `GET /api/v1/payroll/periods`
Tauri Command: `get_payroll_periods`

## Parameters & Payload Format
- **Request Data:** `Query { status: Option<String> }`
- **Response Data:** `Vec<PayrollPeriodDto { id: i64, period_label: String, start_date: String, end_date: String, process_mode: String, status: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_payroll_periods]]
