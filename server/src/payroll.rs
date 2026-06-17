//! Payroll Management — hub-side API (PLAYBOOK_PAYROLL_MANAGEMENT).
//! All statutory math (PF/ESI/PT/TDS) runs only in this module; the frontend
//! and transport layer are read-only consumers of pre-computed aggregates.
//!
//! Gate coverage: G1 (authenticate) · G2 (deny_unknown_fields) · G5 (bitmask)
//!                G7 (audit_append inside tx)

use crate::{
    mailer::{send_payslip_email, PayslipEmailData, SmtpConfig},
    notifications::{self, SseChannels},
    security::{
        audit_append, authenticate, require_payroll_clearance, Actor,
        PAYROLL_DECLARE_TAX, PAYROLL_EXECUTE_PAY_RUN, PAYROLL_REVIZE_CONFIG,
        PAYROLL_VIEW_PAYSLIPS,
    },
    AppState,
};
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

type ApiError = (StatusCode, String);

fn internal<E: std::fmt::Display>(e: E) -> ApiError {
    (StatusCode::INTERNAL_SERVER_ERROR, format!("storage error: {e}"))
}
fn bad(msg: &str) -> ApiError {
    (StatusCode::BAD_REQUEST, msg.to_string())
}
fn forbidden(msg: &str) -> ApiError {
    (StatusCode::FORBIDDEN, msg.to_string())
}

// ── Statutory deduction constants (India FY 2026-27) ─────────────────────────
const PF_RATE: f64 = 0.12;
const PF_BASIC_CAP: f64 = 15_000.0;
const ESI_GROSS_THRESHOLD: f64 = 21_000.0;
const ESI_EMPLOYEE_RATE: f64 = 0.0075;
const INCOME_TAX_SLAB_START: f64 = 250_000.0;
const TDS_BASIC_RATE: f64 = 0.10;

/// Compute statutory deductions given salary components.
/// All math is 4-decimal precision to match payroll industry standards.
struct Deductions {
    pf: f64,
    esi: f64,
    tds: f64,
}

fn compute_deductions(
    annual_ctc: f64,
    basic_pct: f64,
    lop_days: f64,
    working_days: f64,
    section_80c: f64,
    section_80d: f64,
) -> (f64, f64, f64, f64, Deductions) {
    let monthly_ctc = (annual_ctc / 12.0 * 10000.0).round() / 10000.0;
    let basic = (monthly_ctc * basic_pct * 10000.0).round() / 10000.0;
    let hra = (monthly_ctc * 0.20 * 10000.0).round() / 10000.0;
    let special = monthly_ctc - basic - hra;

    // Loss-of-pay deduction (proportional)
    let lop_deduction = if working_days > 0.0 {
        (monthly_ctc / working_days * lop_days * 10000.0).round() / 10000.0
    } else {
        0.0
    };
    let gross = ((monthly_ctc - lop_deduction) * 10000.0).round() / 10000.0;

    // PF: 12% of basic, basic capped at ₹15,000
    let pf_basic = basic.min(PF_BASIC_CAP);
    let pf = (pf_basic * PF_RATE * 10000.0).round() / 10000.0;

    // ESI: 0.75% of gross only if gross ≤ ₹21,000
    let esi = if gross <= ESI_GROSS_THRESHOLD {
        (gross * ESI_EMPLOYEE_RATE * 10000.0).round() / 10000.0
    } else {
        0.0
    };

    // TDS: 10% of (annual taxable - ₹2.5L) ÷ 12, reduced by declarations
    let annual_gross = gross * 12.0;
    let deductions_claimed = section_80c + section_80d;
    let taxable_annual = (annual_gross - deductions_claimed - INCOME_TAX_SLAB_START).max(0.0);
    let tds = (taxable_annual * TDS_BASIC_RATE / 12.0 * 10000.0).round() / 10000.0;

    (
        basic,
        hra,
        special,
        lop_deduction,
        Deductions { pf, esi, tds },
    )
}

fn compute_net(
    gross: f64,
    lop_deduction: f64,
    pf: f64,
    esi: f64,
    pt: f64,
    tds: f64,
) -> f64 {
    ((gross - lop_deduction - pf - esi - pt - tds) * 10000.0).round() / 10000.0
}

