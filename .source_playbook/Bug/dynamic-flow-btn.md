# Goal: Real-Time Cross-Device Punch State Sync, Auto-Checkout Flow, and Telemetry Board

## Role
You are a Senior Full-Stack Security & Real-Time Systems Architect (Tauri 2 + Rust Core + React 19 + SSE/WebSockets) specializing in high-fidelity attendance workflows, multi-platform state machines, and tamper-proof telemetry reporting.

## Clear Goals
1. **Auto-Checkout Concurrent Sessions**: If an employee has an active check-in session on one device (e.g., Desktop/Web) and then punches in from a new device (e.g., Mobile), the system must automatically check out/punch out the previous device's active session, and record a new punch-in for the mobile session. 
2. **Cross-Device UI Synchronisation**: Broadcast state updates via SSE (`/api/v1/attendance/monitor/stream` and `/api/v1/attendance/stream`). Secondary open sessions (e.g., Web, Desktop) must receive this event, query their new state from the backend, update their button state to "Punch Out", and display: `"Punched in via Mobile [Device Specs]"`.
3. **Complete Transparency Telemetry Table**: In `HRLiveMonitor.tsx`, expand the simple status row into a comprehensive, tabular audit board displaying:
   - **Employee Details**: Employee ID, Full Name, and Assigned Shift.
   - **Check-In Telemetry**: Punch-In Date/Time, Punch-In Device (Web/Desktop/Mobile), and Geolocation coords (with verification map link).
   - **Check-Out Telemetry**: Punch-Out Time and Punch-Out Device.
   - **System Telemetry**: IP address and Device Configuration (OS version, CPU cores, RAM).
   - **Ideal Time**: Real-time ticking shift duration computed from the backend monotonic clock stream.
   - **Security Status**: A visual cryptographic validation badge (`🛡 Verified` or `⚠ Tampered`).
4. **Backend-Driven Authoritative Button States**: The check-in/out button on both Mobile, Desktop, and Web must be bound strictly to the backend state machine (Tauri command `get_attendance_state` and server endpoint `/api/v1/attendance/state`).

## Constraints
1. **Zero-Trust Validation**: Punch-out conversions, device configurations, and IPs must be parsed natively in the backend/Rust core, never trusted from raw frontend JavaScript parameters.
2. **Alternating Sequence Rule**: The database must enforce strict alternating sequence (`in` followed by `out`) for logs. The auto-checkout routine must insert a valid `out` record before the new `in` record.
3. **PII Protection**: Device specs and GPS location logs are classified as PII. They must be encrypted at rest and only decrypted when requested by an actor with `AttendanceClearance::ADJUST_TIMELOGS`.

## Success Criteria
1. A user logged into both the Desktop app and Web browser sees both screens display "Punch In". The user then punches in from their Mobile app.
2. The server automatically closes the open check-in on other devices, creating a punch-out record for them.
3. Desktop and Web screens instantly receive the broadcast event, query their new state, transition their button to "Punch Out", and display: `"Active Punch-In: Mobile (Android 13, 8-Core, 12GB RAM)"`.
4. The HR Live Attendance Monitor shows a row rendering: Employee ID, Name, Date, Shift Name, Punch-In Time, Punch-Out Time, Active Ticking Ideal Time, IP, Device Config, GPS Coordinates, and a green "Ledger Verified" shield.
5. If a database record is modified manually, the cryptographic verification fails, and the HR Monitor displays a red "Audit Chain Tampered" warning.

## Task
1. **Auto-Checkout Punch Ingestion**: Refactor the punch ingestion logic in `server/src/main.rs` to automatically check out the previous device session when a punch-in is received from a new device.
2. **Expose Shift Details**: Update the `MonitorMemberDto` in `server/src/attendance.rs` and `src-tauri/src/modules/attendance.rs` to include date, shift name, and separated punch-in/out device configurations.
3. **UI Roster Grid Refactoring**: Update `HRLiveMonitor.tsx` to render all detailed telemetry columns.
4. **My Attendance Telemetry Panel**: Update `TimeView.tsx` to display verified device specs, IP address, location, and the ticking authoritative shift timer.

## Steps
1. **Refactor Ingestion Logic in `server/src/main.rs`**:
   - In `server/src/main.rs` inside the sync-punch loop, if the user is already clocked in (`le == "in"`) and the punch workstation ID differs (`*lws != workstation`):
     - Automatically insert a `punch_events` record with type `"out"` for the old workstation ID with the current server timestamp.
     - Append a `punch_events` record with type `"in"` for the new workstation ID/mobile device.
     - Log both events to the hash-chained audit ledger.
