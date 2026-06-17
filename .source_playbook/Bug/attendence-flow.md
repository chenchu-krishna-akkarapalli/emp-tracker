# Goal: Real-Time Cross-Device Punch State Sync, Telemetry Rendering, and Cryptographic Verification

## Role
You are a Senior Full-Stack Security & Real-Time Systems Architect (Tauri 2 + Rust Core + React 19 + SSE/WebSockets) specializing in high-fidelity attendance workflows and tamper-proof telemetry reporting.

## Clear Goals
1. **Cross-Device Flow Synchronization**: When an employee punches in from one device (e.g., Mobile), all other open sessions (e.g., Web, Desktop) must automatically convert their button state from "Punch In" to "Punch Out" in real-time. The interface must display an active badge: `"Punched in via Mobile [Device Specs]"`.
2. **Complete Telemetry & Audit Rendering**: Display a complete breakdown of attendance parameters in both the HR Live Monitor and the employee's "My Attendance" module:
   - **Punch details**: Punch-in time, punch-out time, date, employee ID, and assigned shift.
   - **Ticking Timer**: Monotonically-derived ideal shift duration ticking in real-time.
   - **Device telemetry**: Device type, hardware configuration (CPU cores, RAM, OS version), and IP address.
   - **Location details**: High-accuracy GPS coordinates (Latitude/Longitude) and geofencing verification status.
3. **Advanced Tamper-Proofing & Transparency**: Implement a visual cryptographic validation status ("Verified Chain" badge) in the UI. This badge confirms that the punch's signature and database ledger hash-chain are mathematically intact.

## Constraints
1. **Immutable Chain Checks**: The UI must verify the hash-chain integrity for the logs before rendering the "Verified" badge. If a log has been modified directly in the database bypass-style, flag it with a tamper warning.
2. **Authoritative Client Buttons**: The transition of the check-in button (from "Punch In" to "Punch Out") on secondary devices must be driven by validated SSE stream events from the Rust core, not local client-side state prediction.
3. **PII Isolation**: Complete device specs and GPS location logs are classified as PII. They must be encrypted at rest and only decrypted when requested by an actor with `AttendanceClearance::ADJUST_TIMELOGS`.

## Success Criteria
1. A user logs into both the Desktop app and Web browser. The buttons on both display "Punch In". The user then punches in from their Mobile app.
2. Instantly, the Desktop and Web buttons transition to "Punch Out" and display the telemetry label: `"Active Punch-In: Mobile (Android 13, 8-Core, 12GB RAM) at [Time]"`.
3. The HR Live Attendance Monitor shows a table rendering all details: Employee ID, Shift, Date, Punch-In Time, Punch-Out Time, Monotonic Ideal Elapsed Time, IP, Device Config, GPS Coordinates, and a green "Ledger Verified" shield.
4. If a database record is modified manually, the cryptographic verification fails, and the HR Monitor displays a red "Audit Chain Tampered" alert.

## Task
1. **Real-Time Punch Flow Broker**: Refactor the SSE notification system to broadcast `PunchSyncEvent` payloads to all active sessions of the user.
2. **Comprehensive Telemetry Logger**: Update the database schema and insert routines to log complete telemetry parameters (In/Out device, OS, CPU, RAM, IP, Date, Shift, and GPS).
3. **UI Roster Grid Refactoring**: Update `HRLiveMonitor.tsx` and `AttendanceView.tsx` to display all parameters, badges, and validation shields.
4. **Cryptographic Validation Engine**: Implement client-side and server-side verification functions that walk the hash-chain to confirm data integrity.

## Steps
1. **Define Broadcaster Schema**:
   - Create the `PunchSyncEvent` payload schema:
     ```typescript
     interface PunchSyncEvent {
       employeeId: string;
       action: "in" | "out";
       occurredAt: string;
       deviceType: "Mobile" | "Desktop" | "Web";
       deviceSpecs: string;
       shiftId: string;
     }
     ```
2. **Wire State Transition Flow**:
   - Update `spawn_hub_sync_listener` in `src-tauri` and the web SSE hooks.
   - Upon receiving a `PunchSyncEvent` with action `"in"`, update the local UI state to change the button to "Punch Out" and bind the active punch details.
3. **Record Full Device & Shift Telemetry**:
   - Modify the database schema to capture `punch_in_device`, `punch_out_device`, `device_specs`, `shift_id`, `ip_address`, `location_coords`, and `date`.
   - Update `punch` command arguments to receive these specs and save them.
4. **Build Monotonic Shift Timer**:
   - Map the assigned `shift` hours against the backend-authoritative monotonic timer, calculating the ideal time remaining or elapsed.
5. **Implement UI Integrity Shields**:
   - Write a Rust command `verify_ledger_integrity` that validates the cryptographic signatures of the punch logs.
   - Expose the boolean result to the React UI as a green/red verification badge next to each record.

## Rules
- **No Orphaned Sessions**: If a user punches out from any device, all active sessions on other devices must immediately reset to the "Punched Out" (idle) UI state.
- **Hardware-Level Extraction**: Device specs must be retrieved using native APIs (`sysinfo` in Rust / `android.os.Build` in Java), rather than spoofable browser user-agents.

## Information
- **Hash-Chain Verification Logic**: Each record's `chain_hash` is computed as:
  \(Hash_{current} = HMAC\_SHA256(Key_{device}, Hash_{previous} \parallel Payload)\)
- When a state change is broadcasted, all devices verify the signature using the device's public key before updating the UI state.

## Output
- **Sync Middleware**: Real-time event broker in `server/src/notifications.rs` and `src-tauri/src/modules/attendance.rs`.
- **Audit UI Dashboard**: Refactored grid layouts in `HRLiveMonitor.tsx` and `AttendanceView.tsx` rendering all device, location, time, and security parameters.
- **Cryptographic Validator**: Hash-chain checking modules in Rust and TypeScript.

---

## RESOLUTION (2026-06-13)

This spec is the twin of `button-dynamic.md` and was resolved in the same change set —
see the **RESOLUTION** section there for full detail and live-verification results.
Summary: cross-device button transition is driven by re-querying the backend-authoritative
`GET /api/v1/attendance/state` on each `attendance_sync` SSE; the active badge renders
`Active Punch-In: Mobile (Android 13, 8-Core, 12GB RAM) at …` from `device_type` + telemetry;
the HR Monitor + My Attendance render the full telemetry grid with a green "🛡 Ledger Verified"
/ red "⚠ Audit Chain Tampered" shield backed by `verify_chain` walking the per-employee
hash chain (`GET /api/v1/attendance/verify`). Verified: clean chain → verified; bypass-style
row edit → tamper flagged with `broken_at`; restore → verified again.