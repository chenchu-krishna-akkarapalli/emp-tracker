# Goal: Backend-Authoritative Button States, Cross-Device Sync, and Telemetry Verification

## Role
You are a Senior Full-Stack Security & Real-Time Systems Architect (Tauri 2 + Rust Core + React 19 + SSE/WebSockets) specializing in high-fidelity attendance workflows and tamper-proof telemetry reporting.

## Clear Goals
1. **Backend-Driven Authoritative Button States**: Bind the UI check-in/out button state ("Punch In" / "Punch Out") directly to the backend state machine. The client UI must query the backend for the current status upon mounting, resuming, or receiving a sync signal, ensuring 100% state accuracy and eliminating local prediction errors.
2. **Cross-Device Flow Synchronization**: When an employee punches in from one device (e.g., Mobile), the backend state changes, triggering a real-time SSE broadcast that forces all other open sessions (e.g., Web, Desktop) to immediately query the backend and transition their button state to "Punch Out" with the active badge: `"Punched in via Mobile [Device Specs]"`.
3. **Complete Telemetry & Audit Rendering**: Display a complete breakdown of attendance parameters in both the HR Live Monitor and the employee's "My Attendance" module:
   - **Punch details**: Punch-in time, punch-out time, date, employee ID, and assigned shift.
   - **Ticking Timer**: Monotonically-derived ideal shift duration ticking in real-time.
   - **Device telemetry**: Device type, hardware configuration (CPU cores, RAM, OS version), and IP address.
   - **Location details**: High-accuracy GPS coordinates (Latitude/Longitude) and geofencing verification status.
4. **Advanced Tamper-Proofing & Transparency**: Implement a visual cryptographic validation status ("Verified Chain" badge) in the UI, confirming that the punch's signature and database ledger hash-chain are mathematically intact.

## Constraints
1. **No Frontend State Presumption**: The client frontend must never maintain or toggle the "Punch In / Out" state locally using mock timers or optimistic updates. Every state check must hit the Rust core `get_attendance_state` command.
2. **Immutable Chain Checks**: The UI must verify the hash-chain integrity for the logs before rendering the "Verified" badge. If a log has been modified directly in the database bypass-style, flag it with a tamper warning.
3. **PII Isolation**: Complete device specs and GPS location logs are classified as PII. They must be encrypted at rest and only decrypted when requested by an actor with `AttendanceClearance::ADJUST_TIMELOGS`.

## Success Criteria
1. Upon application launch or focus resume, the check-in button queries the backend and displays the correct option ("Punch In" or "Punch Out") based on the actual database state, in under 100ms.
2. A user logs into both the Desktop app and Web browser. The buttons on both query the backend and display "Punch In". The user then punches in from their Mobile app.
3. Instantly, the Desktop and Web buttons receive the SSE broadcast, re-query the backend status, transition to "Punch Out", and display the telemetry label: `"Active Punch-In: Mobile (Android 13, 8-Core, 12GB RAM) at [Time]"`.
4. The HR Live Attendance Monitor shows a table rendering all details: Employee ID, Shift, Date, Punch-In Time, Punch-Out Time, Monotonic Ideal Elapsed Time, IP, Device Config, GPS Coordinates, and a green "Ledger Verified" shield.

## Task
1. **Backend Status Command**: Expose a Rust command `get_attendance_state` that returns the authoritative active punch status, start time, and active device details.
2. **Real-Time Punch Flow Broker**: Refactor the SSE notification system to broadcast `PunchSyncEvent` payloads to all active sessions of the user, prompting them to refresh their status from the backend.
3. **Telemetry & Audit Logger**: Update the database schema and insert routines to log complete telemetry parameters (In/Out device, OS, CPU, RAM, IP, Date, Shift, and GPS).
4. **UI Roster Grid Refactoring**: Update `HRLiveMonitor.tsx` and `AttendanceView.tsx` to display all parameters, badges, and validation shields.
5. **Cryptographic Validation Engine**: Implement client-side and server-side verification functions that walk the hash-chain to confirm data integrity.

## Steps
1. **Implement Authoritative Backend Status Fetch**:
   - In `src-tauri/src/modules/attendance.rs`, implement `get_attendance_state` to query the SQLite table for the last punch. If `event_type` is `"in"`, return `State: PunchedIn` along with its telemetry and epoch timestamp.
2. **Bind React UI to Backend State**:
   - In `AttendanceView.tsx`, query `get_attendance_state` on mount and focus. Bind the button action and text directly to the returned enum.
3. **Wire SSE State Sync Refresh**:
   - When a `PunchSyncEvent` is received, trigger a callback in the client React hook to re-invoke the `get_attendance_state` command to synchronize the button instantly.
