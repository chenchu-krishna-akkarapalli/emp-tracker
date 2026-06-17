# Claude Code Playbook: Cross-Department Onboarding Workflow Engine

> **📇 Routing Card** — standardized header per `/claude.md` §3. Read the card before the body.

| Field | Detail |
|---|---|
| **Module Name** | Onboarding Workflow Engine |
| **Module ID** | `onboarding` |
| **Purpose** | Cross-department onboarding checklists with bitwise ownership and dependency cascades. |
| **Playbook** | `.source_playbook/core_modules/PLAYBOOK_ONBOARDING_ENGINE.md` |
| **Frontend** | `src/modules/onboarding/` |
| **Native Core** | `src-tauri/src/modules/onboarding.rs` |
| **Shared Types** | `src/types/onboarding.ts` |
| **Permission Prefix** | `DepartmentOwner::*` |

**Triggers — load this module when:**
- Building day-one task chains across HR / IT / Operations / Finance.
- `recruitment` converts a candidate and the onboarding cascade must start.

**Dependencies:** `rbac` · `recruitment` (upstream) · `core-hr` · `documents` (contracts) · `lms` (mandatory training) · `workflow-automation` (cascades).

---

## Role
This playbook governs the multi-department collaboration workflow chains, checklist templates, and state changes for employee onboarding. It acts as the core specification for coordinating tasks between Human Resources, Information Technology, Operations, and Finance using bitwise verification gates and cascading dependencies. Additionally, it integrates with the **Documents** module to verify signature statuses (e.g. contract signing) and invokes a secure callback to **Core-HR** to transition employees from `PreOnboarding` to `Active` state upon successful checklist completion.

## Clear Goals
- Build and maintain a robust cross-department onboarding checklist.
- Automate downstream task upgrades (from `Blocked` to `Pending`) when upstream dependencies are satisfied.
- Enforce strict bitwise ownership to prevent unauthorized status changes by non-owners of specific tasks.
- Integrate checklist tasks with the `documents` module to verify contract signing and document verification.
- Enforce a robust callback mechanism to transition employees from `PreOnboarding` to `Active` in `core-hr` once all checklist steps are completed.
- Ensure all modifications write locally-signed audit ledger entries that synchronize cleanly across desktop, web, and mobile.

## Constraints
- **Bitwise Ownership Restriction:** A task is editable only if the caller's department mask overlaps the task's `owner_mask`.
- **Dependency Blocking:** Tasks must remain in a `Blocked` status until their prerequisite `dependency_id` tasks are marked as `Completed`.
- **Document Binding Constraint:** Any task linked to a document (e.g., `contract_signing`) cannot be marked as `Completed` unless the `documents` module verifies that the document status is `Signed` and the cryptographic signature is valid.
- **Atomic Transition Hook:** The callback transitioning employee status to `Active` must run inside a single database transaction in the native core. Any failure in updating the employee status or writing the audit log must roll back the checklist task completion state.
- **Offline Ledger Integrity:** Every completion must write an immutable, offline-safe transaction history row to a local SQLite table before sync.
- **Verification Fail-Safe:** Any UI bypass (e.g. enabling blocked buttons via developer tools or skipping document signature validation) must be caught and rejected by the native Rust backend/firewall core.

## Success Criteria
- Verify that checking task statuses correctly disables or enables inputs based on `dependency_id` completion.
- Verify that attempting to modify a task with an invalid department mask returns an immediate unauthorized error.
- Verify that a completed task triggers the cascading check that unlocks next-in-line tasks.
- Verify that document-linked tasks fail validation if the contract is unsigned in the `documents` module, and succeed only when verified.
- Verify that completing the last item in the checklist successfully executes the core-hr callback, upgrading the employee status from `PreOnboarding` to `Active` and generating the audit trail.
- Ensure that forcing a `Blocked` task to enabled in TSX view still results in native-core rejection under `finalize_onboarding_task`.
- Confirm synchronization triggers update the central hub and propagate status changes dynamically.

## Task
- Task 1: Relational Task State Matrix Schema
- Task 2: Dependency Validation Middleware
- Task 3: Transaction Logging & Cascading Updates
- Task 4: TSX Interlocking Checklist View
- Task 5: People Module Integration (Document Binding & Core-HR State Transition Callback)

## Steps
### Step 1: Relational Task State Matrix (Task 1)
- Define the `OnboardingTask` schema in Rust (`src-tauri/src/modules/onboarding.rs` / `src/types/onboarding.ts`) featuring fields for tracking dependencies (`dependency_id`) and status parameters (`Pending`, `Blocked`, `Completed`).
- Map the `owner_mask` using the `DepartmentOwner` bitwise integers.
- Add an optional `document_id` or `binding_type` parameter to the schema to link tasks to external system resources (such as contracts).