// ── DTOs ─────────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatePeriodReq {
    period_label: String,
    start_date: String,
    end_date: String,
    process_mode: String,
    auto_release_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdjustmentReq {
    entry_id: i64,
    field_name: String,
    new_value: f64,
    justification: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseReq {
    period_id: i64,
    employee_ids: Option<Vec<i64>>,
    scheduled_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxDeclReq {
    fiscal_year: String,
    section_80c: f64,
    section_80d: f64,
    hra_exemption: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpsertStructureReq {
    name: String,
    basic_pct: f64,
    hra_pct: f64,
    special_pct: f64,
    pt_monthly: f64,
}

#[derive(Deserialize)]
pub struct PeriodQuery {
    status: Option<String>,
}

// ── Period endpoints ─────────────────────────────────────────────────────────

/// GET /api/v1/payroll/periods
pub async fn get_periods(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<PeriodQuery>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_VIEW_PAYSLIPS, "VIEW_PAYSLIPS")?;

    let rows = if let Some(status) = &q.status {
        sqlx::query!(
            r#"SELECT p.id, p.period_label, p.start_date::TEXT, p.end_date::TEXT,
                      p.process_mode, p.status, p.auto_release_at, p.readiness_checked_at,
                      COALESCE(SUM(e.gross_salary), 0)::FLOAT8 as total_gross,
                      COALESCE(SUM(e.net_salary), 0)::FLOAT8 as total_net,
                      COUNT(e.id)::BIGINT as entry_count
               FROM payroll_periods p
               LEFT JOIN payroll_entries e ON e.period_id = p.id
               WHERE p.status = $1
               GROUP BY p.id ORDER BY p.start_date DESC"#,
            status
        )
        .fetch_all(&state.db)
        .await
        .map_err(internal)?
        .into_iter()
        .map(|r| serde_json::json!({
            "id": r.id, "period_label": r.period_label,
            "start_date": r.start_date, "end_date": r.end_date,
            "process_mode": r.process_mode, "status": r.status,
            "auto_release_at": r.auto_release_at, "readiness_checked_at": r.readiness_checked_at,
            "total_gross": r.total_gross.unwrap_or(0.0),
            "total_net": r.total_net.unwrap_or(0.0),
            "entry_count": r.entry_count.unwrap_or(0),
        }))
        .collect::<Vec<_>>()
    } else {
        sqlx::query!(
            r#"SELECT p.id, p.period_label, p.start_date::TEXT, p.end_date::TEXT,
                      p.process_mode, p.status, p.auto_release_at, p.readiness_checked_at,
                      COALESCE(SUM(e.gross_salary), 0)::FLOAT8 as total_gross,
                      COALESCE(SUM(e.net_salary), 0)::FLOAT8 as total_net,
                      COUNT(e.id)::BIGINT as entry_count
               FROM payroll_periods p
               LEFT JOIN payroll_entries e ON e.period_id = p.id
               GROUP BY p.id ORDER BY p.start_date DESC"#
        )
        .fetch_all(&state.db)
        .await
        .map_err(internal)?
        .into_iter()
        .map(|r| serde_json::json!({
            "id": r.id, "period_label": r.period_label,
            "start_date": r.start_date, "end_date": r.end_date,
            "process_mode": r.process_mode, "status": r.status,
            "auto_release_at": r.auto_release_at, "readiness_checked_at": r.readiness_checked_at,
            "total_gross": r.total_gross.unwrap_or(0.0),
            "total_net": r.total_net.unwrap_or(0.0),
            "entry_count": r.entry_count.unwrap_or(0),
        }))
        .collect::<Vec<_>>()
    };

    Ok(Json(serde_json::json!(rows)))
}

/// POST /api/v1/payroll/periods
pub async fn create_period(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreatePeriodReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_EXECUTE_PAY_RUN, "EXECUTE_PAY_RUN")?;

    if !["auto", "manual", "hybrid"].contains(&req.process_mode.as_str()) {
        return Err(bad("process_mode must be auto|manual|hybrid"));
    }
    if req.period_label.trim().is_empty() || req.period_label.len() > 50 {
        return Err(bad("period_label must be 1-50 chars"));
    }

    let start_date = chrono::NaiveDate::parse_from_str(&req.start_date, "%Y-%m-%d")
        .map_err(|_| bad("Invalid start_date (expected YYYY-MM-DD)"))?;
    let end_date = chrono::NaiveDate::parse_from_str(&req.end_date, "%Y-%m-%d")
        .map_err(|_| bad("Invalid end_date (expected YYYY-MM-DD)"))?;
    let auto_release_at = if let Some(ref s) = req.auto_release_at {
        let parsed = chrono::DateTime::parse_from_rfc3339(s)
            .map_err(|_| bad("Invalid auto_release_at (expected RFC3339)"))?
            .with_timezone(&chrono::Utc);
        Some(parsed)
    } else {
        None
    };

    let mut tx = state.db.begin().await.map_err(internal)?;

    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO payroll_periods (period_label, start_date, end_date, process_mode, auto_release_at)
         VALUES ($1, $2, $3, $4, $5) RETURNING id"
    )
    .bind(&req.period_label)
    .bind(start_date)
    .bind(end_date)
    .bind(&req.process_mode)
    .bind(auto_release_at)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    audit_append(&mut tx, Some(actor.employee_id), "payroll", "period.create", None, None)
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;

    Ok(Json(serde_json::json!({ "id": id })))
}

// ── Readiness check ───────────────────────────────────────────────────────────

/// POST /api/v1/payroll/periods/:id/readiness
pub async fn compute_readiness(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(period_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_EXECUTE_PAY_RUN, "EXECUTE_PAY_RUN")?;

    let period = sqlx::query!("SELECT status FROM payroll_periods WHERE id = $1", period_id)
        .fetch_optional(&state.db)
        .await
        .map_err(internal)?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "period not found".to_string()))?;

    if !["draft", "review"].contains(&period.status.as_str()) {
        return Err(bad("readiness check only allowed on draft/review periods"));
    }

    let employees = sqlx::query!(
        r#"SELECT e.id, e.employee_code, e.full_name,
                  s.annual_ctc, s.basic_pct, s.pt_monthly,
                  COALESCE(td.section_80c, 0.0) as sec_80c,
                  COALESCE(td.section_80d, 0.0) as sec_80d
           FROM employees e
           LEFT JOIN LATERAL (
               SELECT es.annual_ctc, ss.basic_pct, ss.pt_monthly
               FROM employee_salaries es
               JOIN salary_structures ss ON ss.id = es.structure_id
               WHERE es.employee_id = e.id AND es.effective_from <= CURRENT_DATE
               ORDER BY es.effective_from DESC LIMIT 1
           ) s ON true
           LEFT JOIN tax_declarations td
               ON td.employee_id = e.id AND td.fiscal_year = to_char(CURRENT_DATE, 'YYYY') || '-' || to_char(CURRENT_DATE + INTERVAL '1 year', 'YY')
           WHERE e.status = 'active'"#
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let mut items = Vec::new();
    for emp in &employees {
        let mut flags: Vec<String> = Vec::new();
        let mut score = 100i32;

        if emp.annual_ctc.is_none() {
            flags.push("NO_SALARY_ASSIGNED".into());
            score -= 40;
        }
        if emp.sec_80c.is_none() {
            flags.push("NO_TAX_DECL".into());
            score -= 20;
        }
        if emp.basic_pct.is_none() {
            flags.push("NO_STRUCTURE".into());
            score -= 15;
        }

        let score = score.max(0);
        let is_auto_eligible = score >= 60 && flags.iter().all(|f| f != "NO_SALARY_ASSIGNED");

        items.push(serde_json::json!({
            "employee_id": emp.id,
            "employee_code": emp.employee_code,
            "full_name": emp.full_name,
            "score": score,
            "flags": flags,
            "is_auto_eligible": is_auto_eligible,
        }));
    }

    sqlx::query!(
        "UPDATE payroll_periods SET readiness_checked_at = now() WHERE id = $1",
        period_id
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json(serde_json::json!({ "items": items, "total": items.len() })))
}

// ── Pay run ───────────────────────────────────────────────────────────────────