4. **Record Full Device & Shift Telemetry**:
   - Modify the database schema to capture `punch_in_device`, `punch_out_device`, `device_specs`, `shift_id`, `ip_address`, `location_coords`, and `date`.
5. **Build Monotonic Shift Timer**:
   - Map the assigned `shift` hours against the backend-authoritative monotonic timer, calculating the ideal time remaining or elapsed.
6. **Implement UI Integrity Shields**:
   - Write a Rust command `verify_ledger_integrity` that validates the cryptographic signatures of the punch logs.
   - Expose the boolean result to the React UI as a green/red verification badge next to each record.

## Rules
- **No Orphaned Sessions**: If a user punches out from any device, all active sessions on other devices must immediately reset to the "Punched Out" (idle) UI state by querying the backend.
- **Hardware-Level Extraction**: Device specs must be retrieved using native APIs (`sysinfo` in Rust / `android.os.Build` in Java), rather than spoofable browser user-agents.

## Information
- **Hash-Chain Verification Logic**: Each record's `chain_hash` is computed as:
  \(Hash_{current} = HMAC\_SHA256(Key_{device}, Hash_{previous} \parallel Payload)\)
- Querying the backend for the button state ensures that if a punch-in is rejected by the Rust middleware due to geofencing or clock manipulation, the frontend button state will not stay checked-in.

## Output
- **Authoritative Commands**: `get_attendance_state` in `src-tauri/src/modules/attendance.rs`.
- **Sync Middleware**: Real-time event broker in `server/src/notifications.rs` and `src-tauri/src/modules/attendance.rs`.
- **Audit UI Dashboard**: Refactored grid layouts in `HRLiveMonitor.tsx` and `AttendanceView.tsx` rendering all device, location, time, and security parameters.
- **Cryptographic Validator**: Hash-chain checking modules in Rust and TypeScript.

---

## RESOLUTION (2026-06-13) — also resolves `attendence-flow.md` (same spec)

**Verified end-to-end against the live hub.** Builds on the smart-attendance work
(device telemetry, hash chain, cross-surface SSE).

1. **Backend-authoritative button state (no local presumption)** — new hub
   `GET /api/v1/attendance/state` is the single source of truth (latest punch +
   active-device telemetry + `chain_verified`). The clients query the BACKEND, never a
   local guess: web `transport.attendanceState()` → hub; desktop/mobile
   `get_attendance_state` now queries the hub over reqwest (falls back to the local
   SQLite queue only when offline). *Verified:* `state` returns
   `status=out device_type=Mobile os="Android 13" chain_verified=true`.
2. **Cross-device SSE re-query** — on every `attendance_sync` the client RE-INVOKES
   `attendanceState()` (TimeView), so a punch on any device flips the button on all
   others by re-reading authoritative state — not by trusting the event payload.
3. **`device_type` ("Web"|"Desktop"|"Mobile")** — new column on `punch_events`
   (Postgres) + `punch_queue` (SQLite **v16**); native on desktop/mobile
   (`attendance::device_type`, `#[cfg(target_os="android")]`), `"Web"` from the browser.
   Drives the active badge `Active Punch-In: Mobile (Android 13, 8-Core, 12GB RAM) at …`.
4. **Ledger verification + shields** — `verify_chain` walks the per-employee hash chain
   (`GET /api/v1/attendance/verify`; desktop `verify_ledger_integrity` command).
   `MonitorMemberDto` and `AttendanceStateDto` carry `chain_verified`; the UI renders a
   green "🛡 Ledger Verified" or red "⚠ Audit Chain Tampered" shield (HR Monitor rows +
   My Attendance). The chain link was canonicalized to epoch-ms
   (`attendance::chain_link`) so it round-trips out of Postgres exactly — RFC3339
   formatting drift would false-flag tamper. *Verified:* clean chain → `verified=true (2)`;
   a single bypass-style row edit → `verified=false` with `broken_at`; correct restore →
   `verified=true`. Pure unit test `chain_link_is_deterministic_and_tamper_sensitive`.
5. **Full telemetry grid** — HR Monitor rows show device type/OS/specs, IP, last-punch
   time, GPS pin (OpenStreetMap), live monotonic timer, and the integrity shield;
   My Attendance shows the active badge + signature + timer + shield.

### Notes / honest scope
- The append-only DB trigger is the FIRST integrity defense (blocks UPDATE/DELETE); the
  hash-chain is the SECOND (catches a superuser who disables the trigger). The tamper test
  required `DISABLE TRIGGER`, exactly the bypass the spec describes.
- Shift mapping (`shift_id`) and at-rest coordinate encryption remain follow-ups; coords
  are clearance-gated (`ADJUST_TIMELOGS`) in the monitor today.
- Hardware-Level extraction is native on desktop/mobile (`sysinfo`-style via std);
  web telemetry is browser-derived (workstation_id stays the server-anchored binding key).