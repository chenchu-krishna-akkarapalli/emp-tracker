# Goal: Leave Request Sync, SMTP Alert Ingestion, Role-Based Seeding, and G5 Bug Resolution

## Role
You are a Senior Full-Stack Security & Core Modules Architect (Tauri 2 + Rust Core + Axum Hub + React 19 + SMTP lettre) specializing in database migrations, RBAC permission matrices, and secure transactional state streams.

## Clear Goals
1. **Reset Database Seeds**: Delete the existing demo credentials (`EMP-9000` and `EMP-0001`) from SQLite and PostgreSQL databases. Seed the databases with three new distinct roles:
   - **HR Administrator**: Full permissions (`0b1111` / `15`) across all modules (Core HR, Attendance, Leave, Shifts, Timesheets, Payroll).
   - **Project Manager**: Manager-level permissions (e.g., clearance for leave approvals, timesheet approvals, and shift updates).
   - **Team Lead**: Intermediate permissions (e.g., clearance to submit leaves, log hours, view rosters, and execute basic reviews).
2. **Resolve G5 Session Block**: Fix the `"Blocked (G5): No active session"` bug occurring when submitting leave requests via `http://ipc.localhost/submit_leave_request`.
3. **Verify SMTP Integration**: Inspect `server/.env` to ensure `SMTP_USERNAME` and `SMTP_PASSWORD` are loaded. Use these credentials to dispatch credential emails upon creation and leave notifications upon submission.
4. **Bi-directional Live Notifications Sync**: Implement a real-time SSE notification feed and a "Mark All as Read" button on the UI that syncs unread badge counts across all active client devices instantly.
5. **Multi-Device Development Verification**: Compile, build, and run the client and server applications to verify correct execution on all target devices.

## Constraints
1. **Zero-Trust Boundaries**: The native Tauri core must validate sessions and enforce role clearances (Identity G1 and Authorization G5) before routing leave requests.
2. **SMTP Non-Blocking**: Sending emails must execute asynchronously (e.g., using `tokio::spawn`) to prevent blocking the HTTP response.
3. **Consistent Seeds**: The new employee codes, emails, and passwords for HR, Project Manager, and Team Lead must match exactly between the local SQLite seed and the remote Postgres database.

## Success Criteria
1. Logging in and calling `submit_leave_request` no longer returns the `"Blocked (G5): No active session"` error.
2. Deleting the DB file and restarting the app successfully initializes the new database containing only the new HR, Project Manager, and Team Lead credentials.
3. Submitting a leave request automatically dispatches an HTML notification email to the manager using the SMTP parameters in `server/.env`.
4. Clicking "Mark All as Read" on one device instantly clears the notification unread badge count to `0` on all other open client devices.
5. The complete stack builds successfully (`cargo check` passes, and `pnpm build` completes without compilation errors).

## Task
1. **Database Seed Refactoring**: Update database seeding scripts on both SQLite (`src-tauri/src/storage.rs`) and Postgres (`deploy/postgres/init/`) to replace old credentials with the new HR, Project Manager, and Team Lead accounts.
2. **G5 Session Injection Patch**: Chain `.with_session(actor.clone())` into the `RequestCtx` constructor inside client native commands in `src-tauri/src/modules/leave.rs`.
3. **Leave SMTP Dispatcher**: Add a mailer function `send_leave_notification_email` to `server/src/mailer.rs` and trigger it in `server/src/leave.rs`.
4. **Real-time SSE Notification Stream**: Wire a bidirectional sync handler for leave status changes and the "Read All" notification event.
5. **App Compilation & Build**: Run verification builds for the Tauri client and the Axum hub.

## Steps
1. **Update SQLite Database Seeds**:
   - Open `src-tauri/src/storage.rs`.
   - Locate the `seed_if_empty` method. Modify it to delete existing `EMP-9000` and `EMP-0001` queries and insert three new accounts:
     - **HR Administrator**: Code `EMP-1000`, `clearance_mask = 15`, all module masks = `15`.
     - **Project Manager**: Code `EMP-2000`, `clearance_mask = 15`, `leave_clearance_mask = 7` (VIEW, SUBMIT, APPROVE), `timesheet_clearance_mask = 7`.
     - **Team Lead**: Code `EMP-3000`, `clearance_mask = 7`, `leave_clearance_mask = 3` (VIEW, SUBMIT), `timesheet_clearance_mask = 1`.
