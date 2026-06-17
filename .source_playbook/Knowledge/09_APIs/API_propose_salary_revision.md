# API Endpoint — propose_salary_revision

Category: Compensation
Endpoint URL: `POST /api/v1/compensation/revisions/propose`
Tauri Command: `propose_salary_revision`

## Parameters & Payload Format
- **Request Data:** `ProposeRevisionReq { employee_code: String, new_annual_ctc: f64, justification: String }`
- **Response Data:** `i64 (Revision ID)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_salary_revisions]]