### Step 2: Dependency Validation Middleware (Task 2)
- Construct a core processing command named `finalize_onboarding_task`.
- Write a validation rule that checks if the user's department bitmask overlaps with the task's assigned `owner_mask`.
- Add a dependency filter that checks if the prerequisite `dependency_id` task is marked as `Completed` before allowing updates to the target task.

### Step 3: Transaction Logging & Cascading Updates (Task 3)
- When a task is successfully completed, look up downstream tasks in the queue and automatically upgrade their status from `Blocked` to `Pending` if their dependencies are now satisfied.
- Write transaction histories directly into a local SQLite table to support offline operations and track task completions reliably.

### Step 4: TSX Interlocking Checklist View (Task 4)
- Create a checklist interface component that reads task arrays and visually gray-out or disables tasks currently marked as `Blocked`.
- Provide immediate visual cues for task ownership, highlighting actionable items for the viewer's own department mask while rendering other departments' tasks as read-only status chips.
- Add validation testing to confirm that forcing a `Blocked` task's button to enabled state via dev tools still results in a native-core rejection, since the dependency filter re-validates inside `finalize_onboarding_task`.

### Step 5: Document Binding & Core-HR Transition Hook (Task 5)
- **Document Signature Verification Hook:**
  - Create a hook `verify_task_document_signature(employee_id, task_id)` that queries the `documents` module's SQLite table/API.
  - Verify that the target document is signed. Ensure the document payload includes a valid cryptographic signature matching the employee's public key or ID before allowing the task to transition to `Completed`.
- **Core-HR Transition Callback Hook:**
  - Create a callback hook `trigger_employee_activation(employee_id)` in the native core.
  - When the final task is completed, check if all tasks for the given employee are marked as `Completed`.
  - If yes, invoke `trigger_employee_activation(employee_id)` inside a transaction. This updates the employee's state in `core-hr` from `PreOnboarding` to `Active`, and emits a system-wide `EmployeeActivated` event.

## Rules
- **Department Boundaries:** Never allow frontend code to authorize checklist state changes. Ownership rules (`DepartmentOwner::*` mask overlap checks) must run in the native Rust core.
- **Bitwise Mask Operations:** Ensure bitwise overlap checking uses logical `AND` (`(user_mask & task_owner_mask) != 0`).
- **Cryptographic Audit Log:** Writes to the SQLite transaction log must occur immediately upon validation and before triggering cascade updates, ensuring a trace remains even if a crash occurs during cascade.
- **Dependency Flow Rules:** Task status upgrades are single-direction: `Blocked` -> `Pending` -> `Completed`. Tasks cannot go back to `Blocked` automatically once unlocked, unless specifically re-evaluated by an admin with correct bitmask clearance.
- **Document Binding Rule:** If a task is bound to a document template (e.g. `binding_type == "Document"`), the native core must query the Document Verification Engine in the `documents` module to assert signature status. Hard-bypass attempts in the client must trigger an immediate security alert.
- **State Transition Guard:** An employee cannot be transitioned to `Active` in `core-hr` unless `onboarding` checklists return a `Completed` count equal to the total mandatory templates. The transition callback must be atomic, rolling back all state changes if any single database operation in the transition fails.

## Information
### Architectural Schema & Flow
`TSX interlocking checklist` → `IPC firewall gates` → `Rust: finalize_onboarding_task (mask overlap + dependency filter) + document verification check` → `cascade updater` → `all-completed check` → `core-hr transition callback` → `encrypted SQLite transaction log`

### Workflow Validation Matrix
```
+-------------------------------------------------------------------------------+
|                             Workflow Validation Matrix                        |
|                                                                               |
|   [Task 1: Sign Contract]  =======>  [Task 2: Provision Corporate Email]       |
|    Dept: Human Resources              Dept: Information Technology            |
|    Status: Completed                  Status: Unlocked / Pending Action        |
|    (Verified via Documents            (Dependency met, awaiting IT mask)      |
|     signature hook)                                                           |
+-------------------------------------------------------------------------------+
```

### People Module Integration Flow
```mermaid
sequenceDiagram
    participant TS as TSX / Client View
    participant NC as Native Rust Core (onboarding.rs)
    participant DOC as Documents Module
    participant DB as SQLite DB
    participant CHR as Core-HR Module

    TS->>NC: finalize_onboarding_task(task_id, department_mask)
    NC->>NC: Validate owner_mask overlap & dependency_id completed
    alt Task is linked to Document (e.g. Contract)
        NC->>DOC: verify_document_signature(document_id)
        DOC-->>NC: return signature_verified (True/False)
    end
    alt Validation Succeeded
        NC->>DB: Write completed task to local DB
        NC->>NC: Trigger downstream task cascades (Blocked -> Pending)
        NC->>NC: Check if all checklist tasks completed
        alt All Tasks Completed
            NC->>CHR: trigger_employee_activation(employee_id)
            CHR->>DB: Update employee state (PreOnboarding -> Active)
            CHR-->>NC: transition_succeeded (True/False)
        end
        NC->>DB: Write cryptographic audit trail log
        NC-->>TS: Return success payload
    else Validation Failed
        NC-->>TS: Return error (Unauthorized / Pending Dependency / Unsigned Document)
    end
```

