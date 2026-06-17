# MASTER_INDEX — Module Registry

> One line per module. Status: `spec` = playbook only · `wip` = code started · `live` = implemented.
> Agent rule: resolve module IDs here first; open the playbook's Routing Card second; grep last.

| ID | Module | Playbook | Permission Prefix | Status |
|---|---|---|---|---|
| `core-hr` | Core HR & Employee Database (ESS) | `core_modules/PLAYBOOK_CORE_HR.md` | `ESSAccessControl` | **live** |
| `rbac` | Bitwise RBAC Core Security | `core_modules/PLAYBOOK_RBAC_SECURITY.md` | *(foundation)* | **live** |
| `workflow-automation` | HR Workflow Automation Engine | `core_modules/HR_Workflow_Automation_Engine.md` | `AutoClearance` | **live** |
| `compensation` | Compensation & Pay Revision | `core_modules/PLAYBOOK_COMPENSATION_MANAGEMENT.md` | `CompClearance` | spec |
| `payroll` | Core Payroll Processing | `core_modules/PLAYBOOK_PAYROLL_MANAGEMENT.md` | `PayrollClearance` | **live** |
| `attendance` | Anti-Tamper Time & Attendance | `core_modules/PLAYBOOK_TIME_ATTENDANCE.md` | `AttendanceClearance` | **live** |
| `leave` | Leave Management & Accruals | `core_modules/PLAYBOOK_LEAVE_MANAGEMENT.md` | `LeaveClearance` | **live** |
| `shifts` | Shift & Rota Scheduling | `core_modules/PLAYBOOK_SHIFT_MANAGEMENT.md` | `ShiftClearance` | **live** |
| `timesheets` | Timesheets & Billable Hours | `core_modules/PLAYBOOK_TIMESHEETS_TRACKING.md` | `TimesheetClearance` | **live** |
| `expense` | Travel & Expense Management | `core_modules/PLAYBOOK_EXPENSE_MANAGEMENT.md` | `ExpenseClearance` | spec |
| `performance` | Performance & Appraisal Engine | `core_modules/PLAYBOOK_PERFORMANCE_MANAGEMENT.md` | `PerfClearance` | spec |
| `okr` | OKR Goal Management | `core_modules/PLAYBOOK_OKR_MANAGEMENT.md` | `OkrClearance` | spec |
| `lms` | Learning Management System | `core_modules/PLAYBOOK_LEARNING_MANAGEMENT.md` | `LmsClearance` | spec |
| `engagement` | Employee Engagement & Surveys | `core_modules/PLAYBOOK_EMPLOYEE_ENGAGEMENT.md` | `EngagementClearance` | spec |
| `recruitment` | Recruitment ATS | `core_modules/PLAYBOOK_RECRUITMENT_ATS.md` | `OnboardingPermissions` | **live** |
| `onboarding` | Onboarding Workflow Engine | `core_modules/PLAYBOOK_ONBOARDING_ENGINE.md` | `DepartmentOwner` | **live** |
| `interns` | Intern Period Management & Conversion | `core_modules/PLAYBOOK_RECRUITMENT_ATS.md` | `ESSAccessControl::MANAGER_REVIEW` | **live** |
| `exit-offboarding` | Exit & Offboarding Engine | `core_modules/PLAYBOOK_EXIT_OFFBOARDING.md` | `ExitClearance` | **live** |
| `documents` | HR Document Management & E-Sign | `core_modules/PLAYBOOK_HR_DOCUMENT_MANAGEMENT.md` | `DocClearance` | **live** |
| `helpdesk` | HR Case Management & Helpdesk | `core_modules/PLAYBOOK_HR_HELPDESK.md` | `HelpdeskClearance` | spec |
| `collaboration` | Team Collaboration Hub | `core_modules/PLAYBOOK_TEAM_COLLABORATION.md` | `CollabClearance` | spec |
| `analytics` | HR Analytics & Intelligence | `core_modules/PLAYBOOK_HR_ANALYTICS.md` | `AnalyticsClearance` | spec |
| `ai-monitoring` | AI Resource Monitoring & Cost Ledger | `core_modules/PLAYBOOK_SYSTEM_MONITORING.md` | `MonitorClearance` | **live** |
| `online-sync` | Online Sync Ecosystem (Docker hub) | `core_modules/PLAYBOOK_ONLINE_SYNC_ECOSYSTEM.md` | *(inherits per-module)* | **live** |
| `helpdesk-automation` *(alias)* | — duplicate of `workflow-automation` | (deleted duplicate) | `AutoClearance` | deleted |

## Module Status Summary (as of 2026-06-12)

- **Live (implemented):** core-hr, rbac, workflow-automation, payroll, attendance, leave, shifts, timesheets, recruitment, onboarding, interns, exit-offboarding, documents, ai-monitoring, online-sync — **15 modules**
- **Spec (playbook only):** compensation, expense, performance, okr, lms, engagement, helpdesk, collaboration, analytics — **9 modules**

## Known registry issues

- None.

## Skills & Sub-Agents registry

| Type | Name | Path | Status |
|---|---|---|---|
| Agent | hub-api-engineer | `.source_playbook/Agents/hub-api-engineer.md` | active — owns `server/**`, `deploy/**` |
| Agent | native-attendance-engineer | `.source_playbook/Agents/native-attendance-engineer.md` | active — owns `src-tauri/**` |
| — | *(skills: none yet)* | `.source_playbook/Skills/` | empty |

**Ownership rule:** agents never cross scopes; the shared frontend (`src/`) belongs to the
main session. Interface contracts live in each agent file and are hand-seeded into
`src/types/` before native generation confirms them.

## Obsidian Documentation Map

| Category | File Path | Scope |
|---|---|---|
| **The Hub** | `.source_playbook/Knowledge/01_The_Hub/THE_HUB.md` | Central server, Docker services, DB seeds, routing. |
| **Middleware** | `.source_playbook/Knowledge/02_Middleware/MIDDLEWARE.md` | AEGIS Security Gates, firewall constraints. |
| **Backend Wiring** | `.source_playbook/Knowledge/03_Backend_Wiring/BACKEND_WIRING.md` | Tauri Rust core, SQLite engine, user_version migrations. |
| **Bidirectional Components** | `.source_playbook/Knowledge/04_Bidirectional_Components/BIDIRECTIONAL_COMPONENTS.md` | Offline queues, sync relays, network connectivity hooks. |
| **Live Data Transmission** | `.source_playbook/Knowledge/05_Live_Data_Transmission/LIVE_DATA_TRANSMISSION.md` | SSE streams, fanned system clocks, geofencing logs. |
| **Android Mobile** | `.source_playbook/Knowledge/06_Android/ANDROID.md` | Tauri Android compile, NDK Gradle setups, emulator build. |
| **Frontend Wiring** | `.source_playbook/Knowledge/07_Frontend_Wiring/FRONTEND_WIRING.md` | React 19 shells, registry mapping, surface transports. |
| **Components Docs** | `.source_playbook/Knowledge/08_Components/` | TSX Component visual layout & features. |
| **APIs Docs** | `.source_playbook/Knowledge/09_APIs/` | Backend REST/IPC API routes & parameter details. |
| **Database Docs** | `.source_playbook/Knowledge/10_Database/` | SQLite & Postgres database table schemas. |
