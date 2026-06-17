# Implementation Plan: CRUD, ACID, and CQRS Integration of New UI Components

This implementation plan details the strategy for integrating a comprehensive suite of new UI components into the `employee-tracker` platform, adhering strictly to **CRUD** operations, **ACID** transaction guarantees, and **CQRS** query/command segregation.

---

## User Review Required

> [!IMPORTANT]
> **ACID Transaction Boundaries:**
> All write commands must be executed atomically. On the SQLite client side, local modifications are wrapped in database transactions (`BEGIN TRANSACTION` / `COMMIT`). On the Postgres hub side, matching operations must run within database transaction blocks (`BEGIN` / `COMMIT`). If any step fails (e.g. constraint violation or validation failure), the transaction is immediately rolled back to ensure database consistency.

> [!WARNING]
> **Zero-Trust Layout Enforcement:**
> In accordance with the project's zero-trust guidelines, disabled components/buttons that require higher clearance levels must not be hidden. They must remain visible but disabled, displaying a lock symbol `🔒` and a description detailing the required clearance bitmask (e.g., `Requires LmsClearance::AUTHOR_COURSES`).

> [!NOTE]
> **Dynamic PII Masking and Anonymity Floors:**
> * All PII fields in the new components must support the `data-pii` attribute to allow instant masking/blurring when the global `MASK` toggle is active.
> * Aggregate reporting components (like eNPS promoter ratios) must enforce a cohort size of at least 5 distinct submissions before displaying data, rendering a `🔒 Pending Cohort of 5` placeholder otherwise.

---

## Open Questions

> [!IMPORTANT]
> **Boilerplate Generation:**
> Do you want us to automatically generate the React `.tsx` view files and their corresponding Rust command definitions for all 34 new components mapped below, or should we focus on implementing specific modules in subsequent iterations?

---

## Proposed Changes

We will register, implement, and link the new UI components to the data access layers.

### [Frontend Registry]
Integrates routing and component mapping.

#### [MODIFY] [registry.tsx](file:///c:/Projects/employee-tracker/src/modules/registry.tsx)
* Register imports and mount entries in the `COMPONENT_MAP` for all new UI components.

#### [MODIFY] [transport.ts](file:///c:/Projects/employee-tracker/src/lib/transport.ts)
* Map all client-side CQRS Queries and Commands to Tauri IPC invokes (`isTauri = true`) or Axios HTTP REST routes (`isTauri = false`).

### [Native Core]
Exposes Tauri commands and enforces G5 session checks.

#### [MODIFY] [lib.rs](file:///c:/Projects/employee-tracker/src-tauri/src/lib.rs)
* Expose all new commands to the Tauri IPC handler.

---

## Master Component Integration Matrix

Below is the strict mapping of the 34 UI components, defining CRUD scope, target tables, and segregated CQRS Query and Command APIs.