/// POST /api/v1/payroll/periods/:id/process
pub async fn process_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(period_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_EXECUTE_PAY_RUN, "EXECUTE_PAY_RUN")?;

    let period = sqlx::query!("SELECT status FROM payroll_periods WHERE id = $1", period_id)
        .fetch_optional(&state.db)
        .await
        .map_err(internal)?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "period not found".to_string()))?;

    if !["draft", "review"].contains(&period.status.as_str()) {
        return Err(bad("period is already locked"));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query!(
        "UPDATE payroll_periods SET status = 'processing', updated_at = now() WHERE id = $1",
        period_id
    )
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    // Load all active employees with salary and tax declarations
    let employees = sqlx::query!(
        r#"SELECT e.id, e.employee_code, e.full_name,
                  COALESCE(s.annual_ctc, 0.0)::FLOAT8 as annual_ctc,
                  COALESCE(s.basic_pct, 0.40)::FLOAT8 as basic_pct,
                  COALESCE(s.pt_monthly, 200.0)::FLOAT8 as pt_monthly,
                  COALESCE(td.section_80c, 0.0)::FLOAT8 as sec_80c,
                  COALESCE(td.section_80d, 0.0)::FLOAT8 as sec_80d
           FROM employees e
           LEFT JOIN LATERAL (
               SELECT es.annual_ctc, ss.basic_pct, ss.pt_monthly
               FROM employee_salaries es
               JOIN salary_structures ss ON ss.id = es.structure_id
               WHERE es.employee_id = e.id AND es.effective_from <= CURRENT_DATE
               ORDER BY es.effective_from DESC LIMIT 1
           ) s ON true
           LEFT JOIN tax_declarations td
               ON td.employee_id = e.id
               AND td.fiscal_year = to_char(CURRENT_DATE, 'YYYY') || '-' || to_char(CURRENT_DATE + INTERVAL '1 year', 'YY')
           WHERE e.status = 'active'"#
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(internal)?;

    let mut processed = 0usize;
    for emp in &employees {
        let annual_ctc = emp.annual_ctc.unwrap_or(0.0);
        if annual_ctc <= 0.0 {
            continue;
        }
        let basic_pct = emp.basic_pct.unwrap_or(0.40);
        let pt_monthly = emp.pt_monthly.unwrap_or(200.0);
        let sec_80c = emp.sec_80c.unwrap_or(0.0);
        let sec_80d = emp.sec_80d.unwrap_or(0.0);

        // LOP from leave_requests (Approved + LossOfPay type in this period)
        let lop_days: f64 = sqlx::query_scalar!(
            r#"SELECT COALESCE(SUM(loss_of_pay_days), 0.0)::FLOAT8
               FROM leave_requests
               WHERE employee_id = $1 AND status = 'Approved' AND leave_type = 'LossOfPay'
                 AND start_date <= (SELECT end_date::TEXT FROM payroll_periods WHERE id = $2)
                 AND end_date >= (SELECT start_date::TEXT FROM payroll_periods WHERE id = $2)"#,
            emp.id,
            period_id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(internal)?
        .unwrap_or(0.0);

        let working_days = 26.0; // Standard working days per month
        let (basic, hra, special, lop_deduction, ded) =
            compute_deductions(annual_ctc, basic_pct, lop_days, working_days, sec_80c, sec_80d);
        let monthly_ctc = annual_ctc / 12.0;
        let gross = (monthly_ctc - lop_deduction).max(0.0);
        let net = compute_net(gross, 0.0, ded.pf, ded.esi, pt_monthly, ded.tds);
        let _ = (basic, hra, special, lop_deduction);

        // Anomaly flags
        let mut flags: Vec<&str> = Vec::new();
        if net <= 0.0 { flags.push("NEGATIVE_NET"); }

        // Check variance vs last period
        let prev_net: Option<f64> = sqlx::query_scalar!(
            r#"SELECT e2.net_salary::FLOAT8
               FROM payroll_entries e2
               JOIN payroll_periods p2 ON p2.id = e2.period_id
               WHERE e2.employee_id = $1 AND p2.status = 'paid'
               ORDER BY p2.end_date DESC LIMIT 1"#,
            emp.id
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal)?
        .flatten();

        let variance_pct = prev_net.map(|pn| {
            if pn > 0.0 { ((net - pn) / pn * 100.0 * 100.0).round() / 100.0 } else { 0.0 }
        });

        if let Some(v) = variance_pct {
            if v.abs() > 20.0 { flags.push("HIGH_VARIANCE"); }
        }

        let score: i32 = if flags.is_empty() { 100 } else { 60 };
        let flags_str = flags.join(",");

        sqlx::query!(
            r#"INSERT INTO payroll_entries
               (period_id, employee_id, gross_salary, basic_pay, hra, special_allowance,
                lop_days, lop_deduction, pf_employee, esi_employee, pt, tds, net_salary,
                prev_net_salary, variance_pct, anomaly_flags, readiness_score)
               VALUES ($1, $2, $3::FLOAT8, $4::FLOAT8, $5::FLOAT8, $6::FLOAT8, $7::FLOAT8, $8::FLOAT8, $9::FLOAT8, $10::FLOAT8, $11::FLOAT8, $12::FLOAT8, $13::FLOAT8, $14::FLOAT8, $15::FLOAT8, $16, $17)
               ON CONFLICT (period_id, employee_id) DO UPDATE SET
                 gross_salary = EXCLUDED.gross_salary, basic_pay = EXCLUDED.basic_pay,
                 hra = EXCLUDED.hra, special_allowance = EXCLUDED.special_allowance,
                 lop_days = EXCLUDED.lop_days, lop_deduction = EXCLUDED.lop_deduction,
                 pf_employee = EXCLUDED.pf_employee, esi_employee = EXCLUDED.esi_employee,
                 pt = EXCLUDED.pt, tds = EXCLUDED.tds, net_salary = EXCLUDED.net_salary,
                 prev_net_salary = EXCLUDED.prev_net_salary, variance_pct = EXCLUDED.variance_pct,
                 anomaly_flags = EXCLUDED.anomaly_flags, readiness_score = EXCLUDED.readiness_score,
                 updated_at = now()"#,
            period_id, emp.id,
            gross, basic_pct as f64 * annual_ctc / 12.0,
            0.20 * annual_ctc / 12.0, // HRA
            (1.0 - basic_pct - 0.20) * annual_ctc / 12.0, // special
            lop_days, lop_deduction, ded.pf, ded.esi, pt_monthly, ded.tds, net,
            prev_net, variance_pct, flags_str, score,
        )
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

        processed += 1;
    }

    sqlx::query!(
        "UPDATE payroll_periods SET status = 'review', updated_at = now() WHERE id = $1",
        period_id
    )
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    audit_append(&mut tx, Some(actor.employee_id), "payroll", "period.process", None, None)
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;

    Ok(Json(serde_json::json!({ "processed": processed, "status": "review" })))
}

// ── Entries ───────────────────────────────────────────────────────────────────

/// GET /api/v1/payroll/periods/:id/entries
pub async fn get_entries(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(period_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_EXECUTE_PAY_RUN, "EXECUTE_PAY_RUN")?;

    let rows = sqlx::query!(
        r#"SELECT pe.id, pe.employee_id, e.employee_code, e.full_name,
                  pe.gross_salary::FLOAT8, pe.basic_pay::FLOAT8, pe.hra::FLOAT8,
                  pe.special_allowance::FLOAT8, pe.lop_days::FLOAT8, pe.lop_deduction::FLOAT8,
                  pe.pf_employee::FLOAT8, pe.esi_employee::FLOAT8, pe.pt::FLOAT8, pe.tds::FLOAT8,
                  pe.net_salary::FLOAT8, pe.prev_net_salary::FLOAT8, pe.variance_pct::FLOAT8,
                  pe.anomaly_flags, pe.readiness_score, pe.status
           FROM payroll_entries pe
           JOIN employees e ON e.id = pe.employee_id
           WHERE pe.period_id = $1
           ORDER BY e.full_name"#,
        period_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| serde_json::json!({
            "id": r.id, "employee_id": r.employee_id,
            "employee_code": r.employee_code, "full_name": r.full_name,
            "gross_salary": r.gross_salary, "basic_pay": r.basic_pay,
            "hra": r.hra, "special_allowance": r.special_allowance,
            "lop_days": r.lop_days, "lop_deduction": r.lop_deduction,
            "pf_employee": r.pf_employee, "esi_employee": r.esi_employee,
            "pt": r.pt, "tds": r.tds, "net_salary": r.net_salary,
            "prev_net_salary": r.prev_net_salary, "variance_pct": r.variance_pct,
            "anomaly_flags": r.anomaly_flags, "readiness_score": r.readiness_score,
            "status": r.status,
        }))
        .collect();

    Ok(Json(serde_json::json!(list)))
}

// ── Manual adjustments ────────────────────────────────────────────────────────

const ADJUSTABLE_FIELDS: &[&str] = &[
    "lop_days", "lop_deduction", "pf_employee", "esi_employee", "pt", "tds", "net_salary",
];

/// POST /api/v1/payroll/entries/:id/adjust
pub async fn apply_adjustment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(entry_id): Path<i64>,
    Json(req): Json<AdjustmentReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_EXECUTE_PAY_RUN, "EXECUTE_PAY_RUN")?;

    if !ADJUSTABLE_FIELDS.contains(&req.field_name.as_str()) {
        return Err(bad("field_name is not adjustable"));
    }
    if req.justification.trim().len() < 10 {
        return Err(bad("justification must be at least 10 characters"));
    }
    if req.new_value < 0.0 {
        return Err(bad("new_value must be non-negative"));
    }

    let entry = sqlx::query!(
        "SELECT status, lop_days::FLOAT8 as lop_days, lop_deduction::FLOAT8 as lop_deduction,
                pf_employee::FLOAT8 as pf_employee, esi_employee::FLOAT8 as esi_employee,
                pt::FLOAT8 as pt, tds::FLOAT8 as tds, net_salary::FLOAT8 as net_salary
         FROM payroll_entries WHERE id = $1",
        entry_id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?
    .ok_or_else(|| (StatusCode::NOT_FOUND, "entry not found".to_string()))?;

    if entry.status == "approved" || entry.status == "paid" {
        return Err(forbidden("entry is locked (approved/paid)"));
    }

    let old_value: f64 = match req.field_name.as_str() {
        "lop_days" => entry.lop_days.unwrap_or(0.0),
        "lop_deduction" => entry.lop_deduction.unwrap_or(0.0),
        "pf_employee" => entry.pf_employee.unwrap_or(0.0),
        "esi_employee" => entry.esi_employee.unwrap_or(0.0),
        "pt" => entry.pt.unwrap_or(0.0),
        "tds" => entry.tds.unwrap_or(0.0),
        "net_salary" => entry.net_salary.unwrap_or(0.0),
        _ => return Err(bad("unknown field")),
    };

    let mut tx = state.db.begin().await.map_err(internal)?;

    let adj_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO payroll_entry_adjustments (entry_id, adjusted_by, field_name, old_value, new_value, justification)
         VALUES ($1, $2, $3, $4::FLOAT8, $5::FLOAT8, $6) RETURNING id"
    )
    .bind(entry_id)
    .bind(actor.employee_id)
    .bind(&req.field_name)
    .bind(old_value)
    .bind(req.new_value)
    .bind(&req.justification)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    // Apply update to the field. Dynamic field update via match — no raw SQL interpolation.
    let update_sql = match req.field_name.as_str() {
        "lop_days"     => "UPDATE payroll_entries SET lop_days = $1, updated_at = now() WHERE id = $2",
        "lop_deduction"=> "UPDATE payroll_entries SET lop_deduction = $1, updated_at = now() WHERE id = $2",
        "pf_employee"  => "UPDATE payroll_entries SET pf_employee = $1, updated_at = now() WHERE id = $2",
        "esi_employee" => "UPDATE payroll_entries SET esi_employee = $1, updated_at = now() WHERE id = $2",
        "pt"           => "UPDATE payroll_entries SET pt = $1, updated_at = now() WHERE id = $2",
        "tds"          => "UPDATE payroll_entries SET tds = $1, updated_at = now() WHERE id = $2",
        "net_salary"   => "UPDATE payroll_entries SET net_salary = $1, updated_at = now() WHERE id = $2",
        _ => return Err(bad("unknown field")),
    };

    sqlx::query(update_sql)
        .bind(req.new_value)
        .bind(entry_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    audit_append(&mut tx, Some(actor.employee_id), "payroll", "entry.adjust", None, None)
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;

    Ok(Json(serde_json::json!({ "adjustment_id": adj_id })))
}

/// POST /api/v1/payroll/entries/:id/review
pub async fn mark_reviewed(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(entry_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_EXECUTE_PAY_RUN, "EXECUTE_PAY_RUN")?;

    sqlx::query!(
        "UPDATE payroll_entries SET status = 'reviewed', updated_at = now() WHERE id = $1 AND status = 'draft'",
        entry_id
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json(serde_json::json!({ "status": "reviewed" })))
}

// ── Approve period ────────────────────────────────────────────────────────────

/// POST /api/v1/payroll/periods/:id/approve
pub async fn approve_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(period_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_EXECUTE_PAY_RUN, "EXECUTE_PAY_RUN")?;

    let period = sqlx::query!("SELECT status FROM payroll_periods WHERE id = $1", period_id)
        .fetch_optional(&state.db)
        .await
        .map_err(internal)?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "period not found".to_string()))?;

    if period.status != "review" {
        return Err(bad("only review-status periods can be approved"));
    }

    // Ensure all entries are reviewed
    let unreviewed: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM payroll_entries WHERE period_id = $1 AND status = 'draft'",
        period_id
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?
    .unwrap_or(0);

    if unreviewed > 0 {
        return Err(bad(&format!("{unreviewed} entries still in draft — review all before approving")));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query!(
        "UPDATE payroll_periods SET status = 'approved', updated_at = now() WHERE id = $1",
        period_id
    )
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    sqlx::query!(
        "UPDATE payroll_entries SET status = 'approved', updated_at = now() WHERE period_id = $1",
        period_id
    )
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    // Notify all employees in this period
    let emp_ids = sqlx::query_scalar!(
        "SELECT employee_id FROM payroll_entries WHERE period_id = $1",
        period_id
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(internal)?;

    let period_label = sqlx::query_scalar!(
        "SELECT period_label FROM payroll_periods WHERE id = $1", period_id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    audit_append(&mut tx, Some(actor.employee_id), "payroll", "period.approve", None, None)
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;

    // SSE notify each employee asynchronously
    for emp_id in emp_ids {
        let channels = state.sse_channels.clone();
        let db = state.db.clone();
        let label = period_label.clone();
        tokio::spawn(async move {
            let _ = notifications::push_notification(
                &db,
                &channels,
                emp_id,
                "payroll_approved",
                &format!("Payroll approved: {label}"),
                "Your payroll has been approved and is pending release.",
                serde_json::json!({ "period_id": period_id, "period_label": label }),
            )
            .await;
        });
    }

    Ok(Json(serde_json::json!({ "status": "approved" })))
}

// ── Payslip release ───────────────────────────────────────────────────────────

/// POST /api/v1/payroll/periods/:id/release
pub async fn schedule_release(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(period_id): Path<i64>,
    Json(req): Json<ReleaseReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_EXECUTE_PAY_RUN, "EXECUTE_PAY_RUN")?;

    let period = sqlx::query!("SELECT status, period_label FROM payroll_periods WHERE id = $1", period_id)
        .fetch_optional(&state.db)
        .await
        .map_err(internal)?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "period not found".to_string()))?;

    if period.status != "approved" {
        return Err(bad("period must be approved before releasing payslips"));
    }

    // Load target employees
    let entries = sqlx::query!(
        r#"SELECT pe.id as entry_id, pe.employee_id, e.email, e.full_name, e.employee_code,
                  pe.gross_salary::FLOAT8, pe.basic_pay::FLOAT8, pe.hra::FLOAT8,
                  pe.special_allowance::FLOAT8, pe.lop_days::FLOAT8, pe.lop_deduction::FLOAT8,
                  pe.pf_employee::FLOAT8, pe.esi_employee::FLOAT8, pe.pt::FLOAT8,
                  pe.tds::FLOAT8, pe.net_salary::FLOAT8
           FROM payroll_entries pe
           JOIN employees e ON e.id = pe.employee_id
           WHERE pe.period_id = $1 AND pe.status = 'approved'"#,
        period_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let scheduled_at_dt = if let Some(ref s) = req.scheduled_at {
        let parsed = chrono::DateTime::parse_from_rfc3339(s)
            .map_err(|_| bad("Invalid scheduled_at (expected RFC3339 format)"))?
            .with_timezone(&chrono::Utc);
        Some(parsed)
    } else {
        None
    };

    let is_immediate = req.scheduled_at.is_none();
    let mut released = 0usize;

    let mut tx = state.db.begin().await.map_err(internal)?;

    for entry in &entries {
        // Filter by employee_ids if provided
        if let Some(ref ids) = req.employee_ids {
            if !ids.contains(&entry.employee_id) { continue; }
        }

        let status = if is_immediate { "released" } else { "scheduled" };

        sqlx::query!(
            "INSERT INTO payslip_releases (period_id, employee_id, released_by, released_at, scheduled_at, status)
             VALUES ($1, $2, $3, CASE WHEN $4 THEN now() ELSE NULL END, $5, $6)
             ON CONFLICT (period_id, employee_id) DO UPDATE SET
               status = EXCLUDED.status, released_at = EXCLUDED.released_at,
               scheduled_at = EXCLUDED.scheduled_at",
            period_id, entry.employee_id, actor.employee_id,
            is_immediate, scheduled_at_dt, status,
        )
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

        if is_immediate {
            sqlx::query!(
                "UPDATE payroll_entries SET status = 'paid', updated_at = now() WHERE id = $1",
                entry.entry_id
            )
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        }

        released += 1;
    }

    if is_immediate {
        sqlx::query!(
            "UPDATE payroll_periods SET status = 'paid', updated_at = now() WHERE id = $1",
            period_id
        )
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    } else {
        sqlx::query!(
            "UPDATE payroll_periods SET status = 'releasing', auto_release_at = $2, updated_at = now() WHERE id = $1",
            period_id, scheduled_at_dt
        )
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    }

    audit_append(&mut tx, Some(actor.employee_id), "payroll", "payslip.release", None, None)
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;

    // Async: SSE push + SMTP email for immediate releases
    if is_immediate {
        let period_label = period.period_label.clone();
        let smtp = state.smtp.clone();
        let channels = state.sse_channels.clone();
        let db = state.db.clone();
        let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "localhost:8080".into());
        let host_base = format!("http://{bind_addr}");

        for entry in entries.into_iter() {
            let label = period_label.clone();
            let smtp_cfg = smtp.clone();
            let ch = channels.clone();
            let db2 = db.clone();
            let hb = host_base.clone();

            tokio::spawn(async move {
                // SSE push
                let _ = notifications::push_notification(
                    &db2, &ch, entry.employee_id,
                    "payslip_released",
                    &format!("Payslip ready: {label}"),
                    &format!("Your {} payslip is available. Net pay: ₹{:.2}", label, entry.net_salary.unwrap_or(0.0)),
                    serde_json::json!({ "period_id": period_id, "period_label": label }),
                )
                .await;

                // SMTP email
                let download_url = format!("{hb}/api/v1/payroll/payslip/{period_id}/download");
                let payslip_data = PayslipEmailData {
                    period_label: label.clone(),
                    employee_code: entry.employee_code.clone(),
                    full_name: entry.full_name.clone(),
                    gross_salary: entry.gross_salary.unwrap_or(0.0),
                    basic_pay: entry.basic_pay.unwrap_or(0.0),
                    hra: entry.hra.unwrap_or(0.0),
                    special_allowance: entry.special_allowance.unwrap_or(0.0),
                    lop_days: entry.lop_days.unwrap_or(0.0),
                    lop_deduction: entry.lop_deduction.unwrap_or(0.0),
                    pf_employee: entry.pf_employee.unwrap_or(0.0),
                    esi_employee: entry.esi_employee.unwrap_or(0.0),
                    pt: entry.pt.unwrap_or(0.0),
                    tds: entry.tds.unwrap_or(0.0),
                    net_salary: entry.net_salary.unwrap_or(0.0),
                };

                let email_status = match send_payslip_email(&smtp_cfg, &entry.email, &payslip_data, &download_url).await {
                    Ok(_) => { tracing::info!("payslip email sent to {}", entry.email); "sent" }
                    Err(e) => { tracing::error!("payslip email failed for {}: {e}", entry.email); "failed" }
                };

                let _ = sqlx::query!(
                    "INSERT INTO email_log (employee_id, recipient_email, subject, kind, status, sent_at)
                     VALUES ($1, $2, $3, 'payslip_released', $4, CASE WHEN $4 = 'sent' THEN now() ELSE NULL END)",
                    entry.employee_id,
                    entry.email,
                    format!("[Employee Tracker] Your {} Payslip is Ready", label),
                    email_status,
                )
                .execute(&db2)
                .await;
            });
        }
    }

    Ok(Json(serde_json::json!({ "released": released, "immediate": is_immediate })))
}

