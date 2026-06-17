# Claude Code Playbook: Anti-Tamper Time & Attendance Management System

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Anti-Tamper Time & Attendance |
| **Module ID** | `attendance` |
| **Purpose** | Hardware-anchored clock-in/out with geofencing, monotonic-clock tamper detection, and signed punch ledger. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_TIME_ATTENDANCE.md` |
| **Frontend** | `src/modules/attendance/` |
| **Native Core** | `src-tauri/src/modules/attendance.rs` |
| **Shared Types** | `src/types/attendance.ts` |
| **Permission Prefix** | `AttendanceClearance::*` |

**Triggers — load this module when:**
- Implementing punch terminals, geofence checks, or time-manipulation defenses.
- `payroll` (LOP), `leave`, `shifts`, or `timesheets` need verified presence data.

**Dependencies:** `rbac` · `core-hr` · `shifts` (rota tracks) · feeds `payroll`, `leave`, `timesheets`.

---

## Role
The Anti-Tamper Time & Attendance management module coordinates secure, hardware-anchored clock-in/out tracking. It acts as a zero-trust supervisor verifying physical and temporal presence. The module prevents shift log tampering and location spoofing, ensuring high-fidelity attendance records across Desktop, Mobile, and Web platforms.

## Clear Goals
- Validate work hours based on hardware continuous uptime verification rather than trusting mutable OS clock states.
- Restrict punch capability based on exact geographic parameters using high-accuracy coordinates checked via the Haversine formula in native code.
- Cryptographically sign each punch event locally to establish an immutable, sequential audit chain.
- Synchronize attendance data reliably across offline periods, resolving conflicts via authoritative servers and NTP verification.

## Constraints
- Never trust the OS wall clock: boot-timestamp + monotonic uptime variance > 60s ⇒ block and log as tampering.
- Geofence (Haversine) must be calculated and enforced in Rust; only profiles with the `BYPASS_GEOFENCE` clearance bitmask skip this validation check.
- Punch logs must be hash-chained, signed with device-specific keys, and stored in an append-only structure—offline cycles must preserve the exact chronological sequence.
- Location and time validation logic must reside entirely in the native Rust core or backend service layers (never in the frontend code).

## Success Criteria
- The system correctly blocks punch attempts if the geofence check fails for users without the `BYPASS_GEOFENCE` exemption.
- System clock alterations are immediately detected (within 60 seconds threshold of continuous hardware counter drift) and logged as tampering attempts, blocking the action.
- Local SQLite database queues securely store offline clock actions, maintaining precise order, and sync automatically on reconnection.
- Real-time UI updates (active status rings, team lists) correctly reflect the presence state of users based on live backend data streams.

## Task
### Task 1: Haversine Geofencing Middleware
Implement a Haversine distance calculator in the native Rust middleware to filter access coordinates against geographic geofence parameters.

### Task 2: Monotonic Time Verification Engine
Calculate elapsed running duration using monotonic hardware counters to detect and block wall-clock manipulation.

### Task 3: Cryptographically Signed Transaction Queue
Implement a local encrypted, append-only SQLite transaction queue for holding offline clock records securely signed by device-keys.

### Task 4: TSX Punch Terminal Layout
Construct a dashboard visual control including high-accuracy browser geolocation tracking and status indicators.

## Steps
### For Task 1 (Haversine Geofencing Middleware)
1. Implement a Haversine formula calculation method in Rust to determine the distance between the employee's current coordinates and the fixed office location variables.
2. Create a validation gate that blocks the clock-in request if the user is outside the permitted radius, unless their profile contains the `BYPASS_GEOFENCE` bitmask.

### For Task 2 (Monotonic Time Verification Engine)
3. Store the initial device boot timestamp securely in memory when the Tauri application launches.
4. When a punch action is triggered, calculate the expected time by adding the system's continuous uptime counter to that boot timestamp. Compare this against the current clock time.
5. Block the request if the variance between the two calculations exceeds 60 seconds, logging it as a time-manipulation attempt.

### For Task 3 (Cryptographically Signed Transaction Queue)
6. Create an entry ledger system that appends validated punch logs (`employee_id`, `timestamp`, `event_type`, `verified_offline`).
7. Encrypt the offline transaction log tables using local device-specific keypairs.
8. Verify that the system handles multiple offline clock-in and clock-out cycles correctly, maintaining accurate data sequences to push when connectivity is restored.

### For Task 4 (TSX Punch Terminal Layout)
9. Build a tracking dashboard widget that reads high-accuracy device location vectors using browser geolocation APIs.
10. Implement clear visual status rings indicating if the worker is inside or outside active geofence boundaries.

## Rules
- **Clock Integrity Principle:** Never trust the local client OS wall clock. Always compare client time against monotonically tracked device uptime. If variance > 60s, block immediately.
- **Geofence Enforcement:** Geofencing checks must be run in the secure native layer (Rust/Axum Backend). Coordinates cannot be bypassed or modified at the client layer.
- **Clearance Bitmask Rules:**
  - `AttendanceClearance::CAN_PUNCH        = 0b00000001` (Base clock-in/out/ideal-worktime - 7min with all capability using hashing blockchain system with tamper protection)
  - `AttendanceClearance::BYPASS_GEOFENCE  = 0b00000010` (Exempt from office location parameters)
  - `AttendanceClearance::ADJUST_TIMELOGS  = 0b00000100` (Manager override to correct historical log gaps)
  - `AttendanceClearance::OVERRIDE_SHIFTS  = 0b00001000` (HR capability to re-assign rota tracks)
- **Hash-Chain Integrity:** Punch logs must form an append-only chain where each record incorporates the cryptographic hash of the prior block, signed using the device's unique key pair.

## Information
- **Zoho HRMS Parity Rules:**
  - **Multi-Channel Punch Ingestion:** Validates punches from Mobile (native GPS coordinates), Website (IP geofencing/webcam verification), and Desktop (monotonically verified continuous uptime).
  - **Synchronized Clock Integrity:** The sync hub (`server/`) checks all incoming punches against network-level NTP pools, rejecting any desktop or mobile queue items that violate chronological sequence or show temporal anomalies.
  - **AEGIS Firewall Integration:** Punch modifications and manual adjustments are gated by `AttendanceClearance::ADJUST_TIMELOGS` (enforced at G5) and write hashes to the G7 audit ledger.
- **Verification Equations:**
  - `Expected Wall Time = System Boot Wall Time + (Current Monotonic Time - Boot Monotonic Uptime)`
  - `Variance = |Expected Wall Time - Current OS Wall Time|`
  - Block punch if `Variance > 60s`.

## Output
- **Native Rust Source:** `src-tauri/src/modules/attendance.rs`
  - Native implementation of Haversine distance check.
  - Monotonic time tracking, boot timestamp logic, and clock validation rules.
  - Encrypted, device-signed, append-only SQLite transaction table.
- **Frontend TSX Module:** `src/modules/attendance/`
  - TSX Punch Terminal UI displaying status rings (active/inactive state based on location).
  - Geolocation ingestion logic passing coordinates to Tauri IPC commands.
- **Shared Types:** `src/types/attendance.ts`
  - TS exports representing punch logs, coordinates, and permission bitmasks.

## Backend, Frontend Sync Live Desktop, Mobile and Web
This section details the live state-synchronization design between Tauri Desktop, Web, and Mobile environments, ensuring zero-trust verification and continuous availability.

### 1. Offline Queues in Rusqlite (Local Storage)
- **Tauri Desktop & Mobile:** Maintain a local encrypted SQLite database using `rusqlite`. A `pending_punches` queue table records punch events during network outages.
- **Cryptographic Ledger Integrity:** Each queued record stores `id`, `employee_id`, `timestamp`, `event_type`, `latitude`, `longitude`, `monotonic_offset`, `previous_hash`, and a device `signature`. Records form a secure hash chain to prevent deletion or editing of records locally.
- **At-Rest Encryption:** The SQLite file is encrypted using SQLite encryption extensions (SQLCipher or similar) using a key securely derived from the OS Keychain / Keystore / Enclave.

### 2. Live Synchronization & Bearer Token Authentication
- **Transport Security:** Punches are sent to the central Axum sync hub (`server/`) via HTTPS POST requests.
- **Authentication:** Every API request must supply a valid JWT Bearer token inside the `Authorization` header.
- **Network Pools:** During sync, a connection pool handles request retries, implementing exponential backoff.

### 3. Conflict Resolution & Server Validation
- **Sequence Verification:** The sync hub processes batches sequentially. It verifies that the incoming hash chains match the user's previously recorded state.
- **NTP Audit Gateways:** The server validates client-submitted timestamps against trusted NTP network pools. If the offline queue timestamp deviates significantly from estimated clock drift patterns or creates chronology issues with existing online punches (e.g. punches registered on web during the offline window), the queue is flagged for manual audit.
- **Cryptographic Signature Verification:** The server maintains public keys of authorized devices. Any signature mismatch rejects the transaction immediately.

### 4. G1-G7 Firewall Validation Gates
All sync/punch transactions pass through the following layered security gates:
- **G1 (Rate-Limiting / Connection Pool):** Mitigates replay attacks and network congestion from bulk synchronization attempts.
- **G2 (Authentication Gate):** Confirms cryptographic validity of the user's JWT bearer token.
- **G3 (Decryption & PII Protection):** Decrypts coordinates and user-specific details. Enforces anonymity restrictions.
- **G4 (Input Sanitization):** Enforces data boundary formats for geofencing inputs and event descriptors.
- **G5 (Clearance & Logic Verification):** Asserts the client has `AttendanceClearance::CAN_PUNCH`. Computes the client distance to office locations using the **Haversine Geofence** formula:
  $$d = 2R \arcsin\left(\sqrt{\sin^2\left(\frac{\Delta\phi}{2}\right) + \cos(\phi_1)\cos(\phi_2)\sin^2\left(\frac{\Delta\lambda}{2}\right)}\right)$$
  (Blocks requests outside boundaries unless the profile has `AttendanceClearance::BYPASS_GEOFENCE`).
- **G6 (Monotonic Time & Sequencing Check):** Checks the client's **Monotonically Verified Continuous Uptime** variance limit (< 60 seconds) to ensure that the system time has not been spoofed.
- **G7 (Immutable Audit Ledger):** Commits the verified record to the main database ledger, updating the user's presence state and recording hashes.

### 5. SSE Channels (Real-Time UI Propagation)
- **State Streaming:** The sync hub runs Server-Sent Events (SSE) endpoints (e.g., `/api/v1/attendance/sync-stream`) which active Desktop and Web clients connect to.
- **Visual Responsiveness:** As soon as an offline punch is synced (or a new punch is registered on any channel), the hub broadcasts the updated presence status to all related monitors, refreshing visual status rings instantly without costly polling loops.