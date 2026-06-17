[TASK OBJECTIVE]
Resolve four critical bugs in the HR System and Timesheets modules:
1. **SQL Type Mismatch in Onboarding Tasks**: Fix the `sqlx` decoding error in the Postgres sync server when finalizing onboarding tasks.
2. **Missing UI Create Buttons**: Add "Create Project" and "Create Task" buttons to the Project/Task administration views and connect them to the backend CRUD handlers.
3. **JS BigInt Serialization Error**: Fix the `JSON.stringify` failure when sending payloads containing `bigint` fields (like `task_id`) from the React frontend to the transport layer.
4. **Tauri IPC Command Mismatches**: Align the frontend invoke strings with the registered Rust backend command names.

[SCOPE BOUNDARIES / BLAST RADIUS]
Specify exactly where Claude is allowed to operate.
- Target Directory/Files: 
  - [server/src/people_integration.rs](file:///c:/Projects/employee-tracker/server/src/people_integration.rs) (Fix decoding of column 4 `dependency_id` at line 305 to resolve the SQL type mismatch).
  - [src/lib/transport.ts](file:///c:/Projects/employee-tracker/src/lib/transport.ts) (Implement a custom `JSON.stringify` replacer for `bigint` serialization, and update invoke names to match registered Tauri commands).
  - [src-tauri/src/modules/timesheets.rs](file:///c:/Projects/employee-tracker/src-tauri/src/modules/timesheets.rs) & [src-tauri/src/lib.rs](file:///c:/Projects/employee-tracker/src-tauri/src/lib.rs) (Check and align Tauri registered command names).
  - [src/modules/timesheets/TimesheetsView.tsx](file:///c:/Projects/employee-tracker/src/modules/timesheets/TimesheetsView.tsx) (Implement and wire up the Project & Task creation buttons).
- Files to explicitly IGNORE: 
  - Do NOT modify unrelated configuration files or authentication guards.

[CONSTRAINTS & NON-GOALS]
What Claude must NOT do.
- Do NOT install any third-party JSON serialization packages. Address the `BigInt` serialization using a standard JS replacer function in `JSON.stringify` within `transport.ts`.
- Do NOT bypass the zero-trust AEGIS middleware or role clearance validation gates on new backend endpoints.
- Do NOT rewrite existing CSS/styles. Use the current layout classes and component libraries (e.g. `AuroraButton`, `GlassCard`).

[VERIFICATION BAR]
Define what success looks like so Claude can self-correct.
- Run the following test commands after changes:
  - Rust check (Desktop): Run `cargo check` inside `src-tauri/`
  - Rust check (Server): Run `cargo check` inside `server/`
  - Frontend check: Run `pnpm build` (compiles TS/JS files and runs full check).
- Ensure all builds pass cleanly with no TypeScript, SQL, or Rust compiler errors.

[OUTPUT EXPECTATION]
- If the task is complex, enter [PLAN MODE] first, present your approach, and wait for my approval before making edits.
- If straightforward, apply the edits and summarize exactly which files were modified.