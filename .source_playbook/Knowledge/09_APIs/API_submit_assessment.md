# API Endpoint — submit_assessment

Category: Learning
Endpoint URL: `POST /api/v1/lms/assessments/submit`
Tauri Command: `submit_assessment`

## Parameters & Payload Format
- **Request Data:** `SubmitAssessmentReq { course_id: i64, score: f64 }`
- **Response Data:** `bool (Passed)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_course_enrollments]]
