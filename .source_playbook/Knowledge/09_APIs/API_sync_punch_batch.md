# API Endpoint — punch / sync_punch_queue

Category: Attendance
Endpoint URL: `POST /api/v1/sync/punch`
Tauri Command: `punch / sync_punch_queue`

## Parameters & Payload Format
- **Request Data:** `PunchBatch { events: Vec<PunchEvent { employee_id: i64, event_type: String, occurred_at: DateTime, verified_offline: bool, device_sig: String, device_fp: Option<String>, device_os: Option<String>, device_specs: Option<String>, ip_address: Option<String>, latitude: Option<f64>, longitude: Option<f64>, device_type: Option<String> }> }`
- **Response Data:** `SyncReceipt { accepted: usize, status: String }`

## Database Connections (Graph Links)
- **Database Table:** [[DB_punch_queue]]
