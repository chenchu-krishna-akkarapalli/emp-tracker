# API Endpoint — get_candidates

Category: Recruitment
Endpoint URL: `GET /api/v1/recruitment/candidates`
Tauri Command: `get_candidates`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<CandidateDto { id: i64, name: String, email: String, onboarding_stage: String, mapped_equipment: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_candidates]]
