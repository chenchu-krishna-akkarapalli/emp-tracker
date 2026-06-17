# Claude Code Playbook: Local-First Employee Offboarding & Exit Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Exit & Offboarding Engine |
| **Module ID** | `exit-offboarding` |
| **Purpose** | Resignation/termination flows, cross-department clearance matrix, handovers, and archival locking. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_EXIT_OFFBOARDING.md` |
| **Frontend** | `src/modules/exit-offboarding/` |
| **Native Core** | `src-tauri/src/modules/exit_offboarding.rs` |
| **Shared Types** | `src/types/exit-offboarding.ts` |
| **Permission Prefix** | `ExitClearance::*` |

**Triggers — load this module when:**
- Processing resignations, terminations, clearance checklists, or experience letters.
- Reporting lines must be re-routed or profiles transitioned `Active` → `Terminated`.

**Dependencies:** `rbac` · `core-hr` (status + reporting lines) · `documents` (letters) · `payroll` (final settlement) · `workflow-automation` (checklists).

**Rules & Constraints:**
- Full clearance requires every checklist item signed by a matching `SIGN_OFF_DEPT` bitmask.
- Final approval blocked until all subordinates are re-assigned to a new manager.
- `Terminated` rows lock instantly — no further self-service entry; archives are immutable.

**Architecture — expected output:**
`TSX exit journey tracker` → `IPC firewall gates` → `Rust: update_clearance_status + reallocate_reporting_associations + signed letter generator` → `encrypted SQLite locked archive`

---

## Role
You are the Senior Full stack Developers Team @.source_playbook/core_modules for `employee-tracker` — a local-first, zero-trust HR Operating System built on **Tauri 2 (Rust core) + React 19 + TypeScript + Tailwind CSS 4**.

In executing this playbook, the developer/agent acts as a platform security and compliance architect. The role demands implementing a rock-solid, zero-trust offboarding and exit processing engine that securely updates employment states, prevents data leaks of PII, enforces department checklists, and securely locks terminated records in the native SQLite database.

## Clear Goals
- Build a secure, local-first engine for resignation submission, termination tracking, and exit clearance processing, integrated with the `core-hr` module to trigger offboarding flows on status change to `ExitInProgress`.
- Attain parity with ZOHO HRMS exit management capabilities, including custom exit questionnaires, multi-department sign-offs, manager transition handovers, and certificate generation.
- Enforce strict state management that transitions employee profiles from `Active` to `ExitInProgress` and finally to `Terminated` while ensuring immutable archival states.
- Ensure that the entire lifecycle functions seamlessly across Desktop (Tauri), Mobile, and Web, with live state synchronization and instant access revocation.

## Constraints
- **People Module Integration Triggers:** The transition of an employee's status to `ExitInProgress` in `core-hr` must automatically instantiate the multi-department clearance checklists and trigger subordinate manager reassignment check via `reallocate_reporting_associations`.
- **Bitmask Clearance Verification:** Every checklist item requires verification from a user possessing the specific `SIGN_OFF_DEPT` bitmask.
- **Reporting Re-assignment Lock:** Final approval of the exit cannot occur if the departing manager has active subordinates. They must all be reallocated first via `reallocate_reporting_associations`.
- **Status Change to Terminated & Immediate Revocation:** Once the final clearance approval is completed (using `ExitClearance::FINAL_SETTLEMENT`), the employee's status in `core-hr` is updated to `Terminated`, which must immediately revoke all session tokens and OAuth bearer tokens across all connected client interfaces (Desktop, Mobile, Web).
- **Immediate Identity Row Lockout:** Once the status is transitioned to `Terminated`, all self-service access on all client apps must be revoked and locked out instantly.
- **Immutable Ledger Entry:** All state changes, manager reassignments, signature validations, and token revocations must write cryptographically chained audit trails to the local ledger (Gate G7).
- **PII Encryption Boundary:** Securely encrypt personal information before archiving to database storage.

## Success Criteria
- Transitioning an employee's status in `core-hr` to `ExitInProgress` successfully instantiates the checklist checkpoints and blocks offboarding completion until subordinates are reallocated.
- The exit registry rejects resignation submissions if required exit reason attachments are missing.
- Clearance checkpoints (up to 10 distinct entities) enforce checks requiring corresponding role clearance bits before toggling.
- Subordinate mapping successfully blocks offboarding finalization until zero active subordinates remain linked.
- Re-routing manager foreign keys via `reallocate_reporting_associations` completes successfully, freeing the departing manager of reporting lines.
- Completing final clearance updates status to `Terminated` and propagates real-time session invalidation, rendering all client tokens revoked.
- Cryptographically verified Relieving Certificates and Experience Statements compile successfully in Rust.
- Status locks propagate correctly to the central hub, triggering real-time session termination events on all connected platforms.

## Task
- **Task 1: Micro-Component A - Exit Request Registry & Validation**
  Design and construct the data models and validation gates for lodging exit and resignation records, integrated with the `core-hr` module's status state-machine.
- **Task 2: Micro-Component B - Cross-Department Clearance Matrix**
  Build the multi-department clearance validation engine and state-tracker initialized automatically when status becomes `ExitInProgress`.
- **Task 3: Micro-Component C - Reporting Line Association Handovers**
  Build manager-subordinate reallocation utilities (`reallocate_reporting_associations`) that check active connections, re-route reporting lines to new managers, and block progress until clean.
- **Task 4: Micro-Component D - Archive Processing, Session Revocation & UI Tracking (TSX)**
  Build user-facing tracking panels, document compilation scripts, profile locking mechanisms, and bearer token revocation routines triggered by the final transition to `Terminated`.

## Steps
### Task 1: Micro-Component A - Exit Request Registry & Validation
1. Construct a structured Rust schema for departure records (`ExitRequest`) featuring fields for tracking identifiers, departure categories (`Resignation`, `Termination`, `Deceased`), clear reasoning texts, and target Last Working Days (`LWD`).
2. Build a field-level check to make document attachments mandatory based on the exit reason configuration.
3. Program an access validation check to restrict self-service resignation triggers to roles with the `INITIATE_EXIT` bitmask.
4. Implement integration listener: when the employee profile status in the `core-hr` module transitions to `ExitInProgress`, automatically instantiate the offboarding checklist (the cross-department clearance checkpoints) and invoke `reallocate_reporting_associations` for any active subordinates.

### Task 2: Micro-Component B - Cross-Department Clearance Matrix
1. Implement a checklist engine supporting up to 10 distinct clearance checkpoints (e.g., IT Hardware Return, Finance Debt Settlement, HR Document Recovery).
2. Program a command named `update_clearance_status` that requires an intersecting department bitmask matching the `SIGN_OFF_DEPT` configurations.
3. Enforce a strict dependency check preventing a request from moving to a fully cleared state if any individual clearance checklist item remains un-checked.

### Task 3: Micro-Component C - Reporting Line Association Handovers
1. Build a mapping utility to check if a departing employee has active subordinates.
2. Create a reassignment processor named `reallocate_reporting_associations` that re-routes subordinate manager foreign keys to a new reporting manager.
3. Block final clearance approval actions until all reporting associations are verified and assigned to a new manager.

### Task 4: Micro-Component D - Archive Processing, Session Revocation & UI Tracking (TSX)
1. Build a split-pane dashboard workspace in the TSX layer displaying personal exit tracking progress on one side and a master administrative tracking matrix on the other.
2. Build a secure document generation command inside the Rust layer to compile relieving certificates and experience statements using local document templates.
3. Implement a final system transition process that toggles an employee profile state from `ExitInProgress` to `Terminated` inside your local encrypted SQLite tables, triggers revocation of all active session and bearer tokens, and instantly locks the account from making future self-service system entries.

## Rules
- **Access Privilege Bitmasks:**
  - `ExitClearance::INITIATE_EXIT    = 0b00000001` (Submit resignation / initiate termination)
  - `ExitClearance::SIGN_OFF_DEPT    = 0b00000010` (Department clearance sign-off authority)
  - `ExitClearance::MANAGE_ROUTING   = 0b00000100` (Reassign subordinate keys)
  - `ExitClearance::FINAL_SETTLEMENT = 0b00001000` (Lock records, generate documents)
- **Zero-Trust Firewall Gates:**
  - Gate G5: Perform mandatory bitmask validation before allowing any IPC dispatch of `INITIATE_EXIT`, `SIGN_OFF_DEPT`, or `FINAL_SETTLEMENT`.
  - Gate G7: Generate an append-only, tamper-evident audit ledger record for every resignation, department clearance check, manager reallocation, and archival lock action.
- **People Module Integration Rules:**
  - The transition of status to `ExitInProgress` in `core-hr` is the sole catalyst that unlocks the clearance checklist initialization and blocks final exit validation until `reallocate_reporting_associations` runs to completion.
  - The final clearance (`FINAL_SETTLEMENT`) acts as the state switch to `Terminated`, which automatically initiates bearer token revocation across the sync pool and invalidates all frontend sessions.
- **State Transition Constraint:** Employee record locks are irreversible. Profile status transition to `Terminated` must disable all authentication and API calls for that user account immediately on all platforms.

## Information
This playbook provides the architecture for an automated, secure Employee Offboarding and Exit Management module. It governs resignation processing, multi-department asset and clearance tracking, operational association handovers, exit interview logging, and status transitions to maintain strict data compliance.

Offboarding bridges active data states with historical compliance archiving. In a local-first container, the system must process sensitive data changes (like changing reporting managers or updating access states) at the native boundary. The untrusted TypeScript (`.tsx`) layer renders task trackers, while the Rust Core acts as a stateful machine validating termination constraints and generating signed exit documents.

### Exit Journey Architecture Flow Diagram
```
[ .TSX WORKSPACE VIEW ]                [ NATIVE TRANSPORT BRIDGE ]             [ ENCRYPTED LEDGER STORAGE ]
+------------------------------------+                                      +------------------------------------+
| Exit Journey Tracker               |                                      | Exit State Processing Middleware   |
|                                    |       JSON Pipeline Dispatch         |                                    |
| - Custom Resignation/Exit Forms    | ==================================>  | 1. Enforces Structural Checklists  |
| - Multi-Department Clearances Tab  |                                      | 2. Re-assigns Subordinate Keys     |
| - Exit Interview Input Triggers    |                                      | 3. Locks Identity Registry Rows    |
+------------------------------------+                                      +------------------------------------+
```

## Output
- **TSX Exit Journey Tracker:** Custom resignation forms, clearance checkpoints dashboard, and administrative console at `src/modules/exit-offboarding/`.
- **IPC Interface & Controller:** Rust middleware commands verifying G5/G7 gates and performing state transitions at `src-tauri/src/modules/exit_offboarding.rs`.
- **Shared Type Signatures:** Complete interface contracts for `ExitRequest`, clearances, and transitions at `src/types/exit-offboarding.ts`.
- **Encrypted Archives & Signed Certificates:** Hardened relieving certificates and experience statements generated inside the Rust core and locked in the local database.

## Backend, Frontend Sync Live Desktop, Mobile and Web
The Exit & Offboarding module employs a local-first synchronization architecture to coordinate exit lifecycles across the Tauri Desktop app, Web platform, and Mobile client through a central Sync Hub:

### 1. Offline Sync Queue (Local-First Persistence)
- **Local SQLite Outbound Queue:** On both Desktop and Mobile client devices, exit actions (e.g., clearance checklist sign-offs, manager handovers, resignation drafts) are logged locally in a `sync_queue` database table.
- **Auto-Sync Trigger:** The native runtime listens to network status changes. When connectivity is established, queued mutations are batched and posted sequentially to the Sync Hub.
- **Idempotency & Versioning:** Every offboarding mutation contains a unique identifier (UUID) and a synchronized version clock.
- **Conflict Resolution Rules:**
  - *Cumulative Clearances:* Clearance signatures submitted from different departments merge additively (using bitwise OR operations) on the server.
  - *Subordinate Handovers:* In the event of competing manager assignment updates, last-write-wins (LWW) resolution is applied using NTP-synchronized server timestamps.
  - *Final Archive Lock:* A terminal `FINAL_SETTLEMENT` action locks the record, triggers the status transition to `Terminated` in `core-hr`, initiates global bearer token revocation, and overrides any older offline updates.

### 2. Synchronization Security & Firewall Gateways (AEGIS Gates)
All sync payloads must pass through the AEGIS firewall gates on both the client side and the Sync Hub:
- **Gate G1 (Input Sanitization):** Escapes exit reasoning text and checklist comments to prevent scripting attacks.
- **Gate G2 (Rate Limiting):** Restricts requests on exit initiation endpoints to block Denial of Service attempts.
- **Gate G5 (Access Control):** Resolves client identity and matches the action payload against the user's current `ExitClearance::*` bitmask on the Sync Hub.
- **Gate G7 (Audit Ledger):** Appends cryptographically hashed log entries tracking the author, timestamp, IP, and changes of all offboarding modifications (including manager reallocation and token revocation events) to the sync database ledger.

### 3. Connection Pools & Server-Sent Events (SSE) Channels
- **Live Updates:** The Sync Hub maintains an SSE channel pool that broadcasts progress updates of active offboarding requests. 
- **Notification Routing:** HR managers and department clearance owners receive real-time UI notifications on their respective devices (desktop, web, mobile) as checklists are completed or resignations are submitted.

### 4. Real-Time Session Invalidation & Revocation Propagation
- **Instant Revocation:** Once final settlement is approved and the employee state transitions to `Terminated`, the Sync Hub invalidates all active session tokens, OAuth bearer tokens, and refresh tokens associated with that employee in the session datastore.
- **Kill-Signal Broadcast:** The Hub immediately broadcasts a session revocation event through the open SSE and WebSocket connection pools.
- **Client Action:** The Desktop, Web, and Mobile frontends intercept this event, purge all locally cached tokens, clear sensitive identity stores from memory, and lock the user interface to prevent further client-side operations.