# API Endpoint — submit_survey_response

Category: Engagement
Endpoint URL: `POST /api/v1/engagement/surveys/{id}/response`
Tauri Command: `submit_survey_response`

## Parameters & Payload Format
- **Request Data:** `SubmitResponseReq { rating: f64, comments: String }`
- **Response Data:** `Void`

## Database Connections (Graph Links)
- **Database Table:** [[DB_survey_responses]]