2. **Update Postgres Database Seeds**:
   - Open the SQL files under `deploy/postgres/init/` (such as `11_attendance_clearance_seed.sql` or create a new seed migration) to match the new employee records, email assignments, and permission masks.
3. **Resolve G5 Session Block**:
   - In `src-tauri/src/modules/leave.rs`, modify the `submit_leave_request` command:
     ```rust
     let mut ctx = RequestCtx::new("submit_leave_request")
         .with_db(&conn)
         .with_session(actor.clone()) // Fix G5 missing session
         .field("leave_type", req.leave_type, 30, ...)
     ```
4. **Configure SMTP Mailer**:
   - Verify `server/.env` has valid `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, and `SMTP_PASSWORD` fields.
   - In `server/src/mailer.rs`, implement `send_leave_notification_email` using the lettre StartTLS builder.
   - Call this method inside `server/src/leave.rs` when a new leave is submitted.
5. **Create Notification "Read All" Sync**:
   - Implement `mark_all_notifications_read` in `src-tauri/src/modules/payroll.rs` and the matching route `POST /api/v1/notifications/read-all` in the server.
   - Add the `notifications_read_all` SSE event broadcast on the server to sync other sessions.
6. **Build & Verify**:
   - Compile the client: `cargo check --manifest-path src-tauri/Cargo.toml`
   - Compile the server: `cargo check --manifest-path server/Cargo.toml`
   - Verify web assets: `pnpm build`

## Rules
- **Non-blocking Mail Tasks**: Always wrap the lettre SMTP sending function in `tokio::spawn` to keep the database transactions fast.
- **Fail-Secure**: If SMTP dispatch fails, log the error to the audit ledger and complete the database commit; do not fail the request.

## Information
- **SQLite Database Path**: `%APPDATA%\com.nmahe.employee-tracker\hrms.db`
- **Postgres Database URL**: `postgresql://hrms:change-me-dev-only@localhost:55432/employee_tracker`
- **Tauri IPC Command**: `submit_leave_request`

---

## RESOLUTION (2026-06-14)

Goals 2–4 (G5 fix, SMTP leave alert, mark-all-read + leave_sync SSE) were already
delivered under `leave_bug.md` — see that file's RESOLUTION. New work here:

**Role-based reseed (§1) — three distinct demo accounts, password `password`:**
| Code | Role | clearance / attendance / leave / shift / timesheet / payroll |
|---|---|---|
| `EMP-1000` | HR Administrator | 15 / 15 / 15 / 15 / 15 / 15 |
| `EMP-2000` | Project Manager | 15 / 5 / 7 / 7 / 7 / 1 |
| `EMP-3000` | Team Lead | 7 / 1 / 3 / 1 / 1 / 1 |

- **SQLite** (`storage.rs::seed_if_empty`) now inserts these three (fresh DB → exactly
  these accounts); built-in HR role assigned to EMP-1000.
- **Postgres**: `deploy/postgres/init/13_role_based_seed.sql` (idempotent) seeds the
  same ids/emails/masks/password + their leave balances, and retires legacy
  EMP-0001/EMP-9000 (status='terminated' — they can't be hard-deleted: punch_events is
  append-only and FK-references them). The EMP-0001 demo INSERT was removed from
  01_init.sql. Applied live.
- **Frontend**: `App.tsx` login demo identities + placeholder updated to the new codes.

**Verified live:** all three log in with the exact masks; retired EMP-9000 is rejected;
Team Lead **submits** a leave (leave mask 3 = VIEW|SUBMIT) → Project Manager **approves**
it (leave mask 7 = VIEW|SUBMIT|APPROVE) → "Approved". SMTP fail-secure + leave_sync +
read-all all confirmed under leave_bug.

**Build (§5):** `cargo check` (core) ✅, `cargo check` (hub) ✅, `pnpm build` ✅, core
tests 144/144.

### Note
Existing dev volumes keep EMP-0001/EMP-9000 as *terminated* rows (FK + append-only ledger
prevent hard delete). A truly clean slate (success criterion #2) comes from a fresh DB:
delete the SQLite file / recreate the Postgres volume — both then seed only the three roles.