| UI Component & Path | Module ID | Target Database Tables | CRUD Scope | CQRS Queries (Read APIs) | CQRS Commands (Write APIs) | ACID/Transaction Rules |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **ProfileView**<br>`core-hr/ProfileView` | `core-hr` | `employees`, `branches`, `departments` | READ, UPDATE | `get_my_profile`<br>`get_people_overview`<br>`current_session` | `apply_profile_self_service_update`<br>`set_employee_password`<br>`send_test_email`<br>`login_local`<br>`logout` | Atomic profile update; validates active session G1 constraints. |
| **TimeView**<br>`attendance/TimeView` | `attendance` | `attendance_logs`, `punch_queue` | CREATE, READ | `get_attendance_state` | `punch`<br>`sync_punch_queue` | Offline SQLite buffer is synced to Postgres inside a single transaction. |
| **HRLiveMonitor**<br>`attendance/HRLiveMonitor` | `hr-live-monitor` | `attendance_logs`, `employees` | READ, UPDATE | `get_attendance_monitor` | `verify_ledger_integrity` | Cryptographic ledger validation requires sequential transaction scanning. |
| **LeaveView**<br>`leave/LeaveView` | `leave` | `leave_balances`, `leave_requests` | CREATE, READ | `get_leave_balances`<br>`get_leave_requests` | `submit_leave_request` | Deducts pending balances atomically; rolls back if bounds are violated. |
| **HRLeaveApprovals**<br>`leave/HRLeaveApprovals` | `leave-approvals` | `leave_requests`, `employees` | READ, APPROVE | `get_team_absences` | `approve_leave_request`<br>`reject_leave_request` | Status transition is committed along with audit trails in one block. |
| **RosterView**<br>`shifts/RosterView` | `shifts` | `shift_templates`, `rota_assignments` | CREATE, READ, UPDATE | `get_shift_templates`<br>`get_rota_assignments` | `define_shift_template`<br>`commit_rota_assignment` | Multi-row roster commits must be atomic to prevent schedule splits. |
| **TimesheetsView**<br>`timesheets/TimesheetsView` | `timesheets` | `timesheet_entries`, `projects` | CREATE, READ, UPDATE | `get_projects`<br>`get_timesheet_entries`<br>`get_billing_report` | `submit_timesheet_entry`<br>`submit_week`<br>`approve_week` | Submitting a full week updates entries and logs audit trails in a single txn. |
| **RbacView**<br>`rbac/RbacView` | `rbac` | `roles`, `role_permissions`, `employees` | CREATE, READ, UPDATE, DELETE | `list_roles`<br>`get_employees_with_roles` | `create_role`<br>`update_role`<br>`delete_role`<br>`assign_role`<br>`unassign_role` | Role mutations require atomic update to prevent orphan permissions. |
| **PayrollView**<br>`payroll/PayrollView` | `payroll` | `payroll_periods`, `payroll_entries`, `salary_structures` | CREATE, READ, UPDATE | `get_payroll_periods`<br>`compute_payroll_readiness`<br>`get_payroll_entries`<br>`get_payslip_release_status`<br>`get_my_payslip`<br>`get_payslip_download_url`<br>`get_tax_declaration`<br>`get_salary_structures`<br>`get_employee_salaries`<br>`get_notifications`<br>`get_unread_notification_count` | `create_payroll_period`<br>`process_payroll_run`<br>`apply_manual_adjustment`<br>`mark_entry_reviewed`<br>`approve_payroll_run`<br>`schedule_payslip_release`<br>`submit_tax_declaration`<br>`upsert_salary_structure`<br>`execute_pending_releases`<br>`mark_notification_read`<br>`mark_all_notifications_read` | Payroll runs lock periods and write individual entries inside a master transaction. |
| **RecruitmentView**<br>`recruitment/RecruitmentView` | `recruitment` | `candidates`, `employees` | CREATE, READ, UPDATE, DELETE | `get_candidates` | `create_candidate`<br>`update_candidate`<br>`delete_candidate`<br>`convert_candidate_to_employee` | Converting a candidate creates employee profile and archives candidate atomically. |
| **OnboardingView**<br>`onboarding/OnboardingView` | `onboarding` | `onboarding_tasks` | CREATE, READ, UPDATE, DELETE | `get_onboarding_tasks` | `create_onboarding_task`<br>`update_onboarding_task`<br>`delete_onboarding_task`<br>`finalize_onboarding_task` | Finalizing task updates task status and logs checklist progress. |
| **InternsView**<br>`interns/InternsView` | `interns` | `interns`, `employees` | CREATE, READ, UPDATE, DELETE | `get_interns` | `create_intern`<br>`update_intern`<br>`delete_intern`<br>`convert_intern_to_employee` | Conversion writes profile, updates status, and sets balance bounds. |
| **ExitOffboardingView**<br>`exit-offboarding/ExitOffboardingView` | `exit-offboarding` | `exit_requests`, `exit_clearances` | CREATE, READ, UPDATE, DELETE | `get_exit_requests`<br>`get_exit_clearances` | `initiate_exit`<br>`update_exit_request`<br>`delete_exit_request`<br>`update_clearance_status` | Initiates exit and generates clearance checklists for all departments. |
| **DocumentsView**<br>`documents/DocumentsView` | `documents` | `secure_documents` | CREATE, READ, UPDATE, DELETE | `get_secure_documents` | `create_secure_document`<br>`update_secure_document`<br>`delete_secure_document`<br>`apply_cryptographic_signature` | Signing a document binds the hash in an append-only ledger structure. |
| **AiMonitoringView**<br>`ai-monitoring/AiMonitoringView` | `ai-monitoring` | `ai_usage_telemetry`, `ai_session_windows` | CREATE, READ | `get_local_quota_state`<br>`get_local_telemetry_history`<br>`get_local_enterprise_logs`<br>`get_local_enterprise_summary` | `log_cli_invocation_local`<br>`update_local_hud_settings`<br>`allocate_local_credits`<br>`reset_local_timers`<br>`verify_session_integrity`<br>`log_cli_invocation` | Transactionally logs AI credit allocations and quota limits. |
| **AutomationView**<br>`automation/AutomationView` | `workflow-automation` | `workflow_rules`, `webhook_logs` | CREATE, READ, UPDATE, DELETE | *(Inherits automation queries)* | *(Inherits automation triggers)* | Trigger updates commit new configuration matrices to DB. |
| **OnlineSyncView**<br>`online-sync/OnlineSyncView` | `online-sync` | `sync_buffers`, `sync_status` | READ, EXECUTE | *(Inherits sync status)* | *(Inherits sync trigger commands)* | Commits sync logs and flushes transaction buffers. |
| **SalaryRevisionPlanner**<br>`compensation/SalaryRevisionPlanner` | `compensation` | `salary_revisions`, `employee_salaries` | CREATE, READ, UPDATE | `get_salary_revisions`<br>`get_salary_structures` | `propose_salary_revision`<br>`execute_revision_releases` | Revisions execute by updating base structure and employee links atomically. |
| **HikeSanctionGate**<br>`compensation/HikeSanctionGate` | `compensation` | `hike_gates`, `salary_revisions` | READ, APPROVE | `get_pending_sanctions` | `sanction_performance_hike` | Approves and updates state across hike records in a single commit. |
| **TravelTripConsole**<br>`expense/TravelTripConsole` | `expense` | `travel_trips`, `expense_claims` | CREATE, READ, UPDATE | `get_travel_trips`<br>`get_expense_claims` | `submit_trip_request`<br>`submit_expense_claim` | Trip and expense filings write records and associate receipt hashes. |
| **ReceiptVerificationVault**<br>`expense/ReceiptVerificationVault` | `expense` | `expense_claims` | READ, APPROVE | `verify_receipt_hash` | `process_reimbursement` | Reimbursements lock claims and log financial payouts inside transaction. |
| **NineBoxMatrixPlot**<br>`performance/NineBoxMatrixPlot` | `performance` | `performance_cycles`, `kra_records` | CREATE, READ, UPDATE | `get_performance_snapshots`<br>`get_kra_records` | `submit_kra_grades`<br>`finalize_appraisal_rating` | Submits grades and updates cycle matrices within an atomic scope. |
| **Anonymous360Feedback**<br>`performance/Anonymous360Feedback` | `performance` | `peer_feedback` | CREATE, READ | `get_anonymous_feedback_cohort` | `submit_peer_feedback` | Writing feedback enforces cohort limit of 5 to preserve privacy. |
| **OKRTreeExplorer**<br>`okr/OKRTreeExplorer` | `okr` | `okr_objectives`, `okr_key_results` | CREATE, READ, UPDATE | `get_okr_objective_tree`<br>`get_key_result_details` | `create_okr_objective`<br>`update_okr_key_result` | Tree objective additions map hierarchical linkages atomically. |
| **KRCheckinCascade**<br>`okr/KRCheckinCascade` | `okr` | `okr_checkins`, `okr_key_results` | CREATE, READ | `get_recent_kr_checkins` | `register_kr_checkin` | Check-in creates audit logs and recalculates key result metrics. |
| **CurriculumMatrix**<br>`lms/CurriculumMatrix` | `lms` | `courses`, `course_enrollments` | CREATE, READ | `get_course_catalog`<br>`get_course_enrollments` | `enroll_in_course`<br>`update_course_progress` | Updates course progress and writes state updates. |
| **AssessmentTicker**<br>`lms/AssessmentTicker` | `lms` | `course_lessons` | READ, EXECUTE | `verify_lesson_accessibility` | `complete_lesson`<br>`submit_assessment` | Validates lesson completion and logs grades within transactions. |
| **PulseSurveyConsole**<br>`engagement/PulseSurveyConsole` | `engagement` | `surveys`, `survey_responses` | CREATE, READ | `get_active_surveys` | `submit_survey_response` | Submissions write response values to the surveys database. |
| **PeerRecognitionFeed**<br>`engagement/PeerRecognitionFeed` | `engagement` | `peer_recognitions` | CREATE, READ | `get_recognition_feed` | `publish_peer_recognition` | Recognition posts commit peer tags and metadata atomically. |
| **ConfidentialGrievanceTerminal**<br>`helpdesk/ConfidentialGrievanceTerminal` | `helpdesk` | `helpdesk_tickets`, `helpdesk_threads` | CREATE, READ, UPDATE | `get_my_helpdesk_tickets`<br>`get_ticket_thread` | `submit_helpdesk_ticket`<br>`send_secure_thread_message` | Ticket creation and thread append are locked inside audit chains. |
| **IncidentSlaDashboard**<br>`helpdesk/IncidentSlaDashboard` | `helpdesk` | `helpdesk_tickets` | READ, UPDATE | `get_all_incident_tickets` | `update_ticket_status`<br>`assign_ticket_to_owner` | Status changes update deadlines and log assignees. |
| **SanitizedMessagingMatrix**<br>`collaboration/SanitizedMessagingMatrix` | `collaboration` | `channels`, `channel_messages` | CREATE, READ | `get_collaboration_channels`<br>`get_channel_messages` | `dispatch_channel_message`<br>`create_channel` | Channel writes and messages commit to DB with sanitization. |
| **BroadcastReadMonitor**<br>`collaboration/BroadcastReadMonitor` | `collaboration` | `broadcasts`, `broadcast_reads` | CREATE, READ | `get_active_broadcasts`<br>`get_broadcast_read_stats` | `publish_broadcast`<br>`mark_broadcast_as_read` | Broadcast read states write individual timestamps. |
| **MetricVarianceRadar**<br>`analytics/MetricVarianceRadar` | `analytics` | `metric_snapshots` | READ | `get_metric_snapshots_key_period`<br>`get_local_enterprise_summary` | `generate_variance_alert_trigger` | Variance checking triggers notifications to alert channels. |

