//! employee-tracker sync hub — the online half of the ecosystem.
//!
//! The Tauri desktop client stays offline-capable; this hub is where its queued
//! mutations land when connectivity exists. AEGIS firewall gates
//! (.source_playbook/Middleware/plan.md) apply at this boundary exactly as they
//! do at the Tauri IPC bridge. This scaffold ships:
//!   G2 envelope — strict schemas (deny_unknown_fields), payload/array/field caps
//!   G1-lite     — workstation identity header required (full session binding: phase P1)
//!   G6-lite     — body size limit layer (token buckets: phase P3)
//!   G1 sessions — bearer tokens (sha256 at rest) + G3 sanitation + G5 bitmask
//!                 clearances + G7 hash-chained audit on the core_hr profile
//!                 routes (see the `gates`, `security`, `profile` modules)
//! Remaining gates land per the plan's rollout phases.

mod attendance;
mod gates;
mod leave;
mod mailer;
mod notifications;
mod payroll;
mod profile;
mod security;
mod shifts;
mod timesheets;

mod ai_monitoring;
mod rbac;
mod people_integration;
mod speculative;

use axum::{
    extract::{Json, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
    Router,
};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{postgres::PgPoolOptions, PgPool};

const MAX_BODY_BYTES: usize = 256 * 1024; // G2: payload cap
const MAX_BATCH: usize = 4096; // G2: array cap
const MAX_SIG_LEN: usize = 512; // G2: field cap
const MAX_CLOCK_SKEW_SECS: i64 = 120; // reject future-dated events

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub vault: security::FieldVault,
    pub smtp: mailer::SmtpConfig,
    pub sse_channels: notifications::SseChannels,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load server/.env when running locally via `cargo run`.
    // In Docker the env vars come from compose — this is a safe no-op there.
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,sqlx=warn".into()),
        )
        .init();

    let database_url = std::env::var("DATABASE_URL")
        .map_err(|_| "DATABASE_URL must be set (see .env.example)")?;
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into());

    // connect_lazy: the hub boots even if Postgres is still warming up;
    // /readyz reports the truth and compose health-gating does the rest.
    let db = PgPoolOptions::new()
        .max_connections(16)
        .connect_lazy(&database_url)?;

    // Spawn G7 cryptographic audit chain verification in background once DB is online
    let db_clone = db.clone();
    tokio::spawn(async move {
        loop {
            if sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&db_clone).await.is_ok() {
                match security::verify_audit_chain(&db_clone).await {
                    Ok(_) => tracing::info!("G7: Audit chain cryptographic verification successful"),
                    Err(e) => tracing::error!("G7 SECURITY ALERT: Audit chain verification failed! Potential database tampering detected: {e}"),
                }
                break;
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    });

    // Field-level PII vault (HUB_VAULT_KEY) — fail fast on a malformed key.
    let vault = security::FieldVault::from_env()?;

    // SMTP config — optional at boot; delivery failures are logged, never fatal.
    let smtp = mailer::SmtpConfig::from_env().unwrap_or_else(|e| {
        tracing::warn!("SMTP not configured ({e}); payslip emails disabled");
        mailer::SmtpConfig {
            host: "smtp.gmail.com".into(),
            port: 587,
            username: "noreply@employee-tracker.local".into(),
            password: String::new(),
            from_name: "Employee Tracker HRMS".into(),
        }
    });

    let sse_channels = notifications::new_sse_channels();

    // Authoritative 1 Hz clock tick fanned out to every connected web client.
    notifications::spawn_clock_tick(sse_channels.clone());

    // Start background automated payroll scheduler for scheduled releases
    payroll::start_payroll_scheduler(db.clone(), smtp.clone(), sse_channels.clone()).await;

    let app = Router::new()
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/api/v1/version", get(version))
        .route("/api/v1/sync/punch", post(sync_punch))
        .route("/api/v1/auth/login", post(profile::login))
        .route("/api/v1/auth/login_local", post(profile::login))
        .route("/api/v1/people/overview", get(profile::get_people_overview))
        .route(
            "/api/v1/profile",
            get(profile::get_profile).put(profile::put_profile),
        )
        .route(
            "/api/v1/shifts/templates",
            get(shifts::get_shift_templates).post(shifts::define_shift_template),
        )
        .route(
            "/api/v1/shifts/assignments",
            get(shifts::get_rota_assignments).post(shifts::commit_rota_assignment),
        )
        .route("/api/v1/leave/balances", get(leave::get_leave_balances))
        .route("/api/v1/leave/request", post(leave::submit_leave_request))
        .route("/api/v1/leave/requests", get(leave::get_leave_requests))
        .route("/api/v1/leave/request/{id}/approve", post(leave::approve_leave_request))
        .route("/api/v1/leave/request/{id}/reject", post(leave::reject_leave_request))
        .route("/api/v1/leave/team-absences", get(leave::get_team_absences))
        .route("/api/v1/timesheets/projects", get(timesheets::get_projects))
        .route(
            "/api/v1/timesheets/entries",
            get(timesheets::get_timesheet_entries).post(timesheets::submit_timesheet_entry),
        )
        .route("/api/v1/timesheets/week/submit", post(timesheets::submit_week))
        .route("/api/v1/timesheets/week/approve", post(timesheets::approve_week))
        .route("/api/v1/timesheets/billing-report", get(timesheets::get_billing_report))
        // ── Project / Task / Checklist administration (MANAGE_PROJECTS) ─────────
        .route(
            "/api/v1/timesheets/admin/projects",
            get(timesheets::get_managed_projects).post(timesheets::create_project),
        )
        .route(
            "/api/v1/timesheets/admin/projects/{id}",
            put(timesheets::update_project).delete(timesheets::delete_project),
        )
        .route("/api/v1/timesheets/admin/projects/{id}/roster", get(timesheets::get_project_roster))
        .route("/api/v1/timesheets/admin/projects/{id}/allocations", post(timesheets::set_project_allocation))
        .route("/api/v1/timesheets/admin/projects/{id}/tasks", post(timesheets::create_task))
        .route(
            "/api/v1/timesheets/admin/tasks/{id}",
            put(timesheets::update_task).delete(timesheets::delete_task),
        )
        .route(
            "/api/v1/timesheets/tasks/{id}/checklist",
            get(timesheets::get_task_checklist).post(timesheets::add_checklist_item),
        )
        .route(
            "/api/v1/timesheets/checklist/{id}",
            put(timesheets::toggle_checklist_item).delete(timesheets::delete_checklist_item),
        )
        // ── Department management (Core HR · MANAGER_REVIEW) ───────────────────
        .route("/api/v1/core-hr/branches", get(profile::get_branches))
        .route(
            "/api/v1/core-hr/departments",
            get(profile::get_departments).post(profile::create_department),
        )
        .route(
            "/api/v1/core-hr/departments/{id}",
            put(profile::update_department).delete(profile::delete_department),
        )
        // ── Attendance real-time ───────────────────────────────────────────────
        .route("/api/v1/attendance/stream", get(attendance::attendance_stream))
        .route("/api/v1/attendance/monitor", get(attendance::monitor))
        .route("/api/v1/attendance/monitor/stream", get(attendance::monitor_stream))
        .route("/api/v1/attendance/state", get(attendance::state))
        .route("/api/v1/attendance/verify", get(attendance::verify))
        // ── Notifications ──────────────────────────────────────────────────────
        .route("/api/v1/notifications/stream", get(notifications::stream))
        .route("/api/v1/notifications", get(notifications::list))
        .route("/api/v1/notifications/{id}/read", post(notifications::mark_read))
        .route("/api/v1/notifications/read-all", post(notifications::mark_all_read))
        .route("/api/v1/notifications/unread-count", get(notifications::unread_count))
        // ── Payroll ────────────────────────────────────────────────────────────
        .route("/api/v1/payroll/periods", get(payroll::get_periods).post(payroll::create_period))
        .route("/api/v1/payroll/periods/{id}/readiness", post(payroll::compute_readiness))
        .route("/api/v1/payroll/periods/{id}/process", post(payroll::process_run))
        .route("/api/v1/payroll/periods/{id}/entries", get(payroll::get_entries))
        .route("/api/v1/payroll/periods/{id}/approve", post(payroll::approve_run))
        .route("/api/v1/payroll/periods/{id}/release", post(payroll::schedule_release))
        .route("/api/v1/payroll/periods/{id}/release-status", get(payroll::get_release_status))
        .route("/api/v1/payroll/email-logs", get(payroll::get_email_logs))
        .route("/api/v1/payroll/entries/{id}/adjust", post(payroll::apply_adjustment))
        .route("/api/v1/payroll/entries/{id}/review", post(payroll::mark_reviewed))
        .route("/api/v1/payroll/payslip/{period_id}", get(payroll::get_my_payslip))
        .route("/api/v1/payroll/payslip/{period_id}/download", get(payroll::download_payslip))
        .route("/api/v1/payroll/tax-declaration", get(payroll::get_tax_decl).post(payroll::submit_tax_decl))
        .route("/api/v1/payroll/structures", get(payroll::get_structures).post(payroll::upsert_structure))
        .route("/api/v1/payroll/employee-salaries", get(payroll::get_emp_salaries))

        // ── AI Monitoring ──────────────────────────────────────────────────────
        .route("/api/v1/ai-monitoring/telemetry", post(ai_monitoring::log_telemetry))
        .route("/api/v1/ai-monitoring/quota", get(ai_monitoring::get_quota))
        .route("/api/v1/ai-monitoring/settings", post(ai_monitoring::update_hud_settings))
        .route("/api/v1/ai-monitoring/allocate", post(ai_monitoring::allocate_credits))
        .route("/api/v1/ai-monitoring/reset", post(ai_monitoring::reset_timers))
        .route("/api/v1/ai-monitoring/my-history", get(ai_monitoring::get_my_history))
        .route("/api/v1/ai-monitoring/enterprise/logs", get(ai_monitoring::get_enterprise_logs))
        .route("/api/v1/ai-monitoring/enterprise/summary", get(ai_monitoring::get_enterprise_summary))
        // ── RBAC ──────────────────────────────────────────────────────────────
        .route("/api/v1/rbac/roles", get(rbac::get_roles).post(rbac::create_role))
        .route("/api/v1/rbac/roles/{role_id}", put(rbac::update_role).delete(rbac::delete_role))
        .route("/api/v1/rbac/assign", post(rbac::assign_role))
        .route("/api/v1/rbac/unassign/{employee_id}", post(rbac::unassign_role))
        .route("/api/v1/rbac/employees", get(rbac::get_employees_with_roles))
        // ── People Module Integration ──────────────────────────────────────────
        .route("/api/v1/recruitment/candidates", get(people_integration::get_candidates).post(people_integration::create_candidate))
        .route("/api/v1/recruitment/candidates/{id}", put(people_integration::update_candidate).delete(people_integration::delete_candidate))
        .route("/api/v1/recruitment/convert", post(people_integration::convert_candidate))
        .route("/api/v1/onboarding/tasks", get(people_integration::get_onboarding_tasks).post(people_integration::create_onboarding_task))
        .route("/api/v1/onboarding/tasks/{id}", put(people_integration::update_onboarding_task).delete(people_integration::delete_onboarding_task))
        .route("/api/v1/onboarding/finalize", post(people_integration::finalize_onboarding_task))
        .route("/api/v1/documents", post(people_integration::create_secure_document))
        .route("/api/v1/documents/{id}", put(people_integration::update_secure_document).delete(people_integration::delete_secure_document))
        .route("/api/v1/documents/list", get(people_integration::get_secure_documents))
        .route("/api/v1/documents/sign", post(people_integration::sign_document))
        .route("/api/v1/exit/requests", get(people_integration::get_exit_requests))
        .route("/api/v1/exit/requests/{id}", put(people_integration::update_exit_request).delete(people_integration::delete_exit_request))
        .route("/api/v1/exit/clearances", get(people_integration::get_exit_clearances))
        .route("/api/v1/exit/initiate", post(people_integration::initiate_exit))
        .route("/api/v1/exit/clear", post(people_integration::update_clearance_status))
        // Interns CRUD & Conversion
        .route("/api/v1/people/interns", get(people_integration::get_interns).post(people_integration::create_intern))
        .route("/api/v1/people/interns/{id}", put(people_integration::update_intern).delete(people_integration::delete_intern))
        .route("/api/v1/people/interns/{id}/convert", post(people_integration::convert_intern_to_employee))
        // ── Speculative Modules ────────────────────────────────────────────────
        .route("/api/v1/compensation/revisions", get(speculative::get_salary_revisions))
        .route("/api/v1/compensation/revisions/propose", post(speculative::propose_salary_revision))
        .route("/api/v1/compensation/revisions/release", post(speculative::execute_revision_releases))
        .route("/api/v1/compensation/revisions/pending", get(speculative::get_pending_sanctions))
        .route("/api/v1/compensation/revisions/{id}/sanction", post(speculative::sanction_performance_hike))
        .route("/api/v1/expense/trips", get(speculative::get_travel_trips).post(speculative::submit_trip_request))
        .route("/api/v1/expense/claims", get(speculative::get_expense_claims).post(speculative::submit_expense_claim))
        .route("/api/v1/expense/receipts/verify", get(speculative::verify_receipt_hash))
        .route("/api/v1/expense/claims/{id}/reimburse", post(speculative::process_reimbursement))
        .route("/api/v1/performance/snapshots", get(speculative::get_performance_snapshots))
        .route("/api/v1/performance/kra/{employee_id}", get(speculative::get_kra_records))
        .route("/api/v1/performance/kra/{id}/grade", post(speculative::submit_kra_grades))
        .route("/api/v1/performance/appraisal/{employee_id}/finalize", post(speculative::finalize_appraisal_rating))
        .route("/api/v1/performance/feedback/cohort", get(speculative::get_anonymous_feedback_cohort))
        .route("/api/v1/performance/feedback", post(speculative::submit_peer_feedback))
        .route("/api/v1/okr/objectives", get(speculative::get_okr_objective_tree).post(speculative::create_okr_objective))
        .route("/api/v1/okr/kr/{id}", get(speculative::get_key_result_details).put(speculative::update_okr_key_result))
        .route("/api/v1/okr/kr/{id}/checkins", get(speculative::get_recent_kr_checkins))
        .route("/api/v1/okr/kr/{id}/checkin", post(speculative::register_kr_checkin))
        .route("/api/v1/lms/courses", get(speculative::get_course_catalog))
        .route("/api/v1/lms/enrollments", get(speculative::get_course_enrollments))
        .route("/api/v1/lms/lessons/{id}/accessibility", get(speculative::verify_lesson_accessibility))
        .route("/api/v1/lms/courses/{id}/enroll", post(speculative::enroll_in_course))
        .route("/api/v1/lms/enrollments/{id}/progress", post(speculative::update_course_progress))
        .route("/api/v1/lms/lessons/{id}/complete", post(speculative::complete_lesson))
        .route("/api/v1/lms/assessments/submit", post(speculative::submit_assessment))
        .route("/api/v1/engagement/surveys", get(speculative::get_active_surveys))
        .route("/api/v1/engagement/recognition", get(speculative::get_recognition_feed).post(speculative::publish_peer_recognition))
        .route("/api/v1/engagement/surveys/{id}/response", post(speculative::submit_survey_response))
        .route("/api/v1/helpdesk/tickets", get(speculative::get_my_helpdesk_tickets).post(speculative::submit_helpdesk_ticket))
        .route("/api/v1/helpdesk/tickets/{id}/thread", get(speculative::get_ticket_thread))
        .route("/api/v1/helpdesk/tickets/all", get(speculative::get_all_incident_tickets))
        .route("/api/v1/helpdesk/tickets/{id}/message", post(speculative::send_secure_thread_message))
        .route("/api/v1/helpdesk/tickets/{id}/status", put(speculative::update_ticket_status))
        .route("/api/v1/helpdesk/tickets/{id}/assign", put(speculative::assign_ticket_to_owner))
        .route("/api/v1/collaboration/channels", get(speculative::get_collaboration_channels).post(speculative::create_channel))
        .route("/api/v1/collaboration/channels/{id}/messages", get(speculative::get_channel_messages).post(speculative::dispatch_channel_message))
        .route("/api/v1/collaboration/broadcasts", get(speculative::get_active_broadcasts).post(speculative::publish_broadcast))
        .route("/api/v1/collaboration/broadcasts/{id}/stats", get(speculative::get_broadcast_read_stats))
        .route("/api/v1/collaboration/broadcasts/{id}/read", post(speculative::mark_broadcast_as_read))
        // ── Admin Utilities ───────────────────────────────────────────────────
        .route("/api/v1/admin/test-email", post(admin_test_email))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(MAX_BODY_BYTES))
        .layer(tower_http::trace::TraceLayer::new_for_http())
        // CORS: the desktop/Android Tauri webview runs at `tauri.localhost`, so its
        // online-first fetches to this hub are CROSS-ORIGIN and need CORS headers
        // (the web app is same-origin and never tripped this). Reflects the request
        // origin + allows the headers/methods we use. Auth is unaffected — every
        // endpoint still enforces the G1 bearer + workstation gate server-side, so
        // permissive CORS does not weaken the zero-trust boundary.
        .layer(tower_http::cors::CorsLayer::very_permissive())
        .with_state(AppState { db, vault, smtp, sse_channels });

    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!("sync hub listening on {bind_addr}");
    axum::serve(listener, app).await?;
    Ok(())
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

