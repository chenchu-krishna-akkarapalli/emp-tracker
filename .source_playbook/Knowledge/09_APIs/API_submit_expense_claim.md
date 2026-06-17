# API Endpoint — submit_expense_claim

Category: Expenses
Endpoint URL: `POST /api/v1/expense/claims`
Tauri Command: `submit_expense_claim`

## Parameters & Payload Format
- **Request Data:** `SubmitExpenseReq { trip_id: i64, category: String, amount: f64, justification: String }`
- **Response Data:** `i64 (Claim ID)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_expense_claims]]
