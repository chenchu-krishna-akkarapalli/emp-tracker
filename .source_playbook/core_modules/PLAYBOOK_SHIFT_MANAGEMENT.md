# Claude Code Playbook: Matrix-Based Shift & Rota Scheduling Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Shift & Rota Scheduling Engine |
| **Module ID** | `shifts` |
| **Purpose** | Bitwise 24-hour slot matrices for rota patterns, conflict detection, and labor-compliance checks. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_SHIFT_MANAGEMENT.md` |
| **Frontend** | `src/modules/shifts/` |
| **Native Core** | `src-tauri/src/modules/shifts.rs` |
| **Shared Types** | `src/types/shifts.ts` |
| **Permission Prefix** | `ShiftClearance::*` |

**Triggers — load this module when:**
- Building rota calendars, rotation templates, or overlap/rest-period validation.
- `attendance` needs assigned shift windows or `payroll` needs night-shift multipliers.

**Dependencies:** `rbac` · `core-hr` · consumed by `attendance`, `payroll`.

**Rules & Constraints:**
- Conflict checks are bitwise (`ExistingMask & ProposedMask != 0`) in Rust — never in TSX.
- Rest-period and labor-regulation rules block violating assignments unless `OVERRIDE_CONFLICT` is held.
- Shift allowance multipliers compute natively; the UI only renders results.

**Architecture — expected output:**
`TSX virtualized roster grid` → `IPC firewall gates` → `Rust: commit_rota_assignment (u32 slot masks + rest rules)` → `encrypted SQLite rota cache (offline-capable)`

---

This playbook provides the design for managing rotational shift calendars, workforce scheduling patterns, and automated schedule conflict resolution.

## Role
You are the Senior Full stack Developers Team @.source_playbook/core_modules for `employee-tracker` — a local-first, zero-trust HR Operating System built on Tauri 2 (Rust core) + React 19 + TypeScript + Tailwind CSS 4. Under this role, you are responsible for ensuring that all shift scheduling, roster logic, compliance checking, and shift swap processing are executed strictly within the secure Rust core or the centralized Sync Hub, leaving the TSX frontend to act solely as a high-performance presentation layer.

## Clear Goals
- Provide highly efficient bitwise conflict checking on shift allocations using 32-bit slot matrices.
- Enforce labor-compliance rules, including mandatory rest-period checks and night shift allowance multipliers.
- Implement an offline-first drafting and modification model for team calendars.
- Coordinate a zero-trust shift swap model across Tauri Desktop, Mobile, and Web surfaces.

## Constraints
- **Zero-Trust Validation:** Conflict checks must be performed in the Rust core (or Sync Hub). The frontend must never bypass these validations or compute labor-compliance rules.
- **Clearance Checking:** Roster edits require `ShiftClearance::MODIFY_SCHEDULE` (G5) and pattern creations require `ShiftClearance::DEFINE_PATTERNS` (G5), unless overridden using `ShiftClearance::OVERRIDE_CONFLICT` (G5).
- **Audit Ledger Logging:** Every rota modification or override must be recorded in the cryptographically chained, immutable G7 audit ledger.
- **Local Cache Restriction:** The frontend cannot access the raw SQLite database directly; all data must flow through secure IPC commands or authenticated Sync API requests.

## Success Criteria
- **Rendering Performance:** Fluid rendering of monthly grids with virtualized grid systems, maintaining responsive interaction speeds regardless of team size.
- **Data Consistency:** Zero scheduling overlaps allowed without the specific `OVERRIDE_CONFLICT` clearance.
- **Robust Syncing:** Correct conflict resolution when reconciling offline modifications with the Hub's master schedule.
- **Compliance Enforcement:** Rest periods and shift allowance multipliers are applied accurately in the native engine.

## Task
- **Task 1:** Bitmask Time Slice Matrix Implementation
- **Task 2:** Workforce Compliance Interceptor
- **Task 3:** Local SQLite Rota Cache Architecture
- **Task 4:** Virtualized Calendar Roster Interface

## Steps
### Task 1: Bitmask Time Slice Matrix Implementation
- **Step 1.1:** Represent a 24-hour day as a 32-bit integer array (`u32`), where each active bit matches an allocated working hour block (e.g., General Shift 9 AM - 5 PM is mapped as `0x0001FF00`).
- **Step 1.2:** Write an overlap validation method that checks proposed updates against existing assignments using a bitwise `AND` comparison (`ExistingMask & ProposedMask != 0`).

### Task 2: Workforce Compliance Interceptor
- **Step 2.1:** Create a schedule check method named `commit_rota_assignment` inside the Rust core.
- **Step 2.2:** Implement rest-period verification rules to flag and prevent back-to-back shift assignments that violate corporate policies or labor regulations.
- **Step 2.3:** Apply shift allowance payment multipliers dynamically within the Rust core whenever an assigned time block falls within night shift parameters.

### Task 3: Local SQLite Rota Cache Architecture
- **Step 3.1:** Build a relational table structure to save and track user schedules (`employee_id`, `date_string`, `shift_id`).
- **Step 3.2:** Build a query system that lets managers draft and modify team shift schedules entirely offline.

### Task 4: Virtualized Calendar Roster Interface
- **Step 4.1:** Create a virtualized grid view in the TSX layer to display team schedules smoothly, preventing performance lags when handling large numbers of rows.
- **Step 4.2:** Use the color variables provided by the Rust models to dynamically highlight different shift patterns and display clear conflict warnings in the UI.

## Rules
- **Computational Boundary:** Perform all schedule conflict mathematics and rest-period compliance evaluations strictly on the backend/native core side.
- **Authorization Verification:** Enforce specific permissions before permitting operations:
  - Modifying schedule calendars requires `ShiftClearance::MODIFY_SCHEDULE`.
  - Creating or updating pattern templates requires `ShiftClearance::DEFINE_PATTERNS`.
  - Bypassing slot overlap warnings requires `ShiftClearance::OVERRIDE_CONFLICT`.
- **Shift Swap Sign-offs:** Any shift swaps must contain cryptographically signed approvals from both participating employees, along with a final validation and sign-off by their respective manager.
- **Immutable Recording:** All approved swaps, modifications, and slot conflict overrides must write an entry to the G7 immutable audit ledger.

## Information
### Architectural Bitmask Definitions
* `ShiftClearance::VIEW_ROSTER       = 0b00000001` (Read access for team calendars)
* `ShiftClearance::MODIFY_SCHEDULE   = 0b00000010` (Permission to update subordinate calendars)
* `ShiftClearance::OVERRIDE_CONFLICT = 0b00000100` (Force scheduling despite overlap warnings)
* `ShiftClearance::DEFINE_PATTERNS   = 0b00001000` (Create recurring shift rotation templates)

### Time Slice Matrix Details
A 24-hour day is split into 1-hour slots mapped into a `u32` value (or higher precision if needed). A bit value of `1` indicates that the hour is scheduled/worked.
For example, if a shift spans 09:00 to 17:00 (8 hours total), bits 9 through 16 are set to `1` (which results in `0x0001FF00` or `0b00000000000000011111111100000000`).

## Output
- **Tauri Core Implementation:** `src-tauri/src/modules/shifts.rs` containing `commit_rota_assignment` logic, bitwise validation, rest-period interceptor, and shift allowance calculator.
- **TypeScript Type Definitions:** `src/types/shifts.ts` exporting interface structures for rosters, slots, overrides, and swaps.
- **Virtualized Frontend UI:** React TSX views under `src/modules/shifts/` managing the grid render with zero lag.
- **Database Schema:** SQLite schema definitions for the rota table and local synchronization queue.

## Backend, Frontend Sync Live Desktop, Mobile and Web
To ensure consistent shift and scheduling data across Tauri Desktop, Mobile, and Web surfaces, the system employs an offline-first synchronization architecture integrated with the central Sync Hub.

```mermaid
sequenceDiagram
    participant UI as TSX / Web / Mobile UI
    participant Native as Tauri Core (SQLite Queue)
    participant Gate as AEGIS Firewall (G1-G7)
    participant Hub as Sync Hub (Central DB)
    
    UI->>Native: Modify Schedule Request
    Note over Native: Validate Clearance (ShiftClearance::MODIFY_SCHEDULE)
    Note over Native: Perform Bitwise Check (ExistingMask & ProposedMask)
    Native->>Native: Queue Transaction (rusqlite Offline Queue)
    Native->>Gate: Flush Queue (Bearer Token / HTTPS)
    Gate->>Gate: Perform AEGIS G1-G7 Validation Gates
    Gate->>Hub: Commit to Master Database
    Hub->>Gate: Acknowledge & Broadcast Sync Event
    Gate->>UI: SSE Update (Push notifications to active clients)