### Architectural Bitmask Definitions
- `DepartmentOwner::HUMAN_RESOURCES   = 0b00000001` (Handles document collection, contracts)
- `DepartmentOwner::INFORMATION_TECH  = 0b00000010` (Handles laptop allotment, email provisioning)
- `DepartmentOwner::OPERATIONS        = 0b00000100` (Handles workspace setup, building access)
- `DepartmentOwner::FINANCE           = 0b00001000` (Handles payroll routing setup, tax forms)

## Output
- **Tauri Command Implementation:** `src-tauri/src/modules/onboarding.rs` containing task structures, bitmasks, `finalize_onboarding_task` command, document verification hooks, core-hr callbacks, and cascade mechanics.
- **React Components:** `src/modules/onboarding/Checklist.tsx` and accompanying views displaying interactive, read-only, and blocked items.
- **TypeScript Typings:** `src/types/onboarding.ts` defining matching types for the state matrix, document bindings, and ownership flags.
- **Database Migrations:** Schema changes in the local SQLite database for onboarding checklists, document linkages, core-hr integration flags, and audit transaction logs.

## Backend, Frontend Sync Live Desktop, Mobile and Web
This section details the synchronization architecture between Tauri Desktop, Web, and Mobile environments to support offline-first operations and high-availability updates.

### 1. Offline Queueing (Rusqlite Core)
- Local mutations (e.g., finishing an onboarding step) are executed optimistically on the client device.
- The state transition is written to a local append-only table (`onboarding_sync_queue`) in `rusqlite` on Desktop and SQLite/indexedDB on Mobile/Web.
- Each queue item contains the cryptographically signed completion payload, action timestamp, and the client's current vector clock.
- When connection returns, the queue is drained sequentially (FIFO order) to prevent state fragmentation.

### 2. Synchronization Lifecycle & Bearer Token Authentication
- **Authentication:** Sync commands must carry a valid JWT Bearer Token in HTTP headers, verifying the identity and department mask of the syncer.
- **Upstream Push:** The client attempts to push mutations in the background. If the request succeeds (HTTP 200), the local sync queue entry is purged.
- **Conflict Resolution:** If the sync hub detects that a task has already been completed by another department owner or is in a newer state (based on timestamps and sequence IDs), it uses a **Last-Write-Wins (LWW)** or **Merge-State** resolution model. The client is instructed to update its local SQLite state to reflect the hub's authoritative state.

### 3. AEGIS Firewall Validation Gates (G1 - G7)
Every incoming and outgoing sync request crosses the AEGIS firewall:
- **G1 (Protocol Validation):** Ensures the schema formatting matches the onboarding types.
- **G2 (Authentication Gate):** Cryptographic verification of token signature, expiration, and issuer.
- **G3 (Decryption / PII Filter):** PII field protection (e.g. candidate details, SSNs) is enforced.
- **G4 (Rate Limiting):** Prevents spamming checkouts and status modifications.
- **G5 (Clearance & Bitmask Gate):** Validates the sender's `DepartmentOwner` bitmask matches the target task ownership (`DepartmentOwner::*`).
- **G6 (Dependency & Integration Integrity Check):** Asserts that all preceding tasks (`dependency_id`) are marked as `Completed` in the hub's state DB, and that any bound document (e.g. `contract_signing`) has verified signatures in the hub's document registry before allowing task updates.
- **G7 (Immutable Ledger & Core-HR State Sync):** Writes a permanent cryptographic audit row to the hub's master transaction database and ensures the employee's state transitions to `Active` syncs atomically upstream.

### 4. SSE Channels and Network Pools
- **Real-Time Updates:** Clients connect to Server-Sent Events (SSE) channels `/api/v1/onboarding/sync-stream` using HTTP/2 to receive push notifications of checklist state updates.
- **State Invalidation:** When any client completes an onboarding step, the hub broadcasts a thin cache-invalidation event containing the updated task ID, status, and sequence.
- **Network Pooling:** Desktop clients maintain a dedicated network pool via the Tauri HTTP plugin, while mobile/web clients use structured Keep-Alive connection managers to reduce handshaking overhead and support fast reconnects.