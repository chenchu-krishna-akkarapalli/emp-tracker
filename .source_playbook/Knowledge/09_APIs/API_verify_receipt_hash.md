# API Endpoint — verify_receipt_hash

Category: Expenses
Endpoint URL: `GET /api/v1/expense/receipts/verify`
Tauri Command: `verify_receipt_hash`

## Parameters & Payload Format
- **Request Data:** `Query { hash: String }`
- **Response Data:** `ReceiptVerificationDto { verified: bool, claim_id: Option<i64>, employee_code: Option<String>, amount: Option<f64> }`

## Database Connections (Graph Links)
- **Database Table:** [[DB_expense_claims]], [[DB_employees]]
