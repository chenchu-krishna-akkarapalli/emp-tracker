# API Endpoint — get_active_surveys

Category: Engagement
Endpoint URL: `GET /api/v1/engagement/surveys`
Tauri Command: `get_active_surveys`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<SurveyDto { id: i64, title: String, active_until: String, min_cohort_size: i32 }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_surveys]]