/// GET /api/v1/payroll/periods/:id/release-status
pub async fn get_release_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(period_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_EXECUTE_PAY_RUN, "EXECUTE_PAY_RUN")?;

    let rows = sqlx::query!(
        r#"SELECT pr.employee_id, e.full_name, e.employee_code,
                  pr.status, pr.released_at, pr.scheduled_at
           FROM payslip_releases pr
           JOIN employees e ON e.id = pr.employee_id
           WHERE pr.period_id = $1
           ORDER BY e.full_name"#,
        period_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| serde_json::json!({
            "employee_id": r.employee_id,
            "full_name": r.full_name,
            "employee_code": r.employee_code,
            "status": r.status,
            "released_at": r.released_at,
            "scheduled_at": r.scheduled_at,
        }))
        .collect();

    Ok(Json(serde_json::json!(list)))
}

// ── Employee payslip view ─────────────────────────────────────────────────────

/// GET /api/v1/payroll/payslip/:period_id
pub async fn get_my_payslip(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(period_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_VIEW_PAYSLIPS, "VIEW_PAYSLIPS")?;

    let row = sqlx::query!(
        r#"SELECT pe.id, pe.period_id, pp.period_label, e.employee_code, e.full_name,
                  pe.gross_salary::FLOAT8, pe.basic_pay::FLOAT8, pe.hra::FLOAT8,
                  pe.special_allowance::FLOAT8, pe.lop_days::FLOAT8, pe.lop_deduction::FLOAT8,
                  pe.pf_employee::FLOAT8, pe.esi_employee::FLOAT8, pe.pt::FLOAT8,
                  pe.tds::FLOAT8, pe.net_salary::FLOAT8, pe.prev_net_salary::FLOAT8,
                  pe.variance_pct::FLOAT8, pe.anomaly_flags, pe.status
           FROM payroll_entries pe
           JOIN payroll_periods pp ON pp.id = pe.period_id
           JOIN employees e ON e.id = pe.employee_id
           WHERE pe.period_id = $1 AND pe.employee_id = $2"#,
        period_id, actor.employee_id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?
    .ok_or_else(|| (StatusCode::NOT_FOUND, "payslip not found".to_string()))?;

    Ok(Json(serde_json::json!({
        "id": row.id, "period_id": row.period_id, "period_label": row.period_label,
        "employee_code": row.employee_code, "full_name": row.full_name,
        "gross_salary": row.gross_salary, "basic_pay": row.basic_pay, "hra": row.hra,
        "special_allowance": row.special_allowance, "lop_days": row.lop_days,
        "lop_deduction": row.lop_deduction, "pf_employee": row.pf_employee,
        "esi_employee": row.esi_employee, "pt": row.pt, "tds": row.tds,
        "net_salary": row.net_salary, "prev_net_salary": row.prev_net_salary,
        "variance_pct": row.variance_pct, "anomaly_flags": row.anomaly_flags,
        "status": row.status,
    })))
}

/// GET /api/v1/payroll/payslip/:period_id/download
pub async fn download_payslip(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(period_id): Path<i64>,
) -> Result<impl IntoResponse, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_VIEW_PAYSLIPS, "VIEW_PAYSLIPS")?;

    let row = sqlx::query!(
        r#"SELECT pp.period_label, e.employee_code, e.full_name,
                  pe.gross_salary::FLOAT8, pe.basic_pay::FLOAT8, pe.hra::FLOAT8,
                  pe.special_allowance::FLOAT8, pe.lop_days::FLOAT8, pe.lop_deduction::FLOAT8,
                  pe.pf_employee::FLOAT8, pe.esi_employee::FLOAT8, pe.pt::FLOAT8,
                  pe.tds::FLOAT8, pe.net_salary::FLOAT8
           FROM payroll_entries pe
           JOIN payroll_periods pp ON pp.id = pe.period_id
           JOIN employees e ON e.id = pe.employee_id
           WHERE pe.period_id = $1 AND pe.employee_id = $2"#,
        period_id, actor.employee_id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?
    .ok_or_else(|| (StatusCode::NOT_FOUND, "payslip not found".to_string()))?;

    let data = PayslipEmailData {
        period_label: row.period_label,
        employee_code: row.employee_code,
        full_name: row.full_name.clone(),
        gross_salary: row.gross_salary.unwrap_or(0.0),
        basic_pay: row.basic_pay.unwrap_or(0.0),
        hra: row.hra.unwrap_or(0.0),
        special_allowance: row.special_allowance.unwrap_or(0.0),
        lop_days: row.lop_days.unwrap_or(0.0),
        lop_deduction: row.lop_deduction.unwrap_or(0.0),
        pf_employee: row.pf_employee.unwrap_or(0.0),
        esi_employee: row.esi_employee.unwrap_or(0.0),
        pt: row.pt.unwrap_or(0.0),
        tds: row.tds.unwrap_or(0.0),
        net_salary: row.net_salary.unwrap_or(0.0),
    };

    // Reuse the mailer's HTML renderer for the download attachment
    let html = crate::mailer::render_html_for_download(&data);
    let filename = format!("payslip-{}.html", data.period_label.replace(' ', "-"));

    let mut headers = header::HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, header::HeaderValue::from_static("text/html; charset=utf-8"));
    if let Ok(value) = header::HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }

    Ok((headers, html))
}

