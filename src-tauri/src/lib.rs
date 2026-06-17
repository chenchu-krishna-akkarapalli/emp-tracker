//! employee-tracker native core. Module map per /claude.md §7 "Native world":
//! auth (G5 RBAC) · firewall (gate primitives) · middleware (AEGIS gate
//! pipeline — plan.md §5) · storage (vault + G7 ledger) · modules/<id>
//! (business logic, one file per playbook module).

mod auth;
mod firewall;
mod middleware;
mod modules;
mod storage;
pub mod core;
pub mod browser;
pub mod cli;

pub mod app_identity {
    pub const PRODUCT_NAME: &str = "employee-tracker";
}

use modules::{attendance, core_hr, leave, payroll, rbac, shifts, timesheets, ai_monitoring, people_integration, speculative};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            storage::init(app)?;
            app.manage(auth::SessionState::default());
            // Monotonic tamper anchor — the wall clock is sampled exactly once
            // per launch; punches derive time from this, never from the OS clock.
            app.manage(attendance::BootClock::capture());
            // Holds the per-session hub-sync relay task (cross-surface punch sync).
            app.manage(attendance::AttendanceSyncHandle::default());
            // Authoritative 1 Hz clock tick — feeds every UI shift timer so elapsed
            // time is computed from server ticks, never the client wall clock.
            attendance::spawn_clock_tick(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            core_hr::login_local,
            core_hr::logout,
            core_hr::current_session,
            core_hr::get_my_profile,
            core_hr::get_people_overview,
            core_hr::apply_profile_self_service_update,
            core_hr::send_test_email,
            core_hr::set_employee_password,
            core_hr::get_hub_base_url,
            core_hr::get_branches,
            core_hr::get_departments,
            core_hr::create_department,
            core_hr::update_department,
            core_hr::delete_department,
            attendance::punch,
            attendance::get_attendance_state,
            attendance::sync_punch_queue,
            attendance::get_attendance_monitor,
            attendance::verify_ledger_integrity,
            leave::get_leave_balances,
            leave::submit_leave_request,
            leave::get_leave_requests,
            leave::approve_leave_request,
            leave::reject_leave_request,
            leave::get_team_absences,
            shifts::get_shift_templates,
            shifts::define_shift_template,
            shifts::get_rota_assignments,
            shifts::commit_rota_assignment,
            timesheets::get_projects,
            timesheets::get_timesheet_entries,
            timesheets::submit_timesheet_entry,
            timesheets::submit_week,
            timesheets::approve_week,
            timesheets::get_billing_report,
            timesheets::get_managed_projects,
            timesheets::create_project,
            timesheets::update_project,
            timesheets::delete_project,
            timesheets::get_project_roster,
            timesheets::set_project_allocation,
            timesheets::create_task,
            timesheets::update_task,
            timesheets::delete_task,
            timesheets::get_task_checklist,
            timesheets::add_checklist_item,
            timesheets::toggle_checklist_item,
            timesheets::delete_checklist_item,
            // RBAC
            rbac::list_roles,
            rbac::create_role,
            rbac::update_role,
            rbac::delete_role,
            rbac::assign_role,
            rbac::unassign_role,
            rbac::get_employees_with_roles,
            // Payroll
            payroll::get_payroll_periods,
            payroll::create_payroll_period,
            payroll::compute_payroll_readiness,
            payroll::process_payroll_run,
            payroll::get_payroll_entries,
            payroll::apply_manual_adjustment,
            payroll::mark_entry_reviewed,
            payroll::approve_payroll_run,
            payroll::schedule_payslip_release,
            payroll::get_payslip_release_status,
            payroll::get_my_payslip,
            payroll::get_payslip_download_url,
            payroll::get_tax_declaration,
            payroll::submit_tax_declaration,
            payroll::get_salary_structures,
            payroll::get_employee_salaries,
            payroll::upsert_salary_structure,
            payroll::execute_pending_releases,
            payroll::get_notifications,
            payroll::mark_notification_read,
            payroll::mark_all_notifications_read,
            payroll::get_unread_notification_count,

            // AI Monitoring
            ai_monitoring::log_cli_invocation_local,
            ai_monitoring::get_local_quota_state,
            ai_monitoring::update_local_hud_settings,
            ai_monitoring::allocate_local_credits,
            ai_monitoring::reset_local_timers,
            ai_monitoring::verify_session_integrity,
            ai_monitoring::log_cli_invocation,
            ai_monitoring::get_local_telemetry_history,
            ai_monitoring::get_local_enterprise_logs,
            ai_monitoring::get_local_enterprise_summary,

            // People Integration
            people_integration::get_candidates,
            people_integration::convert_candidate_to_employee,
            people_integration::get_onboarding_tasks,
            people_integration::finalize_onboarding_task,
            people_integration::get_secure_documents,
            people_integration::apply_cryptographic_signature,
            people_integration::get_exit_requests,
            people_integration::get_exit_clearances,
            people_integration::initiate_exit,
            people_integration::update_clearance_status,
            people_integration::create_candidate,
            people_integration::update_candidate,
            people_integration::delete_candidate,
            people_integration::create_onboarding_task,
            people_integration::update_onboarding_task,
            people_integration::delete_onboarding_task,
            people_integration::create_secure_document,
            people_integration::update_secure_document,
            people_integration::delete_secure_document,
            people_integration::update_exit_request,
            people_integration::delete_exit_request,
            people_integration::get_interns,
            people_integration::create_intern,
            people_integration::update_intern,
            people_integration::delete_intern,
            people_integration::convert_intern_to_employee,
            speculative::get_salary_revisions,
            speculative::propose_salary_revision,
            speculative::execute_revision_releases,
            speculative::get_pending_sanctions,
            speculative::sanction_performance_hike,
            speculative::get_travel_trips,
            speculative::get_expense_claims,
            speculative::submit_trip_request,
            speculative::submit_expense_claim,
            speculative::verify_receipt_hash,
            speculative::process_reimbursement,
            speculative::get_performance_snapshots,
            speculative::get_kra_records,
            speculative::submit_kra_grades,
            speculative::finalize_appraisal_rating,
            speculative::get_anonymous_feedback_cohort,
            speculative::submit_peer_feedback,
            speculative::get_okr_objective_tree,
            speculative::get_key_result_details,
            speculative::get_recent_kr_checkins,
            speculative::create_okr_objective,
            speculative::update_okr_key_result,
            speculative::register_kr_checkin,
            speculative::get_course_catalog,
            speculative::get_course_enrollments,
            speculative::verify_lesson_accessibility,
            speculative::enroll_in_course,
            speculative::update_course_progress,
            speculative::complete_lesson,
            speculative::submit_assessment,
            speculative::get_active_surveys,
            speculative::get_survey_responses,
            speculative::get_recognition_feed,
            speculative::submit_survey_response,
            speculative::publish_peer_recognition,
            speculative::get_my_helpdesk_tickets,
            speculative::get_ticket_thread,
            speculative::get_all_incident_tickets,
            speculative::submit_helpdesk_ticket,
            speculative::send_secure_thread_message,
            speculative::update_ticket_status,
            speculative::assign_ticket_to_owner,
            speculative::get_collaboration_channels,
            speculative::get_channel_messages,
            speculative::get_active_broadcasts,
            speculative::get_broadcast_read_stats,
            speculative::dispatch_channel_message,
            speculative::create_channel,
            speculative::publish_broadcast,
            speculative::mark_broadcast_as_read,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
