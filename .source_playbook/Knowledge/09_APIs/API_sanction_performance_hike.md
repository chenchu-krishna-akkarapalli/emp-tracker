# API Endpoint — sanction_performance_hike

Category: Compensation
Endpoint URL: `POST /api/v1/compensation/revisions/{id}/sanction`
Tauri Command: `sanction_performance_hike`

## Parameters & Payload Format
- **Request Data:** `SanctionReq { approved: bool, signature_hash: Option<String> }`
- **Response Data:** `Void`

## Database Connections (Graph Links)
- **Database Table:** [[DB_hike_gates]], [[DB_salary_revisions]] (Locks and updates [[DB_employee_salaries]] on final signoff)