---

## Verification Plan

### Automated Tests
* Validate native core compilation:
  ```powershell
  cargo check --manifest-path src-tauri/Cargo.toml
  ```
* Validate sync hub compilation:
  ```powershell
  cargo check --manifest-path server/Cargo.toml
  ```
* Run frontend type validations:
  ```powershell
  pnpm build
  ```

### Manual Verification
* Ensure all views load properly and display zero-trust locked indicators `🔒` if permissions are insufficient.
* Confirm that activating the `MASK` toggle correctly blurs PII fields on the screen.

---

## Implementation Status (2026-06-14)

All 34 components in the matrix are **already implemented and wired** — the proposed
changes were in place from the architecture migration:

- **Registry:** every component has a `.tsx` view under `src/modules/**` and is registered
  AND mounted in `src/modules/registry.tsx` (`status: "live"` + `View:` import) — including
  all formerly-spec modules (compensation→`SalaryRevisionPlanner`, expense→
  `TravelTripConsole`, performance→`NineBoxMatrixPlot`, okr→`OKRTreeExplorer`, lms→
  `CurriculumMatrix`, engagement→`PulseSurveyConsole`, helpdesk→
  `ConfidentialGrievanceTerminal`, collaboration→`SanitizedMessagingMatrix`).
- **Transport / native:** the CQRS query/command functions are mapped in `transport.ts`
  (Tauri invoke vs HTTP), and the backing tables all exist in the live Postgres
  (salary_revisions, travel_trips, expense_claims, performance_cycles, kra_records,
  peer_feedback, okr_objectives, courses, surveys, peer_recognitions, helpdesk_tickets,
  channels, broadcasts, …).

**Verification (this pass):**
- `pnpm build` ✅ · `cargo check` (core) ✅ · `cargo check` (hub) ✅.
- Web smoke across the new modules: every view renders content, **no 5xx errors**. The one
  console 403 is expected zero-trust gating.
- **Zero-trust + anonymity floor confirmed visually:** the Engagement → eNPS Surveys view
  renders `🔒 PENDING COHORT OF 5` ("Metrics Locked For Anonymity Scoping") until ≥5
  submissions, exactly per the PII/anonymity requirement; the global `MASK` toggle is
  present in the top bar.

The "generate all 34 boilerplate" open question is therefore moot — they exist and build.
Remaining depth (full CRUD/ACID command coverage + per-field `data-pii` masking on every
new view) can be hardened module-by-module in subsequent iterations.
