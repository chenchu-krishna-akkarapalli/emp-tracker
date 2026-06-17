# API Endpoint — get_course_catalog

Category: Learning
Endpoint URL: `GET /api/v1/lms/courses`
Tauri Command: `get_course_catalog`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<CourseDto { id: i64, title: String, description: String, difficulty: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_courses]]
