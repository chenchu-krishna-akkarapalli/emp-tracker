# API Endpoint — get_okr_objective_tree

Category: OKRs
Endpoint URL: `GET /api/v1/okr/objectives`
Tauri Command: `get_okr_objective_tree`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<OkrObjectiveDto { id: i64, employee_id: Option<i64>, department_id: Option<i64>, title: String, target_year: i32, target_quarter: i32, progress: f64, key_results: Vec<OkrKeyResultDto> }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_okr_objectives]], [[DB_okr_key_results]]
