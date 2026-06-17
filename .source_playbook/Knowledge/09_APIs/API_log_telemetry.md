# API Endpoint — log_cli_invocation_local

Category: AI Monitoring
Endpoint URL: `POST /api/v1/ai-monitoring/telemetry`
Tauri Command: `log_cli_invocation_local`

## Parameters & Payload Format
- **Request Data:** `TelemetryReq { model_name: String, token_input: i32, token_output: i32, cost: f64, context: String }`
- **Response Data:** `CostResultDto { cost: f64 }`

## Database Connections (Graph Links)
- **Database Table:** [[DB_ai_usage_telemetry]], [[DB_ai_session_windows]]
