[TASK OBJECTIVE]
Implement end-to-end management interfaces and backend IPC commands for creating and managing Departments, Projects, and Tasks (including task checklists) in the employee-tracker desktop application.

Specifically:
1. **Departments**: Create CRUD IPC commands and a Management view in the Core HR module using the existing `departments` database table.
2. **Projects**: Extend the Timesheets module with admin/manager endpoints and UI controls to create projects and manage employee allocations (`project_allocations`).
3. **Tasks with Checklists**: Create a database migration for a new `task_checklist_items` table, add Rust IPC commands to modify tasks and check off items, and build an interactive checklist UI under the Timesheets/Task view.

[SCOPE BOUNDARIES / BLAST RADIUS]
Specify exactly where Claude is allowed to operate.
- Target Directory/Files: 
  - [src-tauri/src/storage.rs](file:///c:/Projects/employee-tracker/src-tauri/src/storage.rs) (For adding SQLite schema migrations, e.g., the checklist table)
  - [src-tauri/src/modules/core_hr.rs](file:///c:/Projects/employee-tracker/src-tauri/src/modules/core_hr.rs) (For Department CRUD IPC commands)
  - [src-tauri/src/modules/timesheets.rs](file:///c:/Projects/employee-tracker/src-tauri/src/modules/timesheets.rs) (For Project/Task allocations & checklist IPC commands)
  - [src-tauri/src/lib.rs](file:///c:/Projects/employee-tracker/src-tauri/src/lib.rs) (For registering new Tauri command handlers)
  - [src/lib/transport.ts](file:///c:/Projects/employee-tracker/src/lib/transport.ts) (For adding frontend invoke declarations)
  - [src/modules/registry.tsx](file:///c:/Projects/employee-tracker/src/modules/registry.tsx) (For component navigation mapping)
  - [src/modules/core-hr/](file:///c:/Projects/employee-tracker/src/modules/core-hr/) (For the Department UI Management interface)
  - [src/modules/timesheets/](file:///c:/Projects/employee-tracker/src/modules/timesheets/) (For the Project/Task checklist UI integration)
- Files to explicitly IGNORE: 
  - Do NOT modify any files inside the [server/](file:///c:/Projects/employee-tracker/server/) directory.
  - Do NOT modify any deploy files under [deploy/](file:///c:/Projects/employee-tracker/deploy/) or CI configurations.

[CONSTRAINTS & NON-GOALS]
What Claude must NOT do.
- Do NOT install any new third-party packages or dependencies.
- Do NOT modify global configuration files (e.g., package.json, Cargo.toml) unless explicitly requested.
- Maintain existing architecture patterns found in neighboring files:
  - **Zero-Trust Validation**: All Rust IPC commands must enforce security via `RequestCtx` and the `aegis().inspect` middleware gates.
  - **Clearance Guards**: Restrict admin/manager functions using bitwise clearance checks (e.g., `enforce_rbac` or `enforce_timesheets`).
  - **Append-Only Audit Ledger**: Append a record to the G7 ledger (`audit_append`) for every mutation.
  - **Type Synchronization**: Derive the `TS` macro (from `ts-rs`) on all new Rust DTO structs to auto-generate TS definitions in `src/types/`.
  - **Design Aesthetics**: Adhere strictly to the Glassmorphism styling guidelines using `GlassCard`, micro-animations, and unified HSL-tailored colors.

[VERIFICATION BAR]
Define what success looks like so Claude can self-correct.
- Run the following test commands after changes:
  - Rust Backend: Run `cargo check` inside `src-tauri/` to check for compilation errors.
  - React Frontend: Run `pnpm tsc --noEmit` to verify type safety.
- Ensure the build command passes cleanly with no warnings: Run `pnpm build`.

[OUTPUT EXPECTATION]
- If the task is complex, enter [PLAN MODE] first, present your approach, and wait for my approval before making edits.
- If straightforward, apply the edits and summarize exactly which files were modified.