// ── Tax declarations ──────────────────────────────────────────────────────────

/// GET /api/v1/payroll/tax-declaration
pub async fn get_tax_decl(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_DECLARE_TAX, "DECLARE_TAX")?;

    let row = sqlx::query!(
        r#"SELECT fiscal_year, section_80c::FLOAT8, section_80d::FLOAT8,
                  hra_exemption::FLOAT8, declared_at
           FROM tax_declarations WHERE employee_id = $1
           ORDER BY fiscal_year DESC LIMIT 1"#,
        actor.employee_id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json(match row {
        Some(r) => serde_json::json!({
            "fiscal_year": r.fiscal_year,
            "section_80c": r.section_80c,
            "section_80d": r.section_80d,
            "hra_exemption": r.hra_exemption,
            "declared_at": r.declared_at,
        }),
        None => serde_json::json!(null),
    }))
}

/// POST /api/v1/payroll/tax-declaration
pub async fn submit_tax_decl(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<TaxDeclReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_DECLARE_TAX, "DECLARE_TAX")?;

    if req.section_80c < 0.0 || req.section_80c > 150_000.0 {
        return Err(bad("80C must be 0–₹1,50,000"));
    }
    if req.section_80d < 0.0 || req.section_80d > 75_000.0 {
        return Err(bad("80D must be 0–₹75,000"));
    }
    if req.hra_exemption < 0.0 {
        return Err(bad("hra_exemption must be non-negative"));
    }
    if req.fiscal_year.len() != 7 {
        return Err(bad("fiscal_year must be YYYY-YY"));
    }

    sqlx::query!(
        "INSERT INTO tax_declarations (employee_id, fiscal_year, section_80c, section_80d, hra_exemption)
         VALUES ($1, $2, $3::FLOAT8, $4::FLOAT8, $5::FLOAT8)
         ON CONFLICT (employee_id, fiscal_year) DO UPDATE SET
           section_80c = EXCLUDED.section_80c,
           section_80d = EXCLUDED.section_80d,
           hra_exemption = EXCLUDED.hra_exemption,
           updated_at = now()",
        actor.employee_id, req.fiscal_year, req.section_80c, req.section_80d, req.hra_exemption
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json(serde_json::json!({ "status": "saved" })))
}

