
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

# Bug: Cross-Surface Leave Sync, Notifications Mismatch & Mobile Deserialization Failures

### 1. Web to Native Notification Failure (Desktop and Android HR/Manager not receiving notification)
* **Problem**: When an employee submits a leave request from the Web client, managers/HR logged into the Desktop (Tauri) and Android (Tauri Mobile) apps do not receive real-time notifications (no bell badge update, no toast, and no dropdown items).
* **Root Cause**:
  * The server broadcasts a `"leave_applied"` event to the manager's channel.
  * In the native core's SSE relay ([src-tauri/src/modules/attendance.rs](file:///c:/Projects/employee-tracker/src-tauri/src/modules/attendance.rs)), the event is received, mapped to `"leave-applied"`, and emitted to the front-end.
  * However, in [useNotifications.ts](file:///c:/Projects/employee-tracker/src/lib/useNotifications.ts), the `isTauri` code path (which runs on Desktop and Android) does **not** listen for the `"leave-applied"`, `"leave-approved"`, or `"leave-rejected"` Tauri events. It only listens for `"payslip-released"` and `"notifications-read-all"`.
* **Solution**: Add listeners in the `isTauri` branch of `useNotifications.ts` to capture the leave events (`"leave-applied"`, `"leave-approved"`, `"leave-rejected"`) and push them into the React notifications list.

### 2. Android/Desktop Approval Widget Failures (Tauri Deserialization Error)
* **Problem**: The leave approval dashboard cannot approve or reject requests from the Desktop app or the Android Mobile app.
* **Root Cause**:
  * In [src/lib/transport.ts](file:///c:/Projects/employee-tracker/src/lib/transport.ts), the Tauri invoke calls for approvals/rejections pass camelCase arguments (e.g., `{ requestId }` and `{ startDate, endDate }`).
  * In [src-tauri/src/modules/leave.rs](file:///c:/Projects/employee-tracker/src-tauri/src/modules/leave.rs), the Rust commands expect snake_case arguments (e.g., `request_id: i64`, `start_date: String`, `end_date: String`).
  * This mismatch causes Tauri to fail to deserialize command arguments on native environments (Desktop & Android), throwing errors and blocking approvals.
* **Solution**: Update `transport.ts` to pass snake_case keys for native Tauri invokes (`request_id` instead of `requestId`, and `start_date`/`end_date` instead of `startDate`/`endDate`) to match the Rust function signatures.

### 3. Native to Web Sync Failure (Approvals and Notifications not rendering on Web)
* **Problem**: When a user applies for leave from the Desktop or Android app, managers using the Web app do not see the new request render in their Approvals panel, and notifications are not displayed in real-time.
* **Root Cause**:
  * The Axum server's `submit_leave_request` endpoint ([server/src/leave.rs](file:///c:/Projects/employee-tracker/server/src/leave.rs)) only broadcasts a `"leave_applied"` notification event; it does not broadcast a `"leave_sync"` event.
  * On the Web client, the `useLeaveSync` hook ([src/hooks/useLeaveSync.ts](file:///c:/Projects/employee-tracker/src/hooks/useLeaveSync.ts)) only listens for the `"leave_sync"` event to trigger a re-query (`onLeaveSync`). It does not listen for `"leave_applied"`.
* **Solution**: Update the backend to broadcast a `"leave_sync"` event upon request submission, or update the frontend's `useLeaveSync` hook on Web to listen to `"leave_applied"` SSE events so the approvals list reloads automatically.

---

## RESOLUTION (2026-06-14)

§1 and §3 were already delivered under `bug-2.md` (see its RESOLUTION); §2 is the new
work here.

### §1 — Web→Native notification (Desktop/Android bell) — DONE under bug-2
- Hub relay `server/src/attendance.rs::attendance_stream` now forwards `leave_applied` /
  `leave_approved` / `leave_rejected` (was dropping them).
- `src/lib/useNotifications.ts` `isTauri` path now listens for the three `leave-*` Tauri
  events and pushes them into the list (title/body rebuilt from the relayed payload).
Verified at the relay source: `leave_applied` on submit, `leave_sync`+`leave_approved` on
approve flow through `attendance_stream`.

### §2 — Tauri deserialization error blocking native approve/reject — FIXED
NOTE: the spec's "send snake_case keys" advice is incorrect for Tauri v2. Tauri v2
**auto-converts** a Rust snake_case param to a camelCase invoke key (`request_id` →
`requestId`, `start_date` → `startDate`), so the invoke KEY must stay camelCase — sending
snake_case fails with `invalid args 'startDate' ... missing required key startDate`.

The actual blocker for approve/reject was the id **type**: the native commands are
`approve_leave_request(request_id: i64)` / `reject_leave_request(request_id: i64)`, and
`src/lib/transport.ts` was sending the stringified id — serde rejects a JSON string for an
`i64`. `get_team_absences(start_date: String, end_date: String)` was never actually broken
(strings deserialize fine). Correct fix — camelCase keys + `toNum()` for the i64 id
(matching the existing `{ candidateId: toNum(...) }` / `{ taskId: toNum(...) }` pattern):
- `approve_leave_request` → `{ requestId: toNum(requestId) }`
- `reject_leave_request`  → `{ requestId: toNum(requestId) }`
- `get_team_absences`     → `{ startDate, endDate }`

⚠️ The Desktop/Android Tauri app bundles its OWN frontend — picking up this transport.ts
change requires **rebuilding the Tauri app** (`pnpm tauri build` / `pnpm tauri android build`).
A web-container rebuild does not update the native app.

### §3 — Native→Web sync (Web approvals list) — DONE under bug-2
`useLeaveSync` (web SSE + desktop Tauri) now treats `leave_applied` as a re-query trigger.
**Verified live (web, two sessions):** an HR approver's dashboard went Pending **0 → 1 the
instant** a teammate submitted, with no reload and no console errors.

### Build/verify
`pnpm build`/`tsc` 0 errors ✅ · `cargo check` core ✅ · web redeployed. §2 is native-only
(Desktop/Android Tauri), which can't be driven from this environment — the fix is verified
by aligning the invoke arg names/types with the confirmed Rust command signatures and a
clean type-check; the web/hub paths are unaffected and re-verified live.