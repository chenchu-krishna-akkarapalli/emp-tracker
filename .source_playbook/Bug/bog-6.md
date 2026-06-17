
# Goal: Real-Time Leave Request & Approval Synchronization and Live Notification System

## Role
You are a Senior Full-Stack Architect & Core Modules Developer (Tauri 2 + Rust + React 19 + TypeScript + Tailwind CSS 4) specializing in zero-trust, local-first HR systems.

## Clear Goals
1. **Cross-Surface Leave Request & Approval Synchronization**: Synchronize leave application states, balances, and approval lifecycles (`Draft` $\rightarrow$ `PendingManager` $\rightarrow$ `Approved` / `Rejected` / `Cancelled`) in real-time across Web, Desktop, and Android surfaces for both employees and HR/managers.
2. **Real-Time Bidirectional Live Notification System**: Address and resolve the failing push notifications/SSE broadcasts so that when an employee submits a leave request, the HR/manager gets a live notification on their dashboard (Desktop, Web, Mobile), and when the manager approves/rejects it, the employee's active client instances instantly update the leave status and display a success toast.
3. **Multi-Device Session Propagation**: Ensure every request and response updates all active sessions for the specific employee ID and manager ID simultaneously without requiring manual page reloads or polling.
4. **Android Client Verification & Testing**: Extend the live synchronization architecture to the Android mobile target and verify real-time sync performance across all client surfaces.

## Constraints
1. **Zero-Trust Boundary**: Leave updates, approval operations, and policies (`validate_leave_policy`) must be validated in the Rust native core (Tauri/Axum Hub) using bitwise RBAC permissions (`LeaveClearance`). No frontend bypass allowed.
2. **Offline-First Resilience**: If a device loses network connectivity, leave operations (submitting requests, applying approvals) must queue locally in SQLite (on Desktop and Mobile) and reconcile securely when reconnection occurs, using the server-authoritative conflict resolution model.
3. **Data Integrity & Audit Trails**: Every state change (request submission, approval, rejection, conversion to `LossOfPay`) must write an immutable, cryptographically hash-chained entry to the G7 audit ledger.
4. **Real-Time Channel Security**: SSE endpoints (e.g., `/api/v1/leave/sync-stream`) must require valid JWT Bearer Token Authentication (G1 gate) and sanitize all content payloads (G3 gate).
5. **No Direct SQLite Access in UI**: React frontend components cannot perform direct database queries; they must use the Tauri IPC bridge (desktop) or HTTP gateway (web/mobile).

