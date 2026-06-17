# API Endpoint — get_onboarding_tasks

Category: Onboarding
Endpoint URL: `GET /api/v1/onboarding/tasks`
Tauri Command: `get_onboarding_tasks`

## Parameters & Payload Format
- **Request Data:** `Query { employee_id: i64 }`
- **Response Data:** `Vec<OnboardingTaskDto { id: i64, employee_id: i64, task_name: String, department_mask: i32, status: String, dependency_id: Option<i64>, document_id: Option<i64> }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_onboarding_tasks]]
