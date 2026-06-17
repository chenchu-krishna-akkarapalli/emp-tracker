# Goal: Fix Database Schema Errors, Seed Login Delays, and Implement Leave Approval UI

## Role
You are a Senior Full-Stack Architect & Core Modules Developer (Tauri 2 + Rust Core + React 19 + PostgreSQL/SQLite) specializing in Dockerized migrations, Argon2 credential verification, and real-time state-syncing UI dashboards.

## Clear Goals
1. **Fix Web Database Relations**: Resolve the PostgreSQL relation errors (`candidates`, `onboarding_tasks`, `interns`, and `exit_requests` relations do not exist) on the Web app by ensuring all Postgres initialization scripts are fully applied.
2. **Fix Desktop/Android Login Failure**: Solve the `"Access denied: invalid credentials"` error for seeded credentials on Desktop and Android clients. Verify and synchronize the Argon2 password hashing and seeding routines.
3. **Live Leave Notifications**: Wire the live notification feed in the React UI to display real-time status alerts when leaves are applied, approved, or rejected.
4. **HR Leave Approval Dashboard**: Build the HR Approval interface displaying active leave requests. Ensure it renders "Approve" and "Reject" buttons bound to the `leave_rq_id` in real-time.
5. **Leave Ledger Switch Component**: Create a tabbed ledger dashboard in the UI to categorize leave requests into "Pending", "Approved", and "Rejected" tabs, following modern Design guidelines.

## Constraints
1. **Zero-Trust Session Guard**: The G5:authz gate must protect the approval actions; only users holding the `LeaveClearance::EXECUTE_APPROVALS` bitmask can execute approvals.
2. **No Data Loss on Reset**: Seed reset routines must be idempotent, allowing clean database rebuilds without leaving orphaned transaction logs.
3. **Compatability on Android**: React Router states and layout switch components must render correctly inside Android webviews.

## Success Criteria
1. The Web app no longer throws database relation errors when loading candidate, intern, or onboarding dashboards.
2. Logging in on Desktop and Android using the seeded accounts (HR, Project Manager, Team Lead) with the password `"password"` succeeds instantly.
3. When an employee submits a leave request, the manager's UI displays a notification and renders the request in the "Pending" tab of the Leave Ledger with active "Approve" and "Reject" buttons.
4. Clicking "Approve" immediately updates the ledger row to the "Approved" tab and updates the employee's screen in real-time.

## Task
1. **Postgres Volume Reset**: Add instructions to rebuild the Postgres Docker volume to execute the database initialization scripts (`08_people_integration.sql` and `09_interns_and_device_logging.sql`).
2. **Seeded Login Handler Verification**: Audit the SQLite database seeding logic in `src-tauri/src/storage.rs` to ensure correct Argon2 hashing of password credentials for the new seed profiles.
3. **Live Leave Notification Feed**: Update the notification bell dropdown component in React to render leave events pushed via SSE.
4. **Leave Approval Module**: Create the manager-facing approval dashboard mapping controls directly to `approveLeaveRequest` and `rejectLeaveRequest`.
5. **Leave Ledger Tab Layout**: Build the tabbed ledger UI (`LeaveLedger.tsx`) with filtered views ("Pending", "Approved", "Rejected").

## Steps
1. **Rebuild Postgres Schema**:
   - Recreate the Docker database volume to execute all init SQL files:
     ```powershell
     docker compose down -v
     docker compose up -d --build
     ```
   - Verify that all PostgreSQL relations (`candidates`, `onboarding_tasks`, `interns`, `exit_requests`) are created successfully.
2. **Verify SQLite Seeds**:
   - In `src-tauri/src/storage.rs`, ensure that the SQLite database reset deletes any existing legacy data and seeds the new HR (`EMP-1000`), Project Manager (`EMP-2000`), and Team Lead (`EMP-3000`) profiles.
   - Confirm that the `password_hash` column is populated using the Argon2 hashing utility on the string `"password"`.
3. **Implement Live Leave Notification Render**:
   - In `src/components/NotificationBell.tsx`, subscribe to the SSE stream. When a `leave_sync` event is received, append a notification alert to the list (e.g. `"CasualLeave applied by EMP-3000"`).
4. **Build HR Approval Buttons**:
   - In `src/modules/leave/HRLeaveApprovals.tsx`, map leave requests to the UI. If status is `PendingManager`, render "Approve" and "Reject" buttons.
   - Bind buttons to `transport.approveLeaveRequest(id)` and `transport.rejectLeaveRequest(id)`.
5. **Create Leave Ledger Switch Component**:
   - Build `src/modules/leave/LeaveLedger.tsx`.
   - Implement a filter/tab switch component (using CSS transitions) to toggle lists between `Pending`, `Approved`, and `Rejected` statuses.

