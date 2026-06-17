# API Endpoint — get_travel_trips

Category: Expenses
Endpoint URL: `GET /api/v1/expense/trips`
Tauri Command: `get_travel_trips`

## Parameters & Payload Format
- **Request Data:** `None`
- **Response Data:** `Vec<TravelTripDto { id: i64, employee_id: i64, purpose: String, destination: String, start_date: String, end_date: String, status: String }>`

## Database Connections (Graph Links)
- **Database Table:** [[DB_travel_trips]]
