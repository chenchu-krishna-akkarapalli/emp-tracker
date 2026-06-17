# API Endpoint — submit_trip_request

Category: Expenses
Endpoint URL: `POST /api/v1/expense/trips`
Tauri Command: `submit_trip_request`

## Parameters & Payload Format
- **Request Data:** `SubmitTripReq { purpose: String, destination: String, start_date: String, end_date: String }`
- **Response Data:** `i64 (Trip ID)`

## Database Connections (Graph Links)
- **Database Table:** [[DB_travel_trips]]
