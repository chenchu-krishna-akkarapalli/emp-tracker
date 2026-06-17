# API Endpoint — get_local_quota_state

Category: AI Monitoring
Endpoint URL: `GET /api/v1/ai-monitoring/quota`
Tauri Command: `get_local_quota_state`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `QuotaDto { employee_id: i64, model_name: String, token_input: i32, token_output: i32, cost: f64, context: String }`

## Database Connections (Graph Links)
- **Database Table:** [[DB_ai_session_windows]]