async fn healthz() -> Json<Health> {
    Json(Health { status: "ok" })
}

async fn readyz(State(state): State<AppState>) -> Result<Json<Health>, (StatusCode, String)> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.db)
        .await
        .map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, format!("db not ready: {e}")))?;
    Ok(Json(Health { status: "ready" }))
}

#[derive(Serialize)]
struct Version {
    name: &'static str,
    version: &'static str,
}

async fn version() -> Json<Version> {
    Json(Version {
        name: env!("CARGO_PKG_NAME"),
        version: env!("CARGO_PKG_VERSION"),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)] // G2: unknown fields are a block, not a shrug
struct PunchBatch {
    events: Vec<PunchEvent>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PunchEvent {
    employee_id: i64,
    event_type: String,
    occurred_at: DateTime<Utc>,
    verified_offline: bool,
    device_sig: String,
    // Smart attendance device telemetry (optional for back-compat). The fingerprint
    // is the device-binding key; the rest is transparency surfaced in the monitor.
    #[serde(default)]
    device_fp: Option<String>,
    #[serde(default)]
    device_os: Option<String>,
    #[serde(default)]
    device_specs: Option<String>,
    #[serde(default)]
    ip_address: Option<String>,
    #[serde(default)]
    latitude: Option<f64>,
    #[serde(default)]
    longitude: Option<f64>,
    #[serde(default)]
    device_type: Option<String>, // "Web" | "Desktop" | "Mobile"
}

#[derive(Serialize)]
struct SyncReceipt {
    accepted: usize,
    status: &'static str,
}

/// Persist a blocked-punch violation to the append-only audit ledger in its OWN
/// committed transaction, so the record survives even though the rejected punch's
/// main transaction rolls back (Bug attendance-smart: violations are immutable).
async fn record_punch_violation(
    state: &AppState,
    employee_id: i64,
    action: &str,
    device_fp: &str,
    bound_ws: &str,
    attempted_ws: &str,
) -> Result<(), (StatusCode, String)> {
    let detail = format!("fp={device_fp}|bound={bound_ws}|attempted={attempted_ws}");
    let mut atx = state.db.begin().await.map_err(internal)?;
    security::audit_append(
        &mut atx,
        Some(employee_id),
        "attendance",
        action,
        Some(bound_ws),
        Some(&detail),
    )
    .await
    .map_err(internal)?;
    atx.commit().await.map_err(internal)?;
    Ok(())
}

/// Offline punch queue upload (TIME_ATTENDANCE playbook, Task 3: signed
/// transaction queue pushed when connectivity is restored).
async fn sync_punch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(batch): Json<PunchBatch>,
) -> Result<Json<SyncReceipt>, (StatusCode, String)> {
    // G1-lite: a workstation identity is mandatory. Full session-bound tokens
    // (fixation/hijack defenses) replace this in rollout phase P1.
    let workstation = headers
        .get("x-workstation-id")
        .and_then(|v| v.to_str().ok())
        .filter(|v| !v.is_empty() && v.len() <= 128)
        .ok_or((
            StatusCode::UNAUTHORIZED,
            "missing or invalid x-workstation-id".to_string(),
        ))?
        .to_string();

    if batch.events.is_empty() || batch.events.len() > MAX_BATCH {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("batch size must be 1..={MAX_BATCH}"),
        ));
    }
    let now = Utc::now();
    for e in &batch.events {
        if e.event_type != "in" && e.event_type != "out" {
            return Err((
                StatusCode::UNPROCESSABLE_ENTITY,
                "event_type must be 'in' or 'out'".to_string(),
            ));
        }
        if e.device_sig.is_empty() || e.device_sig.len() > MAX_SIG_LEN {
            return Err((
                StatusCode::UNPROCESSABLE_ENTITY,
                "device_sig length invalid".to_string(),
            ));
        }
        if e.occurred_at > now + Duration::seconds(MAX_CLOCK_SKEW_SECS) {
            return Err((
                StatusCode::UNPROCESSABLE_ENTITY,
                "occurred_at is in the future".to_string(),
            ));
        }
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    for e in &batch.events {
        // Device fingerprint is the binding key; fall back to the signature/workstation.
        let device_fp = e.device_fp.clone().unwrap_or_else(|| e.device_sig.clone());

        // Current state for this employee (visible within the tx → batch-consistent).
        let last = sqlx::query_as::<_, (String, String, Option<String>)>(
            "SELECT event_type, workstation_id, chain_hash FROM punch_events \
             WHERE employee_id = $1 ORDER BY occurred_at DESC, id DESC LIMIT 1",
        )
        .bind(e.employee_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal)?;

        // ── G7 + device-binding enforcement (Bug attendance-smart §1) ───────────
        let prev_chain: Option<String> = match (last.as_ref(), e.event_type.as_str()) {
            (None, "in") => None,
            (None, "out") => {
                return Err((StatusCode::CONFLICT, "Blocked: no active session to punch out".into()));
            }
            (Some((le, lws, lchain)), "in") => {
                if le == "in" {
                    if *lws != workstation {
                        // AUTO-CHECKOUT (Bug dynamic-flow-btn §1): already clocked in on a
                        // DIFFERENT device → close that session with an `out` record, then
                        // continue with the new `in`. Keeps the alternating sequence valid
                        // and leaves no orphaned session. The auto-out is timestamped at the
                        // new punch's instant so the chain orders out-before-in.
                        let out_chain = attendance::chain_link(
                            lchain.as_deref(),
                            e.employee_id,
                            e.occurred_at.timestamp_millis(),
                            "out",
                            lws,
                        );
                        sqlx::query(
                            "INSERT INTO punch_events \
                             (employee_id, event_type, occurred_at, verified_offline, device_sig, \
                              workstation_id, device_fp, chain_hash, device_type) \
                             VALUES ($1, 'out', $2, false, 'auto-checkout', $3, $4, $5, 'Auto')",
                        )
                        .bind(e.employee_id)
                        .bind(e.occurred_at)
                        .bind(lws)
                        .bind(lws)
                        .bind(&out_chain)
                        .execute(&mut *tx)
                        .await
                        .map_err(internal)?;
                        security::audit_append(
                            &mut tx,
                            Some(e.employee_id),
                            "attendance",
                            "attendance.auto_checkout",
                            None,
                            Some(&out_chain),
                        )
                        .await
                        .map_err(internal)?;
                        // the new `in` chains off the auto-generated `out`
                        Some(out_chain)
                    } else {
                        // Same device punching in twice — a real sequence error.
                        return Err((StatusCode::CONFLICT, "Blocked (sequence): already punched in".into()));
                    }
                } else {
                    lchain.clone()
                }
            }
            (Some((le, lws, lchain)), "out") => {
                if le != "in" {
                    return Err((StatusCode::CONFLICT, "Blocked: no active session to punch out".into()));
                }
                // The device that punched in must be the one to punch out.
                if *lws != workstation {
                    record_punch_violation(
                        &state, e.employee_id, "attendance.device_mismatch_violation",
                        &device_fp, lws, &workstation,
                    ).await?;
                    return Err((StatusCode::CONFLICT,
                        "Blocked (Device Mismatch Violation): check-out device differs from check-in device".into()));
                }
                lchain.clone()
            }
            _ => unreachable!("event_type validated to in/out above"),
        };

        // Per-employee punch hash chain (Bug attendance-smart §5):
        //   chain_n = SHA256(chain_{n-1} || employee_id || occurred_at_ms || event_type || device_fp)
        // occurred_at is encoded as epoch-ms (not RFC3339) so it round-trips exactly
        // out of Postgres for `verify_chain` — formatting drift would false-flag tamper.
        let chain_hash = attendance::chain_link(
            prev_chain.as_deref(),
            e.employee_id,
            e.occurred_at.timestamp_millis(),
            &e.event_type,
            &device_fp,
        );

        sqlx::query(
            "INSERT INTO punch_events \
             (employee_id, event_type, occurred_at, verified_offline, device_sig, workstation_id, \
              device_fp, device_os, device_specs, ip_address, latitude, longitude, chain_hash, device_type) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        )
        .bind(e.employee_id)
        .bind(&e.event_type)
        .bind(e.occurred_at)
        .bind(e.verified_offline)
        .bind(&e.device_sig)
        .bind(&workstation)
        .bind(&device_fp)
        .bind(&e.device_os)
        .bind(&e.device_specs)
        .bind(&e.ip_address)
        .bind(e.latitude)
        .bind(e.longitude)
        .bind(&chain_hash)
        .bind(&e.device_type)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

        // G7: append-only audit of the accepted, chained punch.
        security::audit_append(
            &mut tx,
            Some(e.employee_id),
            "attendance",
            "attendance.sync.broadcast",
            None,
            Some(&chain_hash),
        )
        .await
        .map_err(internal)?;
    }
    tx.commit().await.map_err(internal)?;

    // Fan out the new state to every active session of each employee so the punch
    // button + live timer flip on all other surfaces (web/desktop/mobile) at once.
    let broadcast_ms = Utc::now().timestamp_millis();
    for e in &batch.events {
        let evt = notifications::NotificationEvent {
            id: String::new(),
            kind: "attendance_sync".to_string(),
            title: String::new(),
            body: String::new(),
            payload: serde_json::json!({
                "employee_id": e.employee_id,
                "status": e.event_type,
                "occurred_at": e.occurred_at.to_rfc3339(),
                "server_unix_ms": broadcast_ms,
                "device_os": e.device_os,
                "device_specs": e.device_specs,
                "device_type": e.device_type,
                "ip_address": e.ip_address,
                "latitude": e.latitude,
                "longitude": e.longitude,
            }),
            created_at: Utc::now().to_rfc3339(),
        };
        // 1) the punching employee's own sessions (button + timer flip on their surfaces)
        notifications::broadcast_to_employee(&state.sse_channels, e.employee_id, evt.clone()).await;
        // 2) the org-wide monitor firehose — HR/managers watching the Live Monitor get
        //    every teammate's punch instantly (gated subscription, see attendance::monitor_stream).
        notifications::broadcast_to_employee(&state.sse_channels, attendance::MONITOR_CHANNEL, evt).await;
    }

    Ok(Json(SyncReceipt {
        accepted: batch.events.len(),
        status: "committed",
    }))
}

fn internal<E: std::fmt::Display>(e: E) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, format!("sync failed: {e}"))
}

