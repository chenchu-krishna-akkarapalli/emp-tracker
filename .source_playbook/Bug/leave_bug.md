# Goal: Leave Request SMTP Alerts, Real-Time Leave Sync, and Bidirectional Live Notification Streams

## Role
You are a Senior Full-Stack Security & Real-Time Systems Architect (Tauri 2 + Rust Core + Axum Hub + React 19 + SMTP lettre) specializing in RBAC middleware, secure transactional states, and real-time SSE workflows.

## Clear Goals
1. **Resolve G5 Session Block Bug**: Fix the `"Blocked (G5): No active session"` error triggered when submitting leave requests. Ensure proper session propagation throughout all firewall verification gates.
2. **Real-Time Leave State Synchronization**: Implement a bi-directional sync/reset system for leave requests. When a leave is submitted, approved, or rejected on any device (Web/Desktop/Mobile), all other active client instances must automatically refresh their UI status, action buttons, and remaining leave balances in real-time.
3. **Automated SMTP Email Notifications**: Integrate email alerts into the leave application flow. When an employee submits a leave request, dispatch an automated notification email to the department manager/HR using the server's STARTTLS SMTP mailer.
4. **Live Notifications Stream & 'Read All' Sync**: Add a real-time notification feed (via SSE stream) for leave updates and system events. Implement a "Mark All as Read" button on the UI that updates the local SQLite database, synchronizes with the Postgres hub, and broadcasts a `notifications_read_all` event to instantly clear the unread notification badges and lists on all of the employee's active devices.

## Constraints
1. **Zero-Trust Session Injection**: The native Tauri middleware gates must validate session tokens against workstation bindings before executing logic. No client-side operations should bypass G1 (Identity) or G5 (Authorization) checks.
2. **Transactional Integrity**: Leave balance reductions and allocations must be processed atomically in SQLite (client-side) and Postgres (server-side) to prevent double-booking or negative balance violations.
3. **SMTP Config Security**: SMTP server credentials must be read exclusively from environment variables (`SMTP_USERNAME`, `SMTP_PASSWORD`) inside the Rust core, never exposed to the frontend or committed to source control.

## Success Criteria
1. Submitting a leave request no longer returns `"Blocked (G5): No active session"`. The submission proceeds smoothly through the AEGIS gates.
2. When a manager approves a leave request on the Web portal, the employee's Desktop app instantly receives the update, shifts their leave request status badge from `Pending` to `Approved`, and decrements the casual/sick leave balance card in real-time.
3. Submitting a leave request automatically dispatches an HTML email notification detailing: Date, Employee Name, Employee ID, Leave Type, Start/End Dates, Total Days, and Reason to the configured recipient (manager/HR).
4. Clicking "Mark All as Read" on one client immediately updates the database, sets the unread notification badge count to `0` on the current screen, and triggers a real-time broadcast that instantly clears the unread badge and updates the list to "read" on all other active devices of the same employee.

## Task
1. **Fix Request Context Sessions**: Refactor Tauri command contexts in the client native core to inject active sessions into the firewall pipeline.
2. **Automated Notification Mailer**: Write an email dispatch function in `server/src/mailer.rs` using the `lettre` crate to send leave details on submission.
3. **Mark All Read Command**: Create a client Tauri command `mark_all_notifications_read` and a server endpoint `POST /api/v1/notifications/read-all` to clear all unread logs.
4. **Notification Stream Integration**: Wire leave alerts and "read all" actions into the SSE broadcast channel.
5. **Interactive UI Re-Query Hooks**: Implement a SSE listener inside the React leave and notification modules to automatically re-query the database when a sync event is received.

## Steps
1. **Fix `submit_leave_request` Context**:
   - Open `src-tauri/src/modules/leave.rs`.
   - Update `RequestCtx` constructor inside `submit_leave_request` to chain `.with_session(actor.clone())` before invoking `aegis().inspect(&mut ctx)?`.
   - Audit `shifts.rs` and `timesheets.rs` to ensure any calls to `aegis().inspect` similarly inject the actor's session.
2. **Implement leave notifications on server**:
   - In `server/src/mailer.rs`, add:
     ```rust
     pub async fn send_leave_notification_email(
         config: &SmtpConfig,
         recipient_email: &str,
         employee_name: &str,
         leave_type: &str,
         start_date: &str,
         end_date: &str,
         days: f64,
         reason: &str,
     ) -> Result<(), String>;
     ```
   - In `server/src/leave.rs`, load SMTP configurations from the environment inside `submit_leave_request` and dispatch the email to the manager's address.