## Success Criteria
1. Submitting a leave request on one client surface (e.g., employee's Android app) instantly triggers a live desktop notification and updates the pending request list on the HR Manager's active dashboards (Desktop, Web) in real-time.
2. A manager approving or rejecting a leave request on their desktop client instantly pushes a status update and displays a toast on the employee's active web and Android clients without manual page refresh.
3. Real-time updates utilize a single, secure SSE server connection per client instance with adaptive fallback to polling when connection state degrades.
4. Integration tests run successfully, confirming that a simulated leave submission propagates from the employee's client to the HR manager's dashboard and back (approval state) within 1.5 seconds under standard network latency.

## Task
1. **Real-Time Event Dispatcher & SSE Stream**: Refactor the central sync hub and native Rust core to broadcast leave state changes and notifications via a persistent SSE stream to all subscribed user sessions.
2. **Tauri Event Bridge & Client Listeners**: Configure Tauri desktop event emitters and React hooks to listen for real-time leave events and update frontend application state.
3. **Unified Live Notification Toast & Indicator**: Implement a global real-time notification listener component in React to trigger system-level toasts and update status counts.
4. **Android Sync Hook & Platform Integration**: Integrate mobile SSE client configurations and verify real-time sync behavior on the Android build target.
5. **Local SQLite Queue Integration**: Update the local SQLite outbound queue logic to retry failed offline leave mutations on reconnection and receive real-time sync updates.

## Steps
1. **Define Sync Schema**: Expand TypeScript types and Rust structs to support `LeaveSyncEvent` (containing transaction `uuid`, `employee_id`, `manager_id`, `request_id`, `action_type` e.g., `applied`, `approved`, `rejected`, `cancelled`, and `payload` details).
2. **Axum Hub SSE Stream**: In the sync server (`server/src/routes/leave.rs`), implement/refactor the `/api/v1/leave/sync-stream` handler to fan out leave events to connected clients using a thread-safe broadcast channel.
3. **Rust Desktop Event Bridge**: In `src-tauri/src/modules/leave.rs`, capture incoming SSE notifications from the hub and forward them to the Tauri webview via native window events.
4. **React Real-Time Hook**: Create a custom hook `useLeaveNotifications.ts` that subscribes to Tauri events (on Desktop) or SSE channels (on Web/Android) and manages local state reactivity.
5. **Refactor HR Leave Dashboard**: Update the manager view (`src/modules/leave/`) to update request listings and badge counts reactively when a `LeaveSyncEvent` is received.
6. **Update Employee Leave Dashboard**: Replace static leave status displays in the employee views with the reactively updated state hook.
7. **Android Mobile Integration**: Set up mobile Gradle/Capacitor plugins and verify that SSE connections remain persistent when the app is active, updating UI state upon background wakeup.
8. **Reconciliation Smoke Test**: Write a script to simulate concurrent leave requests and manager approvals across Web, Desktop, and Android mock endpoints, checking for correct sequence ordering and conflict resolution.

## Rules
- **No Direct State Overwrites**: State updates must go through the reconciliation engine to prevent local time drift from corrupting leave ledger integrity.
- **RBAC Clearance Gates**: Gate approval requests behind the G4 gate (`LeaveClearance::EXECUTE_APPROVALS`) and check configurations via `LeaveClearance::ADMIN_OVERRIDE`.
- **Naming Conventions**: Maintain absolute consistency (snake_case for Rust and camelCase for TypeScript parameters) to ensure Tauri serialization does not fail silently.

## Information
- **Leave Clearances**:
  * `LeaveClearance::VIEW_BALANCES     = 0b00000001` (Base employee capability to read personal time-off accounts)
  * `LeaveClearance::SUBMIT_REQUEST    = 0b00000010` (Permission to draft and dispatch request metrics to routers)
  * `LeaveClearance::EXECUTE_APPROVALS = 0b00000100` (Manager authorization to approve or reject subordinate records)
  * `LeaveClearance::ADMIN_OVERRIDE     = 0b00001000` (HR privilege to manually edit balances or bypass blackout dates)
- **Reconciliation Rule**: Server-authoritative conflict resolution decides matching dates based on creation time and balance limits.

## Output
- **Real-Time SSE Router & Event Handlers**: `server/src/routes/leave.rs` & `src-tauri/src/modules/leave.rs`
- **React Notification Hook**: `src/hooks/useLeaveNotifications.ts`
- **Updated Manager & Employee Views**: `src/modules/leave/ManagerDashboard.tsx` & `src/modules/leave/EmployeeDashboard.tsx`
- **Real-Time Integration & Android Verification Tests**: `server/tests/leave_sync_tests.rs` (or equivalent test suites)

***

### Summary of Work
1. **Analyzed Workspace Metadata**: Reviewed the master index (`.source_playbook/Knowledge/MASTER_INDEX.md`) and the leave module playbook (`.source_playbook/core_modules/PLAYBOOK_LEAVE_MANAGEMENT.md`) to extract specific paths, permission bitmasks, clearances, and architectural specifications.
2. **Corrected and Structured Prompt**: Reformatted your raw prompt into the exact multi-part structure requested (Goal, Role, Clear Goals, Constraints, Success Criteria, Task, Steps, Rules, Information, Output) using context-aware and specific details of your codebase.