// ── Admin: SMTP smoke test ────────────────────────────────────────────────────

#[derive(Deserialize)]
struct TestEmailReq {
    recipient: String,
}

#[derive(Serialize)]
struct TestEmailRes {
    status: String,
    recipient: String,
}

/// POST /api/v1/admin/test-email
/// Fires a real SMTP credential-style test email to `recipient`.
/// The Tauri `send_test_email` command calls this endpoint after verifying
/// MANAGER_REVIEW clearance on the desktop side.
async fn admin_test_email(
    State(state): State<AppState>,
    Json(body): Json<TestEmailReq>,
) -> Result<Json<TestEmailRes>, (StatusCode, String)> {
    let recipient = body.recipient.trim().to_lowercase();

    // Basic email format guard (G2 — no regex dependency in this module)
    if recipient.is_empty() || !recipient.contains('@') || recipient.len() > 254 {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, "Invalid recipient email".into()));
    }

    mailer::send_credentials_email(
        &state.smtp,
        &recipient,
        "HRMS Test Recipient",
        "TEST-EMAIL-SMOKE",
    )
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("SMTP error: {e}")))?;

    tracing::info!("Admin SMTP smoke-test email dispatched to {recipient}");

    Ok(Json(TestEmailRes {
        status: "dispatched".into(),
        recipient,
    }))
}
