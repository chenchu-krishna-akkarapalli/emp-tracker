//! Module `payroll` — Desktop IPC bridge for payroll and notifications.
//! All financial math lives in the hub (server/src/payroll.rs). This module:
//!   • Proxies EXECUTE_PAY_RUN / REVIZE_CONFIG commands to the hub via reqwest
//!   • Handles VIEW_PAYSLIPS commands both locally and via hub
//!   • Executes scheduled payslip releases on app boot
//!   • Manages the local notifications cache (SQLite v7 notifications table)
//!
//! Security: every command checks bitmask clearance (G5) before any I/O.

use crate::{
    auth::{enforce_payroll, PayrollClearance, SessionState},
    storage::{audit_append, Db},
};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;
use uuid::Uuid;

// ── Shared DTOs ───────────────────────────────────────────────────────────────

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct PayslipDto {
    pub id: String,
    pub period_id: String,
    pub period_label: String,
    pub employee_code: String,
    pub full_name: String,
    pub gross_salary: f64,
    pub basic_pay: f64,
    pub hra: f64,
    pub special_allowance: f64,
    pub lop_days: f64,
    pub lop_deduction: f64,
    pub pf_employee: f64,
    pub esi_employee: f64,
    pub pt: f64,
    pub tds: f64,
    pub net_salary: f64,
    pub prev_net_salary: Option<f64>,
    pub variance_pct: Option<f64>,
    pub anomaly_flags: String,
    pub status: String,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct PayrollPeriodDto {
    pub id: String,
    pub period_label: String,
    pub start_date: String,
    pub end_date: String,
    pub process_mode: String,
    pub status: String,
    pub auto_release_at: Option<String>,
    pub readiness_checked_at: Option<String>,
    pub total_gross: f64,
    pub total_net: f64,
    pub entry_count: i64,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct NotificationLocalDto {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub payload_json: Option<String>,
    pub read_at: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct CreatePayrollPeriodLocal {
    pub period_label: String,
    pub start_date: String,
    pub end_date: String,
    pub process_mode: String,
    pub auto_release_at: Option<String>,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct SubmitTaxDeclarationLocal {
    pub fiscal_year: String,
    pub section_80c: f64,
    pub section_80d: f64,
    pub hra_exemption: f64,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct ApplyManualAdjustmentLocal {
    pub entry_id: String,
    pub field_name: String,
    pub new_value: f64,
    pub justification: String,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct SchedulePayslipReleaseLocal {
    pub period_id: String,
    pub employee_ids: Option<Vec<String>>,
    pub scheduled_at: Option<String>,
}

// ── Helper: hub URL ───────────────────────────────────────────────────────────

fn hub_url(path: &str) -> String {
    let base = std::env::var("VITE_API_BASE_URL")
        .unwrap_or_else(|_| "http://localhost:8080/api".into());
    format!("{base}{path}")
}

fn hub_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| format!("http client error: {e}"))
}

// ── Payroll period commands ───────────────────────────────────────────────────

/// EXECUTE_PAY_RUN — delegates to hub (all math is server-side)
#[tauri::command]
pub async fn get_payroll_periods(
    session: State<'_, SessionState>,
) -> Result<Vec<serde_json::Value>, String> {
    enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    let actor = crate::auth::enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    // For desktop, retrieve from hub if available; fall back to local SQLite
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .get(hub_url("/v1/payroll/periods"))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    let body: Vec<serde_json::Value> = resp.json().await.map_err(|e| format!("parse error: {e}"))?;
    let _ = actor;
    Ok(body)
}

#[tauri::command]
pub async fn create_payroll_period(
    req: CreatePayrollPeriodLocal,
    session: State<'_, SessionState>,
) -> Result<serde_json::Value, String> {
    enforce_payroll(&session, PayrollClearance::EXECUTE_PAY_RUN)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .post(hub_url("/v1/payroll/periods"))
        .header("Authorization", format!("Bearer {token}"))
        .json(&req)
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[tauri::command]
pub async fn compute_payroll_readiness(
    period_id: String,
    session: State<'_, SessionState>,
) -> Result<serde_json::Value, String> {
    enforce_payroll(&session, PayrollClearance::EXECUTE_PAY_RUN)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .post(hub_url(&format!("/v1/payroll/periods/{period_id}/readiness")))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[tauri::command]
pub async fn process_payroll_run(
    period_id: String,
    session: State<'_, SessionState>,
) -> Result<serde_json::Value, String> {
    enforce_payroll(&session, PayrollClearance::EXECUTE_PAY_RUN)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .post(hub_url(&format!("/v1/payroll/periods/{period_id}/process")))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[tauri::command]
pub async fn get_payroll_entries(
    period_id: String,
    session: State<'_, SessionState>,
) -> Result<Vec<serde_json::Value>, String> {
    enforce_payroll(&session, PayrollClearance::EXECUTE_PAY_RUN)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .get(hub_url(&format!("/v1/payroll/periods/{period_id}/entries")))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[tauri::command]
pub async fn apply_manual_adjustment(
    req: ApplyManualAdjustmentLocal,
    session: State<'_, SessionState>,
) -> Result<serde_json::Value, String> {
    enforce_payroll(&session, PayrollClearance::EXECUTE_PAY_RUN)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let entry_id = req.entry_id.clone();
    let resp = client
        .post(hub_url(&format!("/v1/payroll/entries/{entry_id}/adjust")))
        .header("Authorization", format!("Bearer {token}"))
        .json(&req)
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[tauri::command]
pub async fn mark_entry_reviewed(
    entry_id: String,
    session: State<'_, SessionState>,
) -> Result<serde_json::Value, String> {
    enforce_payroll(&session, PayrollClearance::EXECUTE_PAY_RUN)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .post(hub_url(&format!("/v1/payroll/entries/{entry_id}/review")))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[tauri::command]
pub async fn approve_payroll_run(
    period_id: String,
    session: State<'_, SessionState>,
) -> Result<serde_json::Value, String> {
    enforce_payroll(&session, PayrollClearance::EXECUTE_PAY_RUN)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .post(hub_url(&format!("/v1/payroll/periods/{period_id}/approve")))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[tauri::command]
pub async fn schedule_payslip_release(
    req: SchedulePayslipReleaseLocal,
    session: State<'_, SessionState>,
) -> Result<serde_json::Value, String> {
    enforce_payroll(&session, PayrollClearance::EXECUTE_PAY_RUN)?;
    let token = get_local_session_token(&session)?;
    let period_id = req.period_id.clone();
    let client = hub_client()?;
    let resp = client
        .post(hub_url(&format!("/v1/payroll/periods/{period_id}/release")))
        .header("Authorization", format!("Bearer {token}"))
        .json(&req)
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[tauri::command]
pub async fn get_payslip_release_status(
    period_id: String,
    session: State<'_, SessionState>,
) -> Result<Vec<serde_json::Value>, String> {
    enforce_payroll(&session, PayrollClearance::EXECUTE_PAY_RUN)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .get(hub_url(&format!("/v1/payroll/periods/{period_id}/release-status")))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

// ── Employee self-service ─────────────────────────────────────────────────────

#[tauri::command]
pub async fn get_my_payslip(
    period_id: String,
    session: State<'_, SessionState>,
) -> Result<serde_json::Value, String> {
    enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .get(hub_url(&format!("/v1/payroll/payslip/{period_id}")))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[tauri::command]
pub fn get_payslip_download_url(
    period_id: String,
    session: State<'_, SessionState>,
) -> Result<String, String> {
    enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    Ok(hub_url(&format!("/v1/payroll/payslip/{period_id}/download")))
}

#[tauri::command]
pub async fn get_tax_declaration(
    session: State<'_, SessionState>,
) -> Result<serde_json::Value, String> {
    enforce_payroll(&session, PayrollClearance::DECLARE_TAX)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .get(hub_url("/v1/payroll/tax-declaration"))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[tauri::command]
pub async fn submit_tax_declaration(
    req: SubmitTaxDeclarationLocal,
    session: State<'_, SessionState>,
) -> Result<serde_json::Value, String> {
    enforce_payroll(&session, PayrollClearance::DECLARE_TAX)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .post(hub_url("/v1/payroll/tax-declaration"))
        .header("Authorization", format!("Bearer {token}"))
        .json(&req)
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[tauri::command]
pub async fn get_salary_structures(
    session: State<'_, SessionState>,
) -> Result<Vec<serde_json::Value>, String> {
    enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .get(hub_url("/v1/payroll/structures"))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[tauri::command]
pub async fn get_employee_salaries(
    session: State<'_, SessionState>,
) -> Result<Vec<serde_json::Value>, String> {
    enforce_payroll(&session, PayrollClearance::REVIZE_CONFIG)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .get(hub_url("/v1/payroll/employee-salaries"))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct UpsertSalaryStructureLocal {
    pub id: Option<String>,
    pub name: String,
    pub basic_pct: f64,
    pub hra_pct: f64,
    pub special_pct: f64,
    pub pt_monthly: f64,
}

#[tauri::command]
pub async fn upsert_salary_structure(
    req: UpsertSalaryStructureLocal,
    session: State<'_, SessionState>,
) -> Result<serde_json::Value, String> {
    enforce_payroll(&session, PayrollClearance::REVIZE_CONFIG)?;
    let token = get_local_session_token(&session)?;
    let client = hub_client()?;
    let resp = client
        .post(hub_url("/v1/payroll/structures"))
        .header("Authorization", format!("Bearer {token}"))
        .json(&req)
        .send()
        .await
        .map_err(|e| format!("hub error: {e}"))?;
    resp.json().await.map_err(|e| format!("parse error: {e}"))
}

// ── Notifications (local SQLite cache) ────────────────────────────────────────

#[tauri::command]
pub fn get_notifications(
    limit: Option<u32>,
    db: State<'_, Db>,
    session: State<'_, SessionState>,
) -> Result<Vec<NotificationLocalDto>, String> {
    enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    let actor = crate::auth::enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
    let lim = limit.unwrap_or(50).min(200) as i64;

    let mut stmt = conn
        .prepare(
            "SELECT id, kind, title, body, payload_json, read_at, created_at
             FROM notifications WHERE employee_id = ?1
             ORDER BY read_at IS NOT NULL, created_at DESC LIMIT ?2",
        )
        .map_err(|e| format!("db error: {e}"))?;

    let rows = stmt
        .query_map(rusqlite::params![actor.employee_id, lim], |r| {
            Ok(NotificationLocalDto {
                id: r.get(0)?,
                kind: r.get(1)?,
                title: r.get(2)?,
                body: r.get(3)?,
                payload_json: r.get(4)?,
                read_at: r.get(5)?,
                created_at: r.get(6)?,
            })
        })
        .map_err(|e| format!("db error: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("db error: {e}"))?;

    Ok(rows)
}

#[tauri::command]
pub fn mark_notification_read(
    notification_id: String,
    db: State<'_, Db>,
    session: State<'_, SessionState>,
) -> Result<i64, String> {
    enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    let actor = crate::auth::enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
    let now = chrono::Utc::now().to_rfc3339();

    conn.execute(
        "UPDATE notifications SET read_at = ?1 WHERE id = ?2 AND employee_id = ?3 AND read_at IS NULL",
        rusqlite::params![now, notification_id, actor.employee_id],
    )
    .map_err(|e| format!("db error: {e}"))?;

    let unread: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM notifications WHERE employee_id = ?1 AND read_at IS NULL",
            [&actor.employee_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("db error: {e}"))?;

    Ok(unread)
}

/// Mark every unread notification for the caller as read in one atomic UPDATE
/// (Bug leave_bug §4). Returns the new unread count (always 0).
///
/// Bug bug-2 §2: after clearing the LOCAL ledger, also tell the hub to broadcast
/// `notifications_read_all` to this employee's OTHER sessions (web/mobile), so the read
/// state syncs across devices. The webview can't reach the hub directly (CSP), so the
/// core bridges it via reqwest. The hub call is best-effort — a failure never fails the
/// local read.
#[tauri::command]
pub async fn mark_all_notifications_read(
    db: State<'_, Db>,
    session: State<'_, SessionState>,
) -> Result<i64, String> {
    let actor = crate::auth::enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    let workstation = db.workstation_tag();

    // Local SQLite clear — scoped so the connection guard is dropped before any await.
    {
        let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE notifications SET read_at = ?1 WHERE employee_id = ?2 AND read_at IS NULL",
            rusqlite::params![now, actor.employee_id],
        )
        .map_err(|e| format!("db error: {e}"))?;
    }

    // Cross-device fan-out via the hub (best-effort).
    if let Ok(token) = get_local_session_token(&session) {
        if let Ok(client) = hub_client() {
            let _ = client
                .post(hub_url("/v1/notifications/read-all"))
                .header("Authorization", format!("Bearer {token}"))
                .header("x-workstation-id", workstation)
                .send()
                .await;
        }
    }

    Ok(0)
}

#[tauri::command]
pub fn get_unread_notification_count(
    db: State<'_, Db>,
    session: State<'_, SessionState>,
) -> Result<i64, String> {
    enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    let actor = crate::auth::enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM notifications WHERE employee_id = ?1 AND read_at IS NULL",
            [&actor.employee_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("db error: {e}"))?;

    Ok(count)
}

/// Called on app boot — fires any scheduled releases that are past their time.
#[tauri::command]
pub fn execute_pending_releases(
    db: State<'_, Db>,
    session: State<'_, SessionState>,
) -> Result<u32, String> {
    enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    let actor = crate::auth::enforce_payroll(&session, PayrollClearance::VIEW_PAYSLIPS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
    let now = chrono::Utc::now().to_rfc3339();

    // Check for due scheduled releases in the local notifications table
    let due: Vec<(String, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, period_id FROM payslip_releases
                 WHERE status = 'scheduled' AND scheduled_at <= ?1 AND employee_id = ?2",
            )
            .map_err(|e| format!("db error: {e}"))?;
        let collected = stmt.query_map(rusqlite::params![now, actor.employee_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|e| format!("db error: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("db error: {e}"))?;
        collected
    };

    let count = due.len() as u32;
    for (release_id, period_id) in &due {
        conn.execute(
            "UPDATE payslip_releases SET status = 'released', released_at = ?1 WHERE id = ?2",
            rusqlite::params![now, release_id],
        )
        .map_err(|e| format!("db error: {e}"))?;

        let notification_id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT OR IGNORE INTO notifications (id, employee_id, kind, title, body, created_at)
             VALUES (?1, ?2, 'payslip_released', 'Payslip Ready', ?3, ?4)",
            rusqlite::params![
                notification_id,
                actor.employee_id,
                format!("Your payslip for period {} is now available.", period_id),
                now,
            ],
        )
        .map_err(|e| format!("db error: {e}"))?;

        audit_append(&conn, Some(actor.employee_id), "payroll", "payslip.local_release", None, None)?;
    }

    Ok(count)
}

// ── Internal helpers ──────────────────────────────────────────────────────────

fn get_local_session_token(session: &SessionState) -> Result<String, String> {
    let guard = session
        .0
        .lock()
        .map_err(|_| "session lock poisoned".to_string())?;
    let s = guard
        .as_ref()
        .ok_or_else(|| "Access denied: no active session".to_string())?;
    Ok(s.session_id.clone())
}