// ── Salary structures ─────────────────────────────────────────────────────────

/// GET /api/v1/payroll/structures
pub async fn get_structures(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_VIEW_PAYSLIPS, "VIEW_PAYSLIPS")?;

    let rows = sqlx::query!(
        "SELECT id, name, basic_pct::FLOAT8, hra_pct::FLOAT8, special_pct::FLOAT8, pt_monthly::FLOAT8
         FROM salary_structures ORDER BY name"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| serde_json::json!({
            "id": r.id, "name": r.name,
            "basic_pct": r.basic_pct, "hra_pct": r.hra_pct,
            "special_pct": r.special_pct, "pt_monthly": r.pt_monthly,
        }))
        .collect();

    Ok(Json(serde_json::json!(list)))
}

/// POST /api/v1/payroll/structures
pub async fn upsert_structure(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpsertStructureReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_REVIZE_CONFIG, "REVIZE_CONFIG")?;

    if (req.basic_pct + req.hra_pct + req.special_pct) > 1.0 {
        return Err(bad("component percentages must sum to ≤ 1.0"));
    }
    if req.pt_monthly < 0.0 || req.pt_monthly > 2500.0 {
        return Err(bad("pt_monthly must be 0–2500"));
    }

    sqlx::query!(
        "INSERT INTO salary_structures (name, basic_pct, hra_pct, special_pct, pt_monthly)
         VALUES ($1, $2::FLOAT8, $3::FLOAT8, $4::FLOAT8, $5::FLOAT8)
         ON CONFLICT (name) DO UPDATE SET
           basic_pct = EXCLUDED.basic_pct, hra_pct = EXCLUDED.hra_pct,
           special_pct = EXCLUDED.special_pct, pt_monthly = EXCLUDED.pt_monthly,
           updated_at = now()",
        req.name, req.basic_pct, req.hra_pct, req.special_pct, req.pt_monthly
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json(serde_json::json!({ "status": "saved" })))
}