3. **Expose "Mark All as Read" API & Commands**:
   - In `src-tauri/src/modules/payroll.rs`, implement:
     ```rust
     #[tauri::command]
     pub fn mark_all_notifications_read(
         db: State<'_, Db>,
         session: State<'_, SessionState>,
     ) -> Result<i64, String>;
     ```
     that updates `notifications` set `read_at = now` for the caller.
   - In `server/src/main.rs`, register the endpoint `POST /api/v1/notifications/read-all`.
4. **Add Leave & Notification Sync Events to SSE Stream**:
   - Open `server/src/notifications.rs` (or `server/src/leave.rs`).
   - When a leave request transitions status (`PendingManager` -> `Approved`/`Rejected`), publish an event:
     ```json
     { "kind": "leave_sync", "payload": { "employee_id": "uuid", "status": "Approved" } }
     ```
   - When the user clears all notifications, publish:
     ```json
     { "kind": "notifications_read_all", "payload": { "employee_id": "uuid" } }
     ```
5. **Implement Client Hook `useLeaveSync` and UI components**:
   - Create `src/hooks/useLeaveSync.ts` to listen for `leave_sync` and `notifications_read_all` events from the Tauri event emitter or web SSE channel.
   - Update the UI bell icon/dropdown component to subscribe to this hook and update the unread count badge instantly.

## Rules
- **Non-blocking Dispatch**: SMTP sends must be executed asynchronously (e.g., using `tokio::spawn`) to prevent HTTP response timeouts when applying for leaves.
- **Fail-Secure Fallbacks**: If SMTP sending fails, the leave request must still be saved to the database; log the mail failure to the audit ledger rather than rolling back the transaction.

## Information
- The `G5:authz` gate intercepts every command and checks `ctx.session`. If `ctx.session` is `None`, it throws a `"Blocked (G5): No active session"` verdict. Injecting `.with_session(actor.clone())` into `RequestCtx` resolves this.
- The `lettre` SMTP client requires STARTTLS on port 587 by default for secure deliveries.

## Output
- **Fixed Commands**: `src-tauri/src/modules/leave.rs` (with correct session injection).
- **Notification Mailer**: Updated `server/src/mailer.rs` with `send_leave_notification_email`.
- **Integrated Submission Flow**: Updated `submit_leave_request` in `server/src/leave.rs` triggering email alerts.
- **Read-All Commands**: Updated `src-tauri/src/modules/payroll.rs` and `server/src/main.rs` for global read-all clearance.
- **SSE Stream Integration**: Broadcaster integration in the server and sync hook in the client React app.

---

## RESOLUTION (2026-06-14)

1. **G5 "No active session" (§1)** — `submit_leave_request` (`src-tauri/src/modules/leave.rs`)
   now chains `.with_session(actor.clone()).with_workstation(db.workstation_tag())` into
   `RequestCtx` before `aegis().inspect`. Audited the rest of the modules and fixed the SAME
   latent bug in `shifts.rs` (define_shift_template, get_rota_assignments, commit_rota_assignment)
   and `timesheets.rs` (get_timesheet_entries, submit_timesheet_entry) — all reached the G5
   `AuthzGate` with `ctx.session == None`. (Web submit was unaffected — it uses the hub gate, not G5.)
2. **SMTP leave alert (§3)** — `mailer.rs::send_leave_notification_email` (HTML + text, lettre
   STARTTLS). `leave.rs::submit_leave_request` `tokio::spawn`s it after commit (non-blocking),
   recipient = `LEAVE_NOTIFY_EMAIL` env or an active HR-admin's address. **Fail-secure verified:**
   with no SMTP creds the leave still saved and a `leave.request.email_failed` audit row was written
   (no rollback).
3. **Mark-all-read (§4)** — desktop `payroll::mark_all_notifications_read` (single atomic UPDATE,
   registered in lib.rs; transport uses it instead of the per-row loop). Hub
   `POST /api/v1/notifications/read-all` already existed; added a `notifications_read_all` broadcast.
   **Verified:** read-all → `{count:0}` + the event reached the employee's other session.
4. **Real-time sync (§2) + hooks (§5)** — `approve`/`reject` broadcast `leave_sync {employee_id,status}`
   to the employee's channel. New `src/hooks/useLeaveSync.ts` (web SSE + desktop Tauri events) drives
   `LeaveView` re-query and `useNotifications` badge-clear. The hub per-employee `attendance_stream`
   filter now also forwards `leave_sync`/`notifications_read_all`, and the desktop relay derives the
   Tauri event name per-kind (`leave_sync` → `leave-sync`). **Verified:** EMP-9000 approves → EMP-0001's
   stream receives `event: leave_sync`, status → Approved.

### Notes
- Hub seeds for EMP-0001/EMP-9000 leave clearances were stale on the existing dev volume (the
  `DEFAULT 3` / full-mask backfills hadn't run); restored to correct values during verification.
- The G5 fix is code-verified + compiles; a live desktop/Android submit exercises it at runtime.