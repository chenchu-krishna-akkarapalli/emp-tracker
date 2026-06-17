# API Endpoint — get_local_enterprise_summary

Category: AI Monitoring
Endpoint URL: `GET /api/v1/ai-monitoring/enterprise/summary`
Tauri Command: `get_local_enterprise_summary`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `EnterpriseSummaryDto { total_spend: f64, active_sessions_count: i32, total_tokens_input: i64, total_tokens_output: i64 }`

## Database Connections (Graph Links)
- **Database Table:** [[DB_ai_usage_telemetry]]