/// GET /api/v1/payroll/employee-salaries
pub async fn get_emp_salaries(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_REVIZE_CONFIG, "REVIZE_CONFIG")?;

    let rows = sqlx::query!(
        r#"SELECT e.id as employee_id, e.full_name, e.employee_code,
                  es.annual_ctc::FLOAT8, ss.name as structure_name,
                  es.effective_from::TEXT
           FROM employee_salaries es
           JOIN employees e ON e.id = es.employee_id
           JOIN salary_structures ss ON ss.id = es.structure_id
           ORDER BY e.full_name, es.effective_from DESC"#
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| serde_json::json!({
            "employee_id": r.employee_id,
            "full_name": r.full_name,
            "employee_code": r.employee_code,
            "annual_ctc": r.annual_ctc,
            "structure_name": r.structure_name,
            "effective_from": r.effective_from,
        }))
        .collect();

    Ok(Json(serde_json::json!(list)))
}

/// Starts a background tokio task that periodically polls the database
/// for scheduled payslip releases and auto-releases them once their scheduled_at has passed.
pub async fn start_payroll_scheduler(
    db: sqlx::PgPool,
    smtp: crate::mailer::SmtpConfig,
    channels: crate::notifications::SseChannels,
) {
    tokio::spawn(async move {
        tracing::info!("Payroll background automation scheduler started.");
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(15)).await;
            if let Err(e) = check_and_execute_scheduled_releases(&db, &smtp, &channels).await {
                tracing::error!("Payroll scheduler error: {e}");
            }
        }
    });
}