2. **Update DTOs & DB Queries**:
   - Extend `MonitorMemberDto` with fields: `employee_id`, `shift_name`, `date`, `punch_in_device_specs`, `punch_out_device_specs`, `ip_address`, `latitude`, `longitude`, `chain_verified`.
   - Update the SQL query in `server/src/attendance.rs` to join `rota_assignments` and `shift_templates` to retrieve the current shift name for each employee.
3. **Re-Wire React Button Status**:
   - Refactor `TimeView.tsx` so that `clockedIn` and `nextEvent` are strictly bound to `state?.last_event_type`.
   - Ensure the UI button queries `get_attendance_state` on mount and focus, rather than keeping temporary local states.
4. **Expand HR Live Monitor Columns**:
   - Modify the layout in `HRLiveMonitor.tsx` from `grid-cols-[1fr_auto_auto]` to a wider, multi-column responsive grid/table rendering all telemetry details (Date, Employee ID, Shift, Punch-In details, Punch-Out details, IP, Device specs, Location, and Verification badge).
5. **Verify SSE Broadcasts**:
   - Confirm that the `attendance_sync` channel emits both the auto-generated `out` event and the new `in` event, forcing other active client sessions to re-query the hub state immediately.

## Rules
- **Bi-directional Reset**: If any session executes a manual "Punch Out", all other devices must immediately reset to the "Punched Out" (idle) state upon receiving the event.
- **Fail-Secure**: If shift template mappings or device parameters fail to load during auto-checkout, roll back the transaction and return a warning.

## Information
- **Postgres Table Reference**: `punch_events`
- **SQLite Table Reference**: `punch_queue`
- **Tauri Commands**: `get_attendance_state`, `get_attendance_monitor`, `punch`
- **Axum API Route**: `/api/v1/attendance/monitor`, `/api/v1/attendance/state`

## Output
- **Auto-Checkout Handler**: Modified punch processing in `server/src/main.rs`.
- **Roster Telemetry DTO**: Modified `MonitorMemberDto` and query in `server/src/attendance.rs` and `src-tauri/src/modules/attendance.rs`.
- **Expanded Manager UI**: Updated `HRLiveMonitor.tsx` rendering all device, location, time, and security parameters in explicit columns.
- **Refactored Employee Widget**: Updated `TimeView.tsx` with backend-driven buttons.

---

## RESOLUTION (2026-06-13)

Builds on `attendance-smart` + `button-dynamic`/`attendence-flow` (already resolved).
**New work, verified end-to-end:**

1. **Auto-checkout (§1)** — `server/src/main.rs::sync_punch` no longer *blocks* a punch-in
   from a new device while clocked in elsewhere; it inserts an `out` for the previous
   workstation (`device_sig='auto-checkout'`, `device_type='Auto'`) timestamped at the new
   punch's instant, hash-chained + audited as `attendance.auto_checkout`, then records the
   new `in`. Alternating sequence stays valid; no orphaned session. *Verified:* sequence
   `in@DESKTOP-A → out@DESKTOP-A(auto) → in@MOBILE-B`, punch returns OK (not blocked), audit row written.
   (Same-device double-in is still a sequence error; cross-device check-OUT mismatch still
   blocks as Device Mismatch.)
2. **Transparency table (§3)** — `MonitorMemberDto` (hub + core) gained `employee_code`,
   `shift_name`, `ideal_minutes`, `punch_in_unix_ms`, `punch_out_unix_ms`. The monitor query
   joins `rota_assignments ⋈ shift_templates` for today's shift; ideal minutes =
   `popcount(slot_mask) × 60`. `HRLiveMonitor.tsx` is now a wide, horizontally-scrollable
   **table**: ID · Employee (+ shield) · Shift/Ideal · Date · Punch-In · Punch-Out · On-Shift
   (authoritative ticking timer) · Device/Config · IP · Location (OSM pin). *Verified:* row
   shows `status=in device_type=Mobile shift=General ideal=480 (8h)` with in/out times.
   **Critical fix:** monitor `ORDER BY` gained `p.id DESC` so the auto-`out` and new `in`
   (which share a timestamp) resolve to the new `in` as "latest".
3. **Backend-authoritative buttons (§4)** + active badge + ledger shields were delivered in
   `button-dynamic` (`get_attendance_state` / `/attendance/state`, SSE re-query, `chain_verified`).

### Notes
- The auto-checkout `out` carries minimal telemetry (it's a server-synthesized event); the
  active session's device details come from the new `in`.
- Legacy pre-canonical punches still verify red for EMP-9000 (known dev-data artifact — see
  button-dynamic resolution); freshly-chained employees verify green.