```

### 1. Offline Operations Queue (rusqlite)
- Both Desktop and Mobile clients maintain a local `rusqlite` database that caches active rosters.
- Mutations made offline (schedule edits, swap drafts) are written locally to an `offline_sync_queue` table containing serialized payloads, sequential transaction IDs, and timestamps.
- When network connectivity is established, the client flushes this queue sequentially to prevent out-of-order execution.

### 2. Bearer Token Authentication & Gateway Verification
- All communication with the Sync Hub must go through the AEGIS firewall gates using HTTPS.
- Requests must include a valid JSON Web Token (JWT) in the `Authorization: Bearer <token>` header, verifying the user's identity and permissions.

### 3. G1-G7 Firewall Validation Gates
Every scheduling transaction must pass through the AEGIS firewall:
- **G1 (Rate Limiting / TLS):** Filters connection floods and checks secure handshake protocols.
- **G2 (Authentication):** Decodes and validates the client JWT.
- **G3 (Session Validation):** Ensures the session is still active and valid.
- **G4 (Payload Structural Integrity):** Verifies the formatting of the slot matrices and ensures that IDs match correct UUID patterns.
- **G5 (Clearance Checks):** Validates the sender has the required `ShiftClearance` (e.g., `ShiftClearance::MODIFY_SCHEDULE` or `ShiftClearance::DEFINE_PATTERNS`).
- **G6 (Conflict & Business Logic Validation):** Re-runs the bitwise collision checks (`ExistingMask & ProposedMask != 0`) and rest-period audits against the hub database.
- **G7 (Cryptographically Chained Audit Ledger):** Appends the confirmed transaction details to an immutable ledger hash chain for auditability.

### 4. SSE (Server-Sent Events) Channels & Network Pools
- Active clients maintain an SSE subscription to the Sync Hub.
- Once a schedule change is validated and committed, the Sync Hub broadcasts a payload containing the updated schedule chunk or swap status.
- Connected clients consume this message to dynamically update their virtualized calendar interfaces, keeping Web, Mobile, and Desktop platforms in parity.
- The system handles packet drops by checking the local last-received transaction ID against the SSE heartbeats, requesting a full sync differential if a gap is detected.