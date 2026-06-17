# API Endpoint — get_course_enrollments

Category: Learning
Endpoint URL: `GET /api/v1/lms/enrollments`
Tauri Command: `get_course_enrollments`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<CourseEnrollmentDto { id: i64, employee_id: i64, course_id: i64, progress: f64, status: String, completed_at: Option<String>, created_at: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_course_enrollments]]
