# API Endpoint — get_expense_claims

Category: Expenses
Endpoint URL: `GET /api/v1/expense/claims`
Tauri Command: `get_expense_claims`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<ExpenseClaimDto { id: i64, trip_id: Option<i64>, employee_id: i64, category: String, amount: f64, currency: String, receipt_file_hash: String, compliance_status: String, justification: Option<String>, reimbursed_at: Option<String> }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_expense_claims]]
