# API Endpoint — get_pending_sanctions

Category: Compensation
Endpoint URL: `GET /api/v1/compensation/revisions/pending`
Tauri Command: `get_pending_sanctions`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<HikeGateDto { id: i64, revision_id: i64, manager_id: i64, rank_level: i32, approved: bool, signature_hash: Option<String> }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_salary_revisions]], [[DB_hike_gates]]
