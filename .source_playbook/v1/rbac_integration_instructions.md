# RBAC Relational Engine, Dynamic Component Matrix & CQRS Mapping Spec

This blueprint outlines the dynamic frontend component routing assembly, server-driven navigation payload matrices, and client-server CQRS (Command Query Responsibility Segregation) mappings.

---

## 1. Dynamic Routing & Handshake Architecture

Rather than maintaining hardcoded client-side routing tables, the HRMS system utilizes a **server-driven UI routing pattern**.

### 1.1 The Session Handshake Flow
```mermaid
sequenceDiagram
    participant Client as React Client (Zustand/Tauri IPC)
    participant Core as Rust Core (AEGIS Middleware)
    participant DB as Postgres Database
    
    Client->>Core: login_local(code, password, device_details)
    Core->>DB: Query organization, branch, dept, role, & permissions matrix
    DB-->>Core: Structural identity metadata & active UI list
    Core-->>Client: Return SessionDto (Session state & navigation_tree)
    Note over Client: Global memory populated with navigation_tree & permissions
    Client->>Client: Loop navigation_tree to construct L1 Rail & L2 Sidebar
    Client->>Client: Inject dynamic routes mapped via COMPONENT_MAP
```

### 1.2 Layout Construction Rules
1. **L1 Sidebar Rail (Top-level groups):** Loop through the `navigation_tree` array inside `SessionDto`. Each entry draws a primary rail icon utilizing the `slug` and the standard icon glyph (e.g. `people` maps to `✦`, `time` to `◔`, `money` to `▣`).
2. **L2 Secondary Sidebar (Sub-modules):** Within the selected top-level group, map the nested `components` array. Render navigation buttons with labels matching `component.name` pointing to `component.frontend_url`.
3. **Lazy Route Mapping:** When a user triggers navigation to a path, the router shell matches the `component_path` against `COMPONENT_MAP` in [registry.tsx](file:///c:/Projects/employee-tracker/src/modules/registry.tsx). Any mismatch or unauthorized access drops the viewport back to a non-permissive status layout screen.

---

## 2. Dynamic Component & Route Core Payload Matrix

The master navigation tree returned by the authentication endpoint strictly enforces the following module-to-component mappings:

| UI Module (Slug) | Component Name (Slug) | Route Endpoint Pattern | Component Path in Registry |
| :--- | :--- | :--- | :--- |
| **People Hub** (`people`) | My Profile (`profile`) | `/dashboard/profile` | `core-hr/ProfileView` |
| **People Hub** (`people`) | Recruitment (`recruitment`) | `/dashboard/recruitment` | `recruitment/RecruitmentView` |
| **People Hub** (`people`) | Onboarding (`onboarding`) | `/dashboard/onboarding` | `onboarding/OnboardingView` |
| **People Hub** (`people`) | Interns (`interns`) | `/dashboard/interns` | `interns/InternsView` |
| **People Hub** (`people`) | Exits (`exits`) | `/dashboard/exits` | `exit-offboarding/ExitOffboardingView` |
| **People Hub** (`people`) | Documents (`documents`) | `/dashboard/documents` | `documents/DocumentsView` |
| **Time & Attendance** (`time`) | My Attendance (`attendance`) | `/dashboard/time/attendance` | `attendance/TimeView` |
| **Time & Attendance** (`time`) | Live Monitor (`monitor`) | `/dashboard/time/monitor` | `attendance/HRLiveMonitor` |
| **Time & Attendance** (`time`) | My Leave Requests (`leave`) | `/dashboard/time/leave` | `leave/LeaveView` |
| **Time & Attendance** (`time`) | Leave Approvals (`leave-approvals`) | `/dashboard/time/leave-approvals` | `leave/HRLeaveApprovals` |
| **Time & Attendance** (`time`) | Shift Scheduling (`shifts`) | `/dashboard/time/shifts` | `shifts/RosterView` |
| **Time & Attendance** (`time`) | Timesheets (`timesheets`) | `/dashboard/time/timesheets` | `timesheets/TimesheetsView` |
| **Payroll Hub** (`money`) | Payroll (`payroll`) | `/dashboard/payroll` | `payroll/PayrollView` |
| **Payroll Hub** (`money`) | Salary Planner (`compensation`) | `/dashboard/compensation` | `compensation/SalaryRevisionPlanner` |
| **Payroll Hub** (`money`) | Expense Claimer (`expense`) | `/dashboard/expense` | `expense/TravelTripConsole` |
| **Growth Hub** (`growth`) | Goal Appraisals (`performance`) | `/dashboard/performance` | `performance/NineBoxMatrixPlot` |
| **Growth Hub** (`growth`) | OKR Trees (`okr`) | `/dashboard/okr` | `okr/OKRTreeExplorer` |
| **Growth Hub** (`growth`) | LMS Curriculum (`learning`) | `/dashboard/learning` | `lms/CurriculumMatrix` |
| **Pulse Hub** (`pulse`) | eNPS Surveys (`engagement`) | `/dashboard/engagement` | `engagement/PulseSurveyConsole` |
| **Pulse Hub** (`pulse`) | Grievance Ticket (`helpdesk`) | `/dashboard/helpdesk` | `helpdesk/ConfidentialGrievanceTerminal` |
| **Pulse Hub** (`pulse`) | Messages Matrix (`collaboration`) | `/dashboard/collaboration` | `collaboration/SanitizedMessagingMatrix` |
| **Control Center** (`control`) | RBAC Security (`rbac`) | `/dashboard/rbac` | `rbac/RbacView` |
| **Control Center** (`control`) | Automation Rules (`automation`) | `/dashboard/automation` | `automation/AutomationView` |
| **Control Center** (`control`) | Sync Telemetry (`online-sync`) | `/dashboard/online-sync` | `online-sync/OnlineSyncView` |
| **Intelligence Hub** (`intel`) | Cost HUD (`ai-monitoring`) | `/dashboard/ai-monitoring` | `ai-monitoring/AiMonitoringView` |

---

## 3. CQRS Pattern & Frontend CRUD Mappings

The HRMS implements a strict CQRS (Command Query Responsibility Segregation) boundary:
- **Queries (Read-Only):** Load state. Authorized by standard roles, bypasses data mutation logs.
- **Commands (Write/Mutate):** Perform changes. Authorized by bitmask clearances, generates cryptographically chained logs to detect tampering.

### 3.1 Gated Action Mapping
Each frontend component contains features gated by dynamic component permissions returned in the session handshake payload.

```tsx
// Example of client-side action gating:
const hasApprove = component.actions.includes("APPROVE");
return (
  <div className="action-bar-container">
    {hasApprove && <ActionButton onClick={approveRequest}>Approve Leave</ActionButton>}
  </div>
);
```

### 3.2 Master CQRS IPC Endpoint Mapping

Below are the mapped queries, commands, and target database entities for each registry component and sub-component:

| UI Component (Path) | Module (ID) | Targeted Database Entities | CRUD Action | CQRS Queries (Read Backend APIs) | CQRS Commands (Write/Mutating Backend APIs) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **ProfileView**<br>(`core-hr/ProfileView`) | People Hub<br>(`core-hr`) | `employees`, `branches`, `departments` | READ, UPDATE | • `get_my_profile`<br>• `get_people_overview`<br>• `current_session` | • `apply_profile_self_service_update`<br>• `set_employee_password`<br>• `send_test_email`<br>• `login_local`<br>• `logout` |
| **TimeView**<br>(`attendance/TimeView`) | My Attendance<br>(`attendance`) | `attendance_logs`, `punch_queue` | CREATE, READ | • `get_attendance_state` | • `punch`<br>• `sync_punch_queue` |
| **HRLiveMonitor**<br>(`attendance/HRLiveMonitor`) | Live Monitor<br>(`hr-live-monitor`) | `attendance_logs`, `employees` | READ, UPDATE | • `get_attendance_monitor` | • `verify_ledger_integrity` |
| **LeaveView**<br>(`leave/LeaveView`) | Leave<br>(`leave`) | `leave_balances`, `leave_requests` | CREATE, READ | • `get_leave_balances`<br>• `get_leave_requests` | • `submit_leave_request` |
| **HRLeaveApprovals**<br>(`leave/HRLeaveApprovals`) | Leave Approvals<br>(`leave-approvals`) | `leave_requests`, `employees` | READ, APPROVE | • `get_team_absences` | • `approve_leave_request`<br>• `reject_leave_request` |
| **RosterView**<br>(`shifts/RosterView`) | Shifts<br>(`shifts`) | `shift_templates`, `rota_assignments` | CREATE, READ, UPDATE | • `get_shift_templates`<br>• `get_rota_assignments` | • `define_shift_template`<br>• `commit_rota_assignment` |
| **TimesheetsView**<br>(`timesheets/TimesheetsView`) | Timesheets<br>(`timesheets`) | `timesheet_entries`, `projects` | CREATE, READ, UPDATE | • `get_projects`<br>• `get_timesheet_entries`<br>• `get_billing_report` | • `submit_timesheet_entry`<br>• `submit_week`<br>• `approve_week` |
| **RbacView**<br>(`rbac/RbacView`) | RBAC Security<br>(`rbac`) | `roles`, `role_permissions`, `employees` | CREATE, READ, UPDATE, DELETE | • `list_roles`<br>• `get_employees_with_roles` | • `create_role`<br>• `update_role`<br>• `delete_role`<br>• `assign_role`<br>• `unassign_role` |
| **PayrollView**<br>(`payroll/PayrollView`) | Payroll<br>(`payroll`) | `payroll_periods`, `payroll_entries`, `salary_structures` | CREATE, READ, UPDATE | • `get_payroll_periods`<br>• `compute_payroll_readiness`<br>• `get_payroll_entries`<br>• `get_payslip_release_status`<br>• `get_my_payslip`<br>• `get_payslip_download_url`<br>• `get_tax_declaration`<br>• `get_salary_structures`<br>• `get_employee_salaries`<br>• `get_notifications`<br>• `get_unread_notification_count` | • `create_payroll_period`<br>• `process_payroll_run`<br>• `apply_manual_adjustment`<br>• `mark_entry_reviewed`<br>• `approve_payroll_run`<br>• `schedule_payslip_release`<br>• `submit_tax_declaration`<br>• `upsert_salary_structure`<br>• `execute_pending_releases`<br>• `mark_notification_read`<br>• `mark_all_notifications_read` |
| **RecruitmentView**<br>(`recruitment/RecruitmentView`) | Recruitment<br>(`recruitment`) | `candidates`, `employees` | CREATE, READ, UPDATE, DELETE | • `get_candidates` | • `create_candidate`<br>• `update_candidate`<br>• `delete_candidate`<br>• `convert_candidate_to_employee` |
| **OnboardingView**<br>(`onboarding/OnboardingView`) | Onboarding<br>(`onboarding`) | `onboarding_tasks` | CREATE, READ, UPDATE, DELETE | • `get_onboarding_tasks` | • `create_onboarding_task`<br>• `update_onboarding_task`<br>• `delete_onboarding_task`<br>• `finalize_onboarding_task` |
| **InternsView**<br>(`interns/InternsView`) | Interns<br>(`interns`) | `interns`, `employees` | CREATE, READ, UPDATE, DELETE | • `get_interns` | • `create_intern`<br>• `update_intern`<br>• `delete_intern`<br>• `convert_intern_to_employee` |
| **ExitOffboardingView**<br>(`exit-offboarding/ExitOffboardingView`) | Exits<br>(`exit-offboarding`) | `exit_requests`, `exit_clearances` | CREATE, READ, UPDATE, DELETE | • `get_exit_requests`<br>• `get_exit_clearances` | • `initiate_exit`<br>• `update_exit_request`<br>• `delete_exit_request`<br>• `update_clearance_status` |
| **DocumentsView**<br>(`documents/DocumentsView`) | Documents<br>(`documents`) | `secure_documents` | CREATE, READ, UPDATE, DELETE | • `get_secure_documents` | • `create_secure_document`<br>• `update_secure_document`<br>• `delete_secure_document`<br>• `apply_cryptographic_signature` |
| **AiMonitoringView**<br>(`ai-monitoring/AiMonitoringView`) | AI Monitoring<br>(`ai-monitoring`) | `ai_telemetry_logs`, `credits` | CREATE, READ | • `get_local_quota_state`<br>• `get_local_telemetry_history`<br>• `get_local_enterprise_logs`<br>• `get_local_enterprise_summary` | • `log_cli_invocation_local`<br>• `update_local_hud_settings`<br>• `allocate_local_credits`<br>• `reset_local_timers`<br>• `verify_session_integrity`<br>• `log_cli_invocation` |
| **AutomationView**<br>(`automation/AutomationView`) | Automation<br>(`workflow-automation`) | `workflow_rules`, `webhook_logs` | CREATE, READ, UPDATE, DELETE | *(Inherits automation queries)* | *(Inherits automation rules triggers)* |
| **OnlineSyncView**<br>(`online-sync/OnlineSyncView`) | Online Sync<br>(`online-sync`) | `sync_buffers`, `sync_status` | READ, EXECUTE | *(Inherits sync status queries)* | *(Inherits sync trigger commands)* |
| **SalaryRevisionPlanner**<br>(`compensation/SalaryRevisionPlanner`) | Compensation<br>(`compensation`) | `salary_revisions`, `employee_salaries` | CREATE, READ, UPDATE | • `get_salary_revisions`<br>• `get_salary_structures` | • `propose_salary_revision`<br>• `execute_revision_releases` |
| **HikeSanctionGate**<br>(`compensation/HikeSanctionGate`) | Compensation<br>(`compensation`) | `hike_gates`, `salary_revisions` | READ, APPROVE | • `get_pending_sanctions` | • `sanction_performance_hike` |
| **TravelTripConsole**<br>(`expense/TravelTripConsole`) | Expenses<br>(`expense`) | `travel_trips`, `expense_claims` | CREATE, READ, UPDATE | • `get_travel_trips`<br>• `get_expense_claims` | • `submit_trip_request`<br>• `submit_expense_claim` |
| **ReceiptVerificationVault**<br>(`expense/ReceiptVerificationVault`) | Expenses<br>(`expense`) | `expense_claims` | READ, APPROVE | • `verify_receipt_hash` | • `process_reimbursement` |
| **NineBoxMatrixPlot**<br>(`performance/NineBoxMatrixPlot`) | Performance<br>(`performance`) | `performance_cycles`, `kra_records` | CREATE, READ, UPDATE | • `get_performance_snapshots`<br>• `get_kra_records` | • `submit_kra_grades`<br>• `finalize_appraisal_rating` |
| **Anonymous360Feedback**<br>(`performance/Anonymous360Feedback`) | Performance<br>(`performance`) | `peer_feedback` | CREATE, READ | • `get_anonymous_feedback_cohort` | • `submit_peer_feedback` |
| **OKRTreeExplorer**<br>(`okr/OKRTreeExplorer`) | OKRs<br>(`okr`) | `okr_objectives`, `okr_key_results` | CREATE, READ, UPDATE | • `get_okr_objective_tree`<br>• `get_key_result_details` | • `create_okr_objective`<br>• `update_okr_key_result` |
| **KRCheckinCascade**<br>(`okr/KRCheckinCascade`) | OKRs<br>(`okr`) | `okr_checkins`, `okr_key_results` | CREATE, READ | • `get_recent_kr_checkins` | • `register_kr_checkin` |
| **CurriculumMatrix**<br>(`lms/CurriculumMatrix`) | Learning<br>(`lms`) | `courses`, `course_enrollments` | CREATE, READ | • `get_course_catalog`<br>• `get_course_enrollments` | • `enroll_in_course`<br>• `update_course_progress` |
| **AssessmentTicker**<br>(`lms/AssessmentTicker`) | Learning<br>(`lms`) | `course_lessons` | READ, EXECUTE | • `verify_lesson_accessibility` | • `complete_lesson`<br>• `submit_assessment` |
| **PulseSurveyConsole**<br>(`engagement/PulseSurveyConsole`) | Engagement<br>(`engagement`) | `surveys`, `survey_responses` | CREATE, READ | • `get_active_surveys` | • `submit_survey_response` |
| **PeerRecognitionFeed**<br>(`engagement/PeerRecognitionFeed`) | Engagement<br>(`engagement`) | `peer_recognitions` | CREATE, READ | • `get_recognition_feed` | • `publish_peer_recognition` |
| **ConfidentialGrievanceTerminal**<br>(`helpdesk/ConfidentialGrievanceTerminal`) | Helpdesk<br>(`helpdesk`) | `helpdesk_tickets`, `helpdesk_threads` | CREATE, READ, UPDATE | • `get_my_helpdesk_tickets`<br>• `get_ticket_thread` | • `submit_helpdesk_ticket`<br>• `send_secure_thread_message` |
| **IncidentSlaDashboard**<br>(`helpdesk/IncidentSlaDashboard`) | Helpdesk<br>(`helpdesk`) | `helpdesk_tickets` | READ, UPDATE | • `get_all_incident_tickets` | • `update_ticket_status`<br>• `assign_ticket_to_owner` |
| **SanitizedMessagingMatrix**<br>(`collaboration/SanitizedMessagingMatrix`) | Collaboration<br>(`collaboration`) | `channels`, `channel_messages` | CREATE, READ | • `get_collaboration_channels`<br>• `get_channel_messages` | • `dispatch_channel_message`<br>• `create_channel` |
| **BroadcastReadMonitor**<br>(`collaboration/BroadcastReadMonitor`) | Collaboration<br>(`collaboration`) | `broadcasts`, `broadcast_reads` | CREATE, READ | • `get_active_broadcasts`<br>• `get_broadcast_read_stats` | • `publish_broadcast`<br>• `mark_broadcast_as_read` |
| **MetricVarianceRadar**<br>(`analytics/MetricVarianceRadar`) | Analytics<br>(`analytics`) | `metric_snapshots` | READ | • `get_metric_snapshots_key_period`<br>• `get_local_enterprise_summary` | • `generate_variance_alert_trigger` |


---

## 4. Design System & Zero-Trust Layout Enforcement

All views are required to conform to the layout and behavior guidelines defined in `DESIGN_SYSTEM.md` and `UX_RESEARCH.md`:

### 4.1 Zero-Trust Lock Disclosures
In accordance with zero-trust transparency principles, any button or interactive element that the current user's role mask cannot execute must remain visible in a disabled state, featuring a lock symbol `🔒` and a description detailing the required clearance bitmask (e.g. `Requires LmsClearance::AUTHOR_COURSES`). Controls must not be dynamically hidden, allowing auditability of system features.

### 4.2 Dynamic PII Masking (`MASK` Switch)
To protect privacy in public workspace environments, all personal, financial, and feedback details must support masking:
- Wrap PII tags (CTCs, receipt hashes, feedback logs, thread messages) with the `data-pii` attribute.
- Add `pii={true}` props to shared `KpiTile` components.
- The global style rules instantly apply a `filter: blur(7px)` blur mask when the top-bar `MASK` switch appends the `.masked` class to the `body` container.

### 4.3 Cohort Anonymity Protection
In compliance with anonymity standards, summary charts (such as eNPS radial gauges) and promoter ratios must remain locked behind a conditional floor boundary:
- Display a placeholder card showing a lock `🔒` and the pending cohort size (e.g., `Pending Cohort of 5`) until at least 5 distinct employee submissions have been logged.

### 4.4 Timed Tickers (SLA & Assessment Locks)
Ensure SLA compliance and exam focus via interactive countdown modules:
- Grievance threads must calculate and render a ticking SLA resolution clock based on the database `sla_deadline` timestamp.
- Exams must run a monotonic ticker that triggers auto-submission upon expiration.
