[TASK OBJECTIVE]
Implement persistent leave application notifications and interactive, real-time 'Approve' and 'Reject' actions across Web, Desktop, and Android platforms.

Specifically:
1. **Notification Persistence**: Update the backend leave submission flow to write a persistent record to the database (using `push_notification`) instead of only broadcasting over transient SSE channels.
2. **Action State Database Integration**: Include an `action_state` field (defaulting to `"pending"`) in the notification's `payload_json`. When a manager approves or rejects a request, update the `action_state` of the corresponding notification to `"approved"` or `"rejected"` in both the Postgres (hub) and SQLite (desktop) databases.
3. **Interactive Frontend Actions**: Update the notification feed in the frontend to parse `payload_json`. For any pending `leave_applied` notification, render bidirectional "Approve" and "Reject" buttons that trigger approval endpoints and update the state in real-time across all connected devices.

[SCOPE BOUNDARIES / BLAST RADIUS]
Specify exactly where Claude is allowed to operate.
- Target Directory/Files: 
  - [server/src/leave.rs](file:///c:/Projects/employee-tracker/server/src/leave.rs) (Call `push_notification` on leave submission, and update database notification payloads on approval/rejection).
  - [src-tauri/src/modules/leave.rs](file:///c:/Projects/employee-tracker/src-tauri/src/modules/leave.rs) (Apply the same persistence and payload update logic to the desktop SQLite codebase).
  - [src/components/NotificationBell.tsx](file:///c:/Projects/employee-tracker/src/components/NotificationBell.tsx) (Update `NotificationRow` to render interactive "Approve" and "Reject" buttons for `leave_applied` notifications, displaying their current action state).
  - [src/lib/useNotifications.ts](file:///c:/Projects/employee-tracker/src/lib/useNotifications.ts) (Ensure real-time incoming SSE/Tauri event handlers map their data `payload` to `payload_json` so they are immediately interactive without requiring a page reload).
- Files to explicitly IGNORE: 
  - Do NOT modify unrelated modules, mailer files, or core auth logic.

[CONSTRAINTS & NON-GOALS]
What Claude must NOT do.
- Do NOT bypass RBAC clearance validation (`LeaveClearance::EXECUTE_APPROVALS` or `EssAccess::MANAGER_REVIEW`).
- Do NOT install any new third-party state synchronization or notification libraries.
- Do NOT break the existing layout and aesthetics of the `NotificationBell` dropdown. Render buttons inline with clean styling and hover micro-animations.

[VERIFICATION BAR]
Define what success looks like so Claude can self-correct.
- Run the following test commands after changes:
  - Rust Compile (Desktop): `cargo check` inside `src-tauri/`
  - Rust Compile (Server): `cargo check` inside `server/`
  - Frontend Build check: `pnpm build`
- Ensure all tests and compilations succeed with zero errors or warnings.
- The approval/rejection of a leave notification must update the button state to a static "Approved" or "Rejected" chip on all logged-in devices in real-time.

[OUTPUT EXPECTATION]
- If the task is complex, enter [PLAN MODE] first, present your approach, and wait for my approval before making edits.
- If straightforward, apply the edits and summarize exactly which files were modified.