## Rules
- **No Spoofing**: All state transitions (Pending -> Approved) must originate from a signed ledger change validated by the server.
- **Fail-Secure**: If a leave approval transaction fails on the database side, rollback the UI state change and display an error toast.

## Information
- Postgres container initializations inside `/docker-entrypoint-initdb.d/` only execute if the database volume is completely empty. Recreating the containers with `-v` cleans the volume and forces migrations to run.
- Password hashes in SQLite must match the password verify algorithm in `verify_password`.

## Output
- **Postgres Database Status**: Successful verification that all 12 schema tables are present in PostgreSQL.
- **Tauri SQLite Seeds**: Modified `src-tauri/src/storage.rs` seeding correct credentials.
- **UI Approval Dashboard**: React module `src/modules/leave/HRLeaveApprovals.tsx` with live action buttons.
- **UI Ledger Component**: React module `src/modules/leave/LeaveLedger.tsx` with status tabs.

---

## RESOLUTION (2026-06-14)

### §1 — Postgres relation errors (`candidates` / `onboarding_tasks` / `interns` / `exit_requests`)
The running volume predated init scripts `08_people_integration.sql` and
`09_interns_and_device_logging.sql`, so those relations were never created.
Applied **idempotently in-place** (no `down -v`, no data loss — every statement is
`CREATE TABLE IF NOT EXISTS`):
```
docker exec -i employee-tracker-postgres-1 psql -U hrms -d employee_tracker \
  -v ON_ERROR_STOP=1 -f - < deploy/postgres/init/08_people_integration.sql
# …and 09_interns_and_device_logging.sql, 14_notification_leave_kinds.sql
```
Verified: `candidates, exit_clearances, exit_requests, interns, onboarding_tasks,
secure_documents` all present; `GET /recruitment/candidates` → 200, `/people/interns`
→ 200 (seed rows), `/exit/requests` → 200 — no relation errors.

### §2 — Desktop/Android "invalid credentials"
Root cause: `storage.rs::seed_if_empty` only inserts the three role accounts into a
**fresh** SQLite DB. Existing desktop/Android installs (already holding legacy
EMP-0001/EMP-9000 rows) skip the seed, so EMP-1000/2000/3000 never exist → login fails.
Fix: **migration v17** in `migrate()` upserts the three role accounts (correct Argon2
`"password"` hash, masks matching the Postgres seed) into every migrated DB, seeds their
leave balances, and retires the legacy demo codes. `cargo check` (core) clean. Web hub
login for all three already worked and is re-confirmed.

### §3 — Live leave notifications (bell)
Hub now fires SSE bell alerts (transient — no `notifications` row, so no schema-write
needed on the live volume; the `kind` CHECK is still widened in `06_*`/`14_*` for fresh
deploys):
- **submit** → `leave_applied` to every approver (`LEAVE_EXECUTE_APPROVALS` **or**
  `MANAGER_REVIEW`, PII-safe — only approvers receive it).
- **approve / reject** → `leave_approved` / `leave_rejected` to the applicant (alongside
  the existing `leave_sync` re-query signal).
Client: `useNotifications` subscribes to the three named SSE events → bell lights up
instantly; `NotificationDto.kind` + `NotificationBell` icons extended.
**Verified over a live SSE tap:** HR received `leave_applied "CasualLeave applied by
Meera Team Lead (EMP-3000)"`; Team Lead received `leave_sync` + `leave_approved` on
approval.

### §4 — HR approval dashboard — `src/modules/leave/HRLeaveApprovals.tsx`
Manager console (registered as the **Leave Approvals** module, gated on
`LeaveClearance::EXECUTE_APPROVALS`; non-managers see a locked panel). KPI counts +
the `LeaveLedger`; Approve/Reject bound to `transport.approveLeaveRequest` /
`rejectLeaveRequest` (→ verified hub endpoints). Re-queries on `leave_sync` and a 20 s
poll so freshly submitted requests appear; fail-secure (error toast + re-query snaps the
UI back to authoritative server state).

### §5 — Tabbed ledger — `src/modules/leave/LeaveLedger.tsx`
Presentational Pending / Approved / Rejected tab switch (animated CSS underline + live
counts). Pending tab renders the signed Approve/Reject controls; other tabs render status
badges. State transitions only ever originate from the server (no optimistic spoofing).

### Build verification (§5 success criterion)
`cargo check` (hub) ✅ · `cargo check` (core, incl. v17 migration) ✅ · `pnpm build` ✅
(78 modules) · hub + web containers rebuilt and redeployed.

### Note
Leave bell notifications are **transient (live-only)** on the current volume — they show
the instant they fire but are not persisted across a reload, because the live
`notifications.kind` CHECK predates these kinds. A fresh `docker compose down -v` deploy
(or running `14_notification_leave_kinds.sql`, already applied here) widens the CHECK so
persistence can be re-enabled by switching the hub broadcasts back to `push_notification`.