async fn check_and_execute_scheduled_releases(
    db: &sqlx::PgPool,
    smtp: &crate::mailer::SmtpConfig,
    channels: &crate::notifications::SseChannels,
) -> Result<(), String> {
    // 1. Find all periods in 'releasing' state that have reached their auto_release_at
    let periods = sqlx::query!(
        r#"SELECT id, period_label FROM payroll_periods 
           WHERE status = 'releasing' AND auto_release_at <= now()"#
    )
    .fetch_all(db)
    .await
    .map_err(|e| format!("query releasing periods: {e}"))?;

    for p in periods {
        let period_id = p.id;
        let period_label = p.period_label;

        // Load all scheduled releases for this period
        let entries = sqlx::query!(
            r#"SELECT pe.id as entry_id, pe.employee_id, e.email, e.full_name, e.employee_code,
                      pe.gross_salary::FLOAT8, pe.basic_pay::FLOAT8, pe.hra::FLOAT8,
                      pe.special_allowance::FLOAT8, pe.lop_days::FLOAT8, pe.lop_deduction::FLOAT8,
                      pe.pf_employee::FLOAT8, pe.esi_employee::FLOAT8, pe.pt::FLOAT8,
                      pe.tds::FLOAT8, pe.net_salary::FLOAT8
               FROM payroll_entries pe
               JOIN employees e ON e.id = pe.employee_id
               JOIN payslip_releases pr ON pr.period_id = pe.period_id AND pr.employee_id = pe.employee_id
               WHERE pe.period_id = $1 AND pr.status = 'scheduled' AND pr.scheduled_at <= now()"#,
            period_id
        )
        .fetch_all(db)
        .await
        .map_err(|e| format!("query scheduled releases for period: {e}"))?;

        if entries.is_empty() {
            // Check if there are any remaining unpaid entries in general.
            // If none are unpaid, we transition the period status to paid.
            let unpaid_count = sqlx::query_scalar!(
                "SELECT COUNT(*) FROM payroll_entries WHERE period_id = $1 AND status != 'paid'",
                period_id
            )
            .fetch_one(db)
            .await
            .map_err(|e| format!("count unpaid entries: {e}"))?
            .unwrap_or(0);

            if unpaid_count == 0 {
                sqlx::query!(
                    "UPDATE payroll_periods SET status = 'paid', updated_at = now() WHERE id = $1",
                    period_id
                )
                .execute(db)
                .await
                .map_err(|e| format!("close releasing period: {e}"))?;
            }
            continue;
        }

        let mut tx = db.begin().await.map_err(|e| format!("begin transaction: {e}"))?;

        for entry in &entries {
            sqlx::query!(
                "UPDATE payslip_releases SET status = 'released', released_at = now() 
                 WHERE period_id = $1 AND employee_id = $2",
                period_id,
                entry.employee_id
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("update release status: {e}"))?;

            sqlx::query!(
                "UPDATE payroll_entries SET status = 'paid', updated_at = now() WHERE id = $1",
                entry.entry_id
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("update entry status: {e}"))?;
        }

        // Check if all entries for this period are now paid/released.
        let unpaid_count = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM payroll_entries WHERE period_id = $1 AND status != 'paid'",
            period_id
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| format!("count unpaid entries: {e}"))?
        .unwrap_or(0);

        if unpaid_count == 0 {
            sqlx::query!(
                "UPDATE payroll_periods SET status = 'paid', updated_at = now() WHERE id = $1",
                period_id
            )
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("update period to paid: {e}"))?;
        }

        crate::security::audit_append(
            &mut tx,
            None, // System automated release, so no specific actor
            "payroll",
            "payslip.auto_release",
            None,
            None,
        )
        .await
        .map_err(|e| format!("audit append: {e}"))?;

        tx.commit().await.map_err(|e| format!("commit transaction: {e}"))?;

        // Dispatch notifications and emails asynchronously
        let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "localhost:8080".into());
        let host_base = format!("http://{bind_addr}");

        for entry in entries {
            let label = period_label.clone();
            let smtp_cfg = smtp.clone();
            let ch = channels.clone();
            let db2 = db.clone();
            let hb = host_base.clone();

            tokio::spawn(async move {
                // SSE push
                let _ = crate::notifications::push_notification(
                    &db2, &ch, entry.employee_id,
                    "payslip_released",
                    &format!("Payslip ready: {label}"),
                    &format!("Your {} payslip is available. Net pay: ₹{:.2}", label, entry.net_salary.unwrap_or(0.0)),
                    serde_json::json!({ "period_id": period_id, "period_label": label }),
                )
                .await;

                // SMTP email
                let download_url = format!("{hb}/api/v1/payroll/payslip/{period_id}/download");
                let payslip_data = crate::mailer::PayslipEmailData {
                    period_label: label.clone(),
                    employee_code: entry.employee_code.clone(),
                    full_name: entry.full_name.clone(),
                    gross_salary: entry.gross_salary.unwrap_or(0.0),
                    basic_pay: entry.basic_pay.unwrap_or(0.0),
                    hra: entry.hra.unwrap_or(0.0),
                    special_allowance: entry.special_allowance.unwrap_or(0.0),
                    lop_days: entry.lop_days.unwrap_or(0.0),
                    lop_deduction: entry.lop_deduction.unwrap_or(0.0),
                    pf_employee: entry.pf_employee.unwrap_or(0.0),
                    esi_employee: entry.esi_employee.unwrap_or(0.0),
                    pt: entry.pt.unwrap_or(0.0),
                    tds: entry.tds.unwrap_or(0.0),
                    net_salary: entry.net_salary.unwrap_or(0.0),
                };

                let email_status = match crate::mailer::send_payslip_email(&smtp_cfg, &entry.email, &payslip_data, &download_url).await {
                    Ok(_) => { tracing::info!("payslip email sent to {}", entry.email); "sent" }
                    Err(e) => { tracing::error!("payslip email failed for {}: {e}", entry.email); "failed" }
                };

                let _ = sqlx::query!(
                    "INSERT INTO email_log (employee_id, recipient_email, subject, kind, status, sent_at)
                     VALUES ($1, $2, $3, 'payslip_released', $4, CASE WHEN $4 = 'sent' THEN now() ELSE NULL END)",
                    entry.employee_id,
                    entry.email,
                    format!("[Employee Tracker] Your {} Payslip is Ready", label),
                    email_status,
                )
                .execute(&db2)
                .await;
            });
        }
    }

    Ok(())
}

/// GET /api/v1/payroll/email-logs
/// Returns the last 50 SMTP email transactional logs.
pub async fn get_email_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, PAYROLL_EXECUTE_PAY_RUN, "EXECUTE_PAY_RUN")?;

    let rows = sqlx::query!(
        r#"SELECT id, recipient_email, subject, status, error_msg, sent_at, created_at
           FROM email_log
           ORDER BY created_at DESC LIMIT 50"#
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| serde_json::json!({
            "id": r.id,
            "recipient_email": r.recipient_email,
            "subject": r.subject,
            "status": r.status,
            "error_msg": r.error_msg,
            "sent_at": r.sent_at,
            "created_at": r.created_at,
        }))
        .collect();

    Ok(Json(serde_json::json!(list)))
}


