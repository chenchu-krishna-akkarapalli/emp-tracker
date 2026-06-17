# API Endpoint — finalize_onboarding_task

Category: Onboarding
Endpoint URL: `POST /api/v1/onboarding/finalize`
Tauri Command: `finalize_onboarding_task`

## Parameters & Payload Format
- **Request Data:** `FinalizeReq { task_id: i64 }`
- **Response Data:** `Void`

## Database Connections (Graph Links)
- **Database Table:** [[DB_onboarding_tasks]] (Updates [[DB_employees]] to active on final tasks)
