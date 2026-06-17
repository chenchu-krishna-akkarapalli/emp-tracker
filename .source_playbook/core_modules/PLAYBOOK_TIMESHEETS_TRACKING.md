# Claude Code Playbook: Timesheets & Project Billable Hour Tracking Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Timesheets & Billable Hours |
| **Module ID** | `timesheets` |
| **Purpose** | Project/task allocations, billable vs non-billable logging, and invoice-ready aggregation. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_TIMESHEETS_TRACKING.md` |
| **Frontend** | `src/modules/timesheets/` |
| **Native Core** | `src-tauri/src/modules/timesheets.rs` |
| **Shared Types** | `src/types/timesheets.ts` |
| **Permission Prefix** | `TimesheetClearance::*` |

**Triggers — load this module when:**
- Implementing time logging, weekly grids, approvals, or client-billing exports.
- `attendance` data needs reconciling against logged project hours.

**Dependencies:** `rbac` · `core-hr` · `attendance` (presence cross-check) · feeds finance exports.

---

## Role
The Timesheets & Project Billable Hour Tracking Engine module manages corporate project structures, tracks employee job allocations, logs billable and non-billable time, and generates client invoice-ready timesheet matrices. It establishes secure, native-verified validation logic that guarantees data integrity for financial exports and billing reports across all platforms.

## Clear Goals
- Track corporate project structures with active task schemas (billable vs non-billable).
- Enforce strict daily logging limits (≤ 24 hours per calendar date) checked in the native Rust core.
- Verify timesheet submissions against a secure project allocation registry to ensure employees only log time to assigned projects.
- Apply custom billing rates securely in the native layer, preventing sensitive financial rate details from leaking to the frontend.
- Render dynamic, lag-free weekly virtualized matrices for timesheet cell entry and management.
- Cryptographically sign local logs and sync them reliably to prevent fraud and manipulation.

## Constraints
- Never trust client-side validation for hours, project allocation, or billing rate math; these must be processed and validated exclusively in the Rust native core or Axum sync hub.
- Enforce a hard daily limit of ≤ 24 hours total logged to any single calendar date.
- Reject unassigned project/task entries immediately at the IPC/API boundary.
- Once a week block is set to an approved or locked state, all historical entry modifications within it must be blocked.
- Billing rates must never be dispatched to the frontend; only computed aggregates and total costs are exposed.

## Success Criteria
- Time log entries exceeding 24 hours on a single day or submitted for projects where the user is unassigned are rejected at the native boundary.
- Any attempt to modify logs in an approved or locked week is blocked with an error.
- Unit billing rate values do not appear in any IPC/API payloads transmitted to the client frontend.
- The virtualized TSX weekly grid handles rendering of extensive project and task arrays smoothly without performance lag.
- Sync mechanisms successfully push offline logs in chronological order, automatically highlighting anomalies or attendance mismatches.

## Task
### Task 1: Project Allocation & Task Schema Design
Build a structural Rust schema for project definitions (`ProjectNode`) containing tracking arrays, customer identifiers, and embedded task definitions (`TaskNode`), along with a project allocation registry to verify worker assignments.

### Task 2: Structural Timesheet Validation Middleware
Construct a core processing command named `submit_timesheet_entry` inside the Rust core that prevents logs over 24h/date, edits to locked/approved weeks, or logs to unassigned projects.

### Task 3: Aggregation & Billing Calculation Engine
Implement a background execution loop in the Rust native core to aggregate total hours by project and calculate rates securely, storing changes inside encrypted SQLite.

### Task 4: Virtualized Timesheet Cell Layout (TSX)
Create a virtualized weekly matrix cell grid component in the frontend to record time across tasks, indicating approved/rejected locks, and validating inputs before serialization.

## Steps
### For Task 1 (Project Allocation & Task Schema Design)
1. Build a structural Rust schema for project definitions (`ProjectNode`) containing tracking arrays, customer identifiers, and embedded task definitions (`TaskNode`).
2. Configure a runtime bitmask parameter on individual task definitions to flag them as explicitly `Billable` or `Non-Billable`.
3. Establish an employee allocation registry to verify whether a specific worker identity has been assigned to a project before accepting time entries.

### For Task 2 (Structural Timesheet Validation Middleware)
4. Construct a core processing command named `submit_timesheet_entry` inside the Rust core.
5. Write an automated calculation rule to prevent users from logging more than 24 hours total to a single calendar date.
6. Create an entry validator that blocks incoming modifications to historical log items if the parent week block has been flipped to an approved or locked state.
7. Verify that attempting to log time to an unassigned project ID immediately rejects the transaction at the IPC boundary.

### For Task 3 (Aggregation & Billing Calculation Engine)
8. Implement a background execution loop in the Rust native thread to aggregate total hours by project across configurable date ranges.
9. Apply custom billing rate parameters directly inside the native core layer to calculate costs securely, shielding sensitive rate structures from frontend visibility.
10. Store timesheet changes directly inside a local encrypted SQLite database table using clear transaction tracking rules.

### For Task 4 (Virtualized Timesheet Cell Layout (TSX))
11. Create a virtualized weekly matrix cell grid component in the frontend to record time across tasks without causing rendering lags.
12. Use color states provided by the generated Rust type bindings to highlight rows that have been approved (locked cells) or rejected.
13. Integrate input field checks to prevent character entry errors before payloads are serialized and dispatched down to the Tauri core.

## Rules
- **No Client-Side Financial/Rate Math:** Billing rates and cost calculations must never be exposed to the client. The frontend receives only computed total costs.
- **Strict Daily Limit:** A single user cannot exceed 24 hours of logged time per calendar date.
- **Week Immutability:** Once a weekly timesheet block is marked approved/locked, all entries contained within it are read-only and immutable.
- **Allocation Enforcement:** A worker must be explicitly registered in the project's allocation registry; reject entries for unassigned projects.
- **Clearance Bitmask Rules:**
  - `TimesheetClearance::LOG_HOURS        = 0b00000001` (Base employee capability to log time to assigned tasks)
  - `TimesheetClearance::MANAGE_PROJECTS   = 0b00000010` (Manager authorization to construct projects and task blocks)
  - `TimesheetClearance::APPROVE_TIMESHEET = 0b00000100` (Reviewer access to lock and approve submitted weekly cycles)
  - `TimesheetClearance::EXPORT_FINANCIALS = 0b00001000` (Finance/Admin access to extract metrics for client invoicing)

## Information
- **Zoho HRMS Parity Details:**
  - **Multi-Channel Log Submission:** Employees can record work hours on assigned tasks via Mobile, Website, or Desktop. Offline logs are buffered locally in SQLite and synchronized securely with the hub.
  - **Synchronized Assignment Registry:** Master project assignments and billing rates are held at the sync hub. Local clients download read-only assignment snapshots to check rules before accepting logs offline.
  - **AEGIS Firewall Constraints:** Modifying timesheets is gated by `TimesheetClearance::LOG_HOURS` (G5), approving requires `TimesheetClearance::APPROVE_TIMESHEET` (G5), and billing exports require `TimesheetClearance::EXPORT_FINANCIALS` (G5), with all actions locked in the G7 audit ledger.
- **Architecture expected output:**
  `TSX virtualized weekly matrix` → `IPC firewall gates` → `Rust: submit_timesheet_entry + aggregation loop + native rate math` → `encrypted SQLite signed entries`

## Output
- **Native Rust Source:** `src-tauri/src/modules/timesheets.rs`
  - Rust module implementing `ProjectNode`, `TaskNode`, allocation verification logic, rate calculations, and validation middleware.
- **Frontend TSX Module:** `src/modules/timesheets/`
  - Virtualized weekly timesheet grid matrix with input validation, lock indicators, and IPC integrations.
- **Shared Types:** `src/types/timesheets.ts`
  - Shared type definitions mapping project lists, weekly timesheet rows, approval states, and permission clearances.

## Backend, Frontend Sync Live Desktop, Mobile and Web
This section details the live state-synchronization design between Tauri Desktop, Web, and Mobile environments, ensuring zero-trust verification and continuous availability.

### 1. Offline Queues in Rusqlite (Local Storage)
- **Tauri Desktop & Mobile:** Maintain a local encrypted SQLite database using `rusqlite`. A `pending_timesheet_entries` queue table records timesheet log entries and edits during offline periods.
- **Cryptographic Ledger Integrity:** Each queued offline timesheet record stores `id`, `employee_id`, `project_id`, `task_id`, `date`, `hours`, `previous_hash`, and a device `signature`. Records form a secure hash chain to prevent local manipulation, deletion, or editing.
- **At-Rest Encryption:** The SQLite file is encrypted using SQLCipher with a key securely derived from the OS Keychain, Keystore, or Hardware Enclave.

### 2. Live Synchronization & Bearer Token Authentication
- **Transport Security:** Offline logs are transmitted to the central Axum sync hub (`server/`) via HTTPS POST requests.
- **Authentication:** Every API request must supply a valid JWT Bearer token inside the `Authorization` header.
- **Network Pools:** Synchronization utilizes a connection pool with automatic retries and exponential backoff during connectivity issues.

### 3. Conflict Resolution & Server Validation
- **Double-booking Prevention:** The sync hub processes incoming time logs and validates that total logged hours across Web, Mobile, and Desktop for any single calendar day do not exceed 24 hours.
- **Chronological Auditing:** The server verifies that incoming hash chains match the user's previously recorded state.
- **Reconciliation with Attendance:** The hub cross-checks submitted timesheet logs against verified attendance/presence records to highlight discrepancies (e.g., logging project hours on a day with no presence logs or active leaves). Any anomalies trigger manual audits.

### 4. G1-G7 Firewall Validation Gates
All synchronization and timesheet operations must pass through the following layered security gates:
- **G1 (Rate-Limiting / Connection Pool):** Mitigates replay attacks and network congestion from bulk synchronization attempts.
- **G2 (Authentication Gate):** Confirms cryptographic validity of the user's JWT bearer token.
- **G3 (Decryption & PII Protection):** Decrypts sensitive information and enforces strict anonymity rules.
- **G4 (Input Sanitization):** Enforces data boundary formats, validating project/task IDs and hourly logging formats.
- **G5 (Clearance & Logic Verification):** Asserts the client has `TimesheetClearance::LOG_HOURS` (or `TimesheetClearance::MANAGE_PROJECTS` if configuring structures). Confirms the active state of target projects/tasks and verifies the worker's presence in the project allocation registry.
- **G6 (Timesheet Rules Check):** Enforces daily 24-hour caps and verifies that the weekly block has not been locked/approved.
- **G7 (Immutable Audit Ledger):** Commits the verified record to the main database ledger, updates aggregates, registers cost calculations, and appends cryptographically signed audit trail logs.

### 5. SSE Channels (Real-Time UI Propagation)
- **State Streaming:** The sync hub runs Server-Sent Events (SSE) endpoints (e.g., `/api/v1/timesheets/sync-stream`) which active Desktop and Web clients connect to.
- **Visual Responsiveness:** As soon as a timesheet is logged, edited, or approved, the hub broadcasts the updated weekly status to all related clients, refreshing lock colors and status indicators instantly without polling.