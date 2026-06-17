
# Project Name / Overview
`employee-tracker` is a secure, local-first, zero-trust HR Operating System (HRMS) featuring a hybrid architecture of a Tauri 2 desktop/mobile client shell and a Rust Axum hub server that synchronizes data bidirectionally.

## Tech Stack
- **Language**: Rust (backend/desktop core), TypeScript (frontend)
- **Core Frameworks**: Tauri 2, React 19, Axum (sync hub)
- **Database/State**: SQLite (local client-side database with encrypted-at-rest storage), PostgreSQL (remote sync hub database)

## Architecture & Conventions
- **Pattern**: Hybrid local-first architecture. The frontend is a Single Page Application embedded in a Tauri shell that communicates with the native Rust core via IPC commands, which are subsequently synced to the Axum backend hub.
- **Styling/Formatting**: Tailwind CSS 4, Prettier, Rustfmt
- **Rule**: All native commands and API requests must go through the AEGIS Zero-Trust middleware validation gates (Identity G1, Authorization G5, and Validation G2/G3). Mutations must be written to the append-only cryptographic audit ledger.

## Verification Commands
- **Build (Web/Client)**: `pnpm build`
- **Build (Native Core)**: `cargo check --manifest-path src-tauri/Cargo.toml`
- **Build (Server Hub)**: `cargo check --manifest-path server/Cargo.toml`
- **Test**: `cargo test --manifest-path src-tauri/Cargo.toml`

---

# Bug: Real-Time Leave Syncing & Notification Bell Integration Issues

### 1. Real-Time Leave Sync (Web/Mobile Approval Dashboard Not Updating)
* **Problem**: When a user submits a leave request, the manager's dashboard ([HRLeaveApprovals.tsx](file:///c:/Projects/employee-tracker/src/modules/leave/HRLeaveApprovals.tsx)) updates and renders the request in real-time only on the Desktop client. On Web/Mobile clients, the dashboard does not update live to show the new pending request.
* **Root Cause**:
  * On Web/Mobile, [useLeaveSync.ts](file:///c:/Projects/employee-tracker/src/hooks/useLeaveSync.ts) subscribes to Server-Sent Events (SSE) from the hub and only listens to the `"leave_sync"` named event.
  * In [server/src/leave.rs](file:///c:/Projects/employee-tracker/server/src/leave.rs), the submission handler (`submit_leave_request`) broadcasts a `"leave_applied"` notification event over SSE to the manager's channel, but does *not* broadcast a `"leave_sync"` event.
  * Because `leave_applied` is not listened to by `useLeaveSync` on Web/Mobile, the manager's list fails to trigger a reload.
* **Solution**: Ensure the server broadcasts a `"leave_sync"` event when a leave request is submitted, or update the Web/Mobile clients to listen to `"leave_applied"` events in `useLeaveSync.ts` to trigger the `onLeaveSync` callback.

### 2. Desktop Notification Bell and "Read All" Syncing Issues
* **Problem**:
  1. On the Desktop client (Tauri), the notification bell badge count and list do not update in real-time when leave requests are applied, approved, or rejected.
  2. Clicking "Mark all read" inside [NotificationBell.tsx](file:///c:/Projects/employee-tracker/src/components/NotificationBell.tsx) does not synchronize read status bidirectionally across other active devices (Web, Mobile, and Desktop) in real-time.
* **Root Cause**:
  * In [useNotifications.ts](file:///c:/Projects/employee-tracker/src/lib/useNotifications.ts), the `isTauri` code path (Desktop) only listens to `"payslip-released"` and `"notifications-read-all"` Tauri events. It is completely missing listeners for the Tauri events corresponding to leave notifications: `"leave-applied"`, `"leave-approved"`, and `"leave-rejected"`.
  * The `"notifications-read-all"` sync is inconsistent due to mismatched event naming and handlers between the Axum server's SSE broadcast and the Tauri event relay.
* **Solution**:
  * Modify the `isTauri` block in `useNotifications.ts` to listen for `"leave-applied"`, `"leave-approved"`, and `"leave-rejected"` Tauri events.
  * Ensure the "Mark all read" button correctly triggers the `mark_all_notifications_read` native Tauri command (which updates the local SQLite database) and calls `POST /api/v1/notifications/read-all` on the server to broadcast the `notifications_read_all` SSE event to all other active client sessions.

---

## RESOLUTION (2026-06-14)

### §1 — Real-time leave sync on Web/Mobile (and Desktop) approval dashboard
A submission broadcasts only `leave_applied` (to approvers), never `leave_sync`, so
`useLeaveSync` (which only listened for `leave_sync`) never re-queried. Fixed by making
`leave_applied` a re-query trigger on **every** surface in
[useLeaveSync.ts](src/hooks/useLeaveSync.ts):
- **Web**: `es.addEventListener("leave_applied", …)` → `onLeaveSync({employee_id:"",status:"Applied"})`.
- **Desktop**: `listen("leave-applied", …)` → same.
`HRLeaveApprovals` ignores the payload and just reloads; `LeaveView`'s applicant guard
(`p.employee_id === session.employee_id`) safely no-ops on the empty id.
**Verified live (web, two sessions):** HR approver's dashboard went Pending **1 → 2 the
instant** a team lead submitted, with no reload and no console errors.

### §2.1 — Desktop notification bell missing leave events
Two gaps:
1. The hub per-employee relay [server/src/attendance.rs](server/src/attendance.rs)
   `attendance_stream` only forwarded `attendance_sync`/`leave_sync`/`notifications_read_all`,
   so the desktop core never received the leave bell events. Added `leave_applied`,
   `leave_approved`, `leave_rejected` to the forward filter.
2. [useNotifications.ts](src/lib/useNotifications.ts) `isTauri` path only listened for
   `payslip-released`/`notifications-read-all`. Added `leave-applied` / `leave-approved` /
   `leave-rejected` Tauri listeners → `pushNew` (the relay forwards only the event
   `payload`, so the bell title/body are reconstructed client-side).
**Verified at the relay source:** tapping `attendance_stream` showed `leave_applied` on
submit and `leave_sync` + `leave_approved` on approve — exactly what the Rust relay
re-emits as `leave-applied` / `leave-sync` / `leave-approved` Tauri events.

### §2.2 — "Mark all read" cross-device sync from Desktop
The native `mark_all_notifications_read` only updated local SQLite; it never told the hub
to broadcast `notifications_read_all`, so other devices didn't clear. Made the command
**async** and, after the local clear, it now POSTs `/v1/notifications/read-all` to the hub
via the core's `reqwest` client (CSP blocks the webview, so the core bridges it) — see
[payroll.rs](src-tauri/src/modules/payroll.rs). Best-effort: a hub failure never fails the
local read.
**Verified:** calling `/read-all` from session A delivered `notifications_read_all` to
session B's live stream.

### Build/verify
`cargo check` (hub) ✅ · `cargo check` (core) ✅ · `tsc` 0 errors ✅ · web+hub redeployed.
`cargo test --lib`: **165 passed, 2 failed** — `attendance::tests::migration_upgrades_pre_versioning_dev_db`
and `middleware::tests::g5_authz_checks`. Both are **pre-existing failures from the in-progress
bigint RBAC architecture migration** (SQLite `id` column type + G5 authz fixture), NOT regressions
from bug-2 — this change touches only the hub stream filter, two frontend hooks, and the payroll
async command, none of which are exercised by those tests.