# API Endpoint — get_salary_revisions

Category: Compensation
Endpoint URL: `GET /api/v1/compensation/revisions`
Tauri Command: `get_salary_revisions`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<SalaryRevisionDto { id: i64, employee_id: i64, old_salary_id: Option<i64>, new_annual_ctc: f64, proposed_by: i64, status: String, justification: String, sanctioned_at: Option<String>, created_at: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_salary_revisions]]
