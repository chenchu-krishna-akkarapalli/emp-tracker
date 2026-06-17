# API Endpoint — get_performance_snapshots

Category: Performance
Endpoint URL: `GET /api/v1/performance/snapshots`
Tauri Command: `get_performance_snapshots`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<PerformanceSnapshotDto { employee_id: i64, employee_code: String, full_name: String, kra_average: Option<f64>, feedback_average: Option<f64>, finalized_rating: Option<f64> }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_kra_records]], [[DB_peer_feedback]], [[DB_employees]]
