use crate::gates;
use crate::security;
use crate::AppState;
use axum::{
    extract::{Json, Path, State},
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};
use chrono::{NaiveDate, Datelike};

type ApiError = (StatusCode, String);

#[derive(Serialize)]
pub struct LeaveBalanceDto {
    pub leave_type: String,
    pub balance: f64,
    pub pending_balance: f64,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct LeaveRequestDto {
    pub id: i64,
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub leave_type: String,
    pub start_date: String,
    pub end_date: String,
    pub days: f64,
    pub loss_of_pay_days: f64,
    pub status: String,
    pub reason: String,
    pub created_at: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitLeaveRequest {
    pub leave_type: String,
    pub start_date: String,
    pub end_date: String,
    pub reason: String,
}

#[derive(Serialize)]
pub struct TeamAbsenceDto {
    pub date: String,
    pub count: u32,
}

// ── policy validations (keep in sync with tauri) ─────────────────────────────

const HOLIDAYS: &[&str] = &["2026-01-01", "2026-07-04", "2026-11-26", "2026-12-25"];
const BLACKOUT_DATES: &[&str] = &["2026-06-30", "2026-12-24", "2026-12-25", "2026-12-26", "2026-12-31"];

fn is_holiday(date_str: &str) -> bool {
    HOLIDAYS.contains(&date_str)
}

fn is_blackout(date_str: &str) -> bool {
    BLACKOUT_DATES.contains(&date_str)
}

fn evaluate_leave_days(
    start_str: &str,
    end_str: &str,
    has_override: bool,
) -> Result<f64, String> {
    let start = NaiveDate::parse_from_str(start_str, "%Y-%m-%d")
        .map_err(|_| "Invalid start date format (use YYYY-MM-DD)".to_string())?;
    let end = NaiveDate::parse_from_str(end_str, "%Y-%m-%d")
        .map_err(|_| "Invalid end date format (use YYYY-MM-DD)".to_string())?;

    if start > end {
        return Err("Start date must be before or equal to end date".to_string());
    }

    let mut working_days = 0.0;
    let mut curr = start;
    while curr <= end {
        let curr_str = curr.format("%Y-%m-%d").to_string();
        
        if is_blackout(&curr_str) && !has_override {
            return Err(format!(
                "Blocked (policy): Request overlaps with corporate blackout date '{curr_str}'. Requires ADMIN_OVERRIDE."
            ));
        }

        let is_weekend = curr.weekday().number_from_monday() > 5;
        if !is_weekend && !is_holiday(&curr_str) {
            working_days += 1.0;
        }
        curr = curr.succ_opt().ok_or_else(|| "date calculation overflow".to_string())?;
    }

    Ok(working_days)
}

// ── dynamic accruals ──────────────────────────────────────────────────────────

async fn count_completed_shifts(db: &sqlx::PgPool, employee_id: i64) -> Result<u32, sqlx::Error> {
    let rows = sqlx::query_as::<_, (String,)>(
        "SELECT event_type FROM punch_events WHERE employee_id = $1 ORDER BY occurred_at ASC"
    )
    .bind(employee_id)
    .fetch_all(db)
    .await?;

    let mut completed_shifts = 0;
    let mut inside = false;

    for row in rows {
        match row.0.as_str() {
            "in" => {
                inside = true;
            }
            "out" => {
                if inside {
                    completed_shifts += 1;
                    inside = false;
                }
            }
            _ => {}
        }
    }

    Ok(completed_shifts)
}

async fn calculate_accrued_earned_leave(db: &sqlx::PgPool, employee_id: i64) -> Result<f64, sqlx::Error> {
    let completed_shifts = count_completed_shifts(db, employee_id).await?;
    let accrued = completed_shifts as f64 * 0.05;
    let capped = accrued.min(30.0);
    Ok(capped)
}

async fn get_available_balances_internal(
    db: &sqlx::PgPool,
    employee_id: i64,
) -> Result<Vec<LeaveBalanceDto>, sqlx::Error> {
    let earned_accrued = calculate_accrued_earned_leave(db, employee_id).await?;

    let leave_types = &["CasualLeave", "SickLeave", "EarnedLeave", "LossOfPay"];
    let mut dtos = Vec::new();

    for lt in leave_types {
        let base_bal: f64 = if *lt == "EarnedLeave" {
            earned_accrued
        } else if *lt == "CasualLeave" || *lt == "SickLeave" {
            10.0
        } else {
            0.0
        };

        let approved_deductions = sqlx::query_scalar::<_, Option<f64>>(
            "SELECT COALESCE(SUM(days), 0.0)::float8 FROM leave_requests \
             WHERE employee_id = $1 AND leave_type = $2 AND status = 'Approved'",
        )
        .bind(employee_id)
        .bind(*lt)
        .fetch_one(db)
        .await?
        .unwrap_or(0.0);

        let pending_reservation = sqlx::query_scalar::<_, Option<f64>>(
            "SELECT COALESCE(SUM(days), 0.0)::float8 FROM leave_requests \
             WHERE employee_id = $1 AND leave_type = $2 AND status = 'PendingManager'",
        )
        .bind(employee_id)
        .bind(*lt)
        .fetch_one(db)
        .await?
        .unwrap_or(0.0);

        let balance = if *lt == "LossOfPay" {
            approved_deductions
        } else {
            (base_bal - approved_deductions).max(0.0)
        };

        dtos.push(LeaveBalanceDto {
            leave_type: lt.to_string(),
            balance,
            pending_balance: pending_reservation,
        });
    }

    Ok(dtos)
}

// ── Endpoint Handlers ────────────────────────────────────────────────────────

pub async fn get_leave_balances(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<LeaveBalanceDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_leave_clearance(&actor, security::LEAVE_VIEW_BALANCES, "LEAVE_VIEW_BALANCES")?;

    let list = get_available_balances_internal(&state.db, actor.employee_id)
        .await
        .map_err(internal)?;
    Ok(Json(list))
}

pub async fn submit_leave_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SubmitLeaveRequest>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_leave_clearance(&actor, security::LEAVE_SUBMIT_REQUEST, "LEAVE_SUBMIT_REQUEST")?;

    // G2/G3 validations
    gates::check_len("leave_type", &req.leave_type, 30).map_err(blocked)?;
    gates::check_len("start_date", &req.start_date, 10).map_err(blocked)?;
    gates::check_len("end_date", &req.end_date, 10).map_err(blocked)?;
    gates::check_len("reason", &req.reason, 200).map_err(blocked)?;

    let leave_type = gates::sanitize_text("leave_type", &req.leave_type).map_err(blocked)?;
    let start_date = gates::sanitize_text("start_date", &req.start_date).map_err(blocked)?;
    let end_date = gates::sanitize_text("end_date", &req.end_date).map_err(blocked)?;
    let reason = gates::sanitize_text("reason", &req.reason).map_err(blocked)?;

    if leave_type != "CasualLeave" && leave_type != "SickLeave" && leave_type != "EarnedLeave" && leave_type != "LossOfPay" {
        return Err(blocked("Blocked (G3): invalid choice for leave_type".to_string()));
    }

    let has_override = actor.leave_clearance & security::LEAVE_ADMIN_OVERRIDE != 0;
    let requested_days = evaluate_leave_days(&start_date, &end_date, has_override).map_err(blocked)?;

    if requested_days <= 0.0 {
        return Err(blocked("Blocked (policy): Leave period contains zero working days".to_string()));
    }

    let overlap_count: i64 = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT COUNT(*) FROM leave_requests \
         WHERE employee_id = $1 AND status IN ('PendingManager', 'Approved') \
           AND NOT (end_date < $2 OR start_date > $3)",
    )
    .bind(actor.employee_id)
    .bind(&start_date)
    .bind(&end_date)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?
    .unwrap_or(0);

    if overlap_count > 0 {
        return Err(blocked("Blocked (overlap): Overlapping request already exists for this date range".to_string()));
    }

    let balances = get_available_balances_internal(&state.db, actor.employee_id)
        .await
        .map_err(internal)?;
    let balance_dto = balances.iter().find(|b| b.leave_type == leave_type)
        .ok_or_else(|| blocked("Invalid leave type".to_string()))?;

    let available_bal = balance_dto.balance - balance_dto.pending_balance;

    let mut tx = state.db.begin().await.map_err(internal)?;

    // The notification's quick-action buttons resolve ONE request id — the primary
    // leave row (the LoP split row is actioned from the full ledger view).
    let primary_request_id: i64;

    if leave_type == "LossOfPay" || available_bal >= requested_days {
        let req_id = sqlx::query_scalar::<_, i64>(
            "INSERT INTO leave_requests (employee_id, leave_type, start_date, end_date, days, loss_of_pay_days, status, reason) \
             VALUES ($1, $2, $3, $4, $5, $6, 'PendingManager', $7) RETURNING id"
        )
        .bind(actor.employee_id)
        .bind(&leave_type)
        .bind(&start_date)
        .bind(&end_date)
        .bind(requested_days)
        .bind(0.0f64)
        .bind(&reason)
        .fetch_one(&mut *tx)
        .await
        .map_err(internal)?;

        let req_id_str = req_id.to_string();
        security::audit_append(&mut tx, Some(actor.employee_id), "leave", "request.submit", None, Some(&req_id_str))
            .await
            .map_err(internal)?;
        primary_request_id = req_id;
    } else {
        // split
        let primary_days = available_bal.max(0.0);
        let lop_days = requested_days - primary_days;
        let mut split_primary: Option<i64> = None;

        if primary_days > 0.0 {
            let req_id1 = sqlx::query_scalar::<_, i64>(
                "INSERT INTO leave_requests (employee_id, leave_type, start_date, end_date, days, loss_of_pay_days, status, reason) \
                 VALUES ($1, $2, $3, $4, $5, 0.0, 'PendingManager', $6) RETURNING id"
            )
            .bind(actor.employee_id)
            .bind(&leave_type)
            .bind(&start_date)
            .bind(&end_date)
            .bind(primary_days)
            .bind(&reason)
            .fetch_one(&mut *tx)
            .await
            .map_err(internal)?;

            let req_id1_str = req_id1.to_string();
            security::audit_append(&mut tx, Some(actor.employee_id), "leave", "request.submit", None, Some(&req_id1_str))
                .await
                .map_err(internal)?;
            split_primary = Some(req_id1);
        }

        let req_id2 = sqlx::query_scalar::<_, i64>(
            "INSERT INTO leave_requests (employee_id, leave_type, start_date, end_date, days, loss_of_pay_days, status, reason) \
             VALUES ($1, 'LossOfPay', $2, $3, $4, $4, 'PendingManager', $5) RETURNING id"
        )
        .bind(actor.employee_id)
        .bind(&start_date)
        .bind(&end_date)
        .bind(lop_days)
        .bind(&reason)
        .fetch_one(&mut *tx)
        .await
        .map_err(internal)?;

        let req_id2_str = req_id2.to_string();
        security::audit_append(&mut tx, Some(actor.employee_id), "leave", "request.submit_lop", None, Some(&req_id2_str))
            .await
            .map_err(internal)?;
        primary_request_id = split_primary.unwrap_or(req_id2);
    }

    tx.commit().await.map_err(internal)?;

    // ── live in-app notification to approvers (Bug bug-1 §3) ─────────────────────
    // PII-safe: only employees who can actually action the request (LEAVE_EXECUTE_
    // APPROVALS or MANAGER_REVIEW) receive it. Persisted via push_notification so it
    // also shows on the approver's bell after a reload, and broadcast over SSE for
    // the instant feed. Fire-and-forget — a notification failure never fails the
    // request (the leave is already committed).
    {
        let db = state.db.clone();
        let channels = state.sse_channels.clone();
        let applicant_name = actor.full_name.clone();
        let applicant_code = actor.employee_code.clone();
        let applicant_id = actor.employee_id;
        let lt = leave_type.clone();
        let (sd, ed) = (start_date.clone(), end_date.clone());
        tokio::spawn(async move {
            let approvers = sqlx::query_scalar::<_, i64>(
                "SELECT id FROM employees \
                 WHERE status = 'active' AND id <> $1 \
                   AND ((leave_clearance_mask & $2) <> 0 OR (clearance_mask & $3) <> 0)",
            )
            .bind(applicant_id)
            .bind(security::LEAVE_EXECUTE_APPROVALS)
            .bind(security::MANAGER_REVIEW)
            .fetch_all(&db)
            .await
            .unwrap_or_default();

            let body = format!("{lt} applied by {applicant_name} ({applicant_code})");
            // `request_id` links the bell action buttons to the leave row; `action_state`
            // drives the button↔chip render and is flipped on approve/reject.
            let payload = serde_json::json!({
                "applicant_code": applicant_code,
                "applicant_name": applicant_name,
                "leave_type": lt,
                "start_date": sd,
                "end_date": ed,
                "request_id": primary_request_id,
                "action_state": "pending",
            });
            tracing::info!("leave_applied: notifying {} approver(s)", approvers.len());
            // Persist + broadcast (push_notification does both) so the request shows on
            // the approver's bell after a reload and is instantly interactive.
            for approver_id in approvers {
                let _ = crate::notifications::push_notification(
                    &db,
                    &channels,
                    approver_id,
                    "leave_applied",
                    "New leave request",
                    &body,
                    payload.clone(),
                )
                .await;
            }
        });
    }

    // ── leave-request email to manager/HR (Bug leave_bug §3) ─────────────────────
    // Non-blocking + fail-secure: spawned so the HTTP response isn't held on SMTP,
    // and an SMTP failure is logged to the audit ledger rather than rolling back.
    {
        let db = state.db.clone();
        let smtp = state.smtp.clone();
        let actor_id = actor.employee_id;
        let actor_name = actor.full_name.clone();
        let actor_code = actor.employee_code.clone();
        let (lt, sd, ed, dys, rsn) = (
            leave_type.clone(),
            start_date.clone(),
            end_date.clone(),
            requested_days,
            reason.clone(),
        );
        tokio::spawn(async move {
            // Recipient: explicit LEAVE_NOTIFY_EMAIL, else an active HR admin's address.
            let recipient = match std::env::var("LEAVE_NOTIFY_EMAIL") {
                Ok(r) if !r.is_empty() => r,
                _ => sqlx::query_scalar::<_, String>(
                    "SELECT email FROM employees WHERE department = 'Human Resources' \
                     AND status = 'active' ORDER BY employee_code LIMIT 1",
                )
                .fetch_optional(&db)
                .await
                .ok()
                .flatten()
                .unwrap_or_default(),
            };
            if recipient.is_empty() {
                return;
            }
            if let Err(e) = crate::mailer::send_leave_notification_email(
                &smtp, &recipient, &actor_name, &actor_code, &lt, &sd, &ed, dys, &rsn,
            )
            .await
            {
                if let Ok(mut atx) = db.begin().await {
                    let _ = security::audit_append(
                        &mut atx, Some(actor_id), "leave", "request.email_failed", None, Some(&e),
                    )
                    .await;
                    let _ = atx.commit().await;
                }
            }
        });
    }

    Ok(Json("Request submitted successfully".to_string()))
}

pub async fn get_leave_requests(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<LeaveRequestDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_leave_clearance(&actor, security::LEAVE_VIEW_BALANCES, "LEAVE_VIEW_BALANCES")?;

    let is_manager = (actor.clearance & security::MANAGER_REVIEW != 0) ||
                     (actor.leave_clearance & security::LEAVE_EXECUTE_APPROVALS != 0);

    let rows = if is_manager {
        sqlx::query_as::<_, LeaveRequestDto>(
            "SELECT r.id, r.employee_id, e.employee_code, e.full_name, r.leave_type, r.start_date, r.end_date, r.days::float8, r.loss_of_pay_days::float8, r.status, r.reason, r.created_at::text \
             FROM leave_requests r JOIN employees e ON r.employee_id = e.id \
             ORDER BY r.created_at DESC"
        )
        .fetch_all(&state.db)
        .await
        .map_err(internal)?
    } else {
        sqlx::query_as::<_, LeaveRequestDto>(
            "SELECT r.id, r.employee_id, e.employee_code, e.full_name, r.leave_type, r.start_date, r.end_date, r.days::float8, r.loss_of_pay_days::float8, r.status, r.reason, r.created_at::text \
             FROM leave_requests r JOIN employees e ON r.employee_id = e.id \
             WHERE r.employee_id = $1 \
             ORDER BY r.created_at DESC"
        )
        .bind(actor.employee_id)
        .fetch_all(&state.db)
        .await
        .map_err(internal)?
    };

    Ok(Json(rows))
}

pub async fn approve_leave_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(request_id): Path<i64>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_leave_clearance(&actor, security::LEAVE_EXECUTE_APPROVALS, "LEAVE_EXECUTE_APPROVALS")?;

    let (current_status, employee_id): (String, i64) = sqlx::query_as(
        "SELECT status, employee_id FROM leave_requests WHERE id = $1",
    )
    .bind(request_id)
    .fetch_one(&state.db)
    .await
    .map_err(|_| (StatusCode::NOT_FOUND, "Request not found".to_string()))?;

    if current_status != "PendingManager" {
        return Err(blocked("Blocked (workflow): request is not in PendingManager status".to_string()));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    sqlx::query("UPDATE leave_requests SET status = 'Approved', updated_at = now() WHERE id = $1")
        .bind(request_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "leave", "request.approve", Some("PendingManager"), Some("Approved"))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    // Real-time: tell the requesting employee's sessions to re-query (Bug leave_bug §2).
    broadcast_leave_sync(&state, employee_id, "Approved").await;
    // Flip the approvers' leave_applied notification action_state → static chip, live.
    resolve_leave_notifications(&state, request_id, "approved").await;

    Ok(Json("Approved".to_string()))
}

/// Marks every approver's `leave_applied` notification for `request_id` as resolved
/// (`action_state` = approved|rejected) in Postgres, then broadcasts a live
/// `leave_action_resolved` event so each approver's bell flips the buttons to a
/// static chip in real time across all their devices (bug-5 §2/§3).
async fn resolve_leave_notifications(state: &AppState, request_id: i64, action_state: &str) {
    let affected: Vec<i64> = sqlx::query_scalar(
        "UPDATE notifications \
         SET payload_json = jsonb_set(COALESCE(payload_json, '{}'::jsonb), '{action_state}', to_jsonb($2::text)) \
         WHERE kind = 'leave_applied' AND payload_json->>'request_id' = $1 \
         RETURNING employee_id",
    )
    .bind(request_id.to_string())
    .bind(action_state)
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();

    for emp in affected {
        let evt = crate::notifications::NotificationEvent {
            id: String::new(),
            kind: "leave_action_resolved".to_string(),
            title: String::new(),
            body: String::new(),
            payload: serde_json::json!({ "request_id": request_id, "action_state": action_state }),
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        crate::notifications::broadcast_to_employee(&state.sse_channels, emp, evt).await;
    }
}

/// Broadcast a `leave_sync` event to all of an employee's active sessions so their
/// Leave module re-queries status + balances in real time.
async fn broadcast_leave_sync(state: &AppState, employee_id: i64, status: &str) {
    let evt = crate::notifications::NotificationEvent {
        id: String::new(),
        kind: "leave_sync".to_string(),
        title: String::new(),
        body: String::new(),
        payload: serde_json::json!({ "employee_id": employee_id, "status": status }),
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    crate::notifications::broadcast_to_employee(&state.sse_channels, employee_id, evt).await;

    // Also fire a bell notification on the employee's feed so the status change is
    // visible as an alert, not just a silent re-query signal (Bug bug-1 §3).
    // PERSIST it (push_notification) — was SSE-only, so the employee's bell was empty
    // after a reload. Now it survives reload AND pushes live (bug-5 persistence parity).
    let kind = if status == "Approved" { "leave_approved" } else { "leave_rejected" };
    let _ = crate::notifications::push_notification(
        &state.db,
        &state.sse_channels,
        employee_id,
        kind,
        &format!("Leave {status}"),
        &format!("Your leave request was {}.", status.to_lowercase()),
        serde_json::json!({ "status": status }),
    )
    .await;
}

pub async fn reject_leave_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(request_id): Path<i64>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_leave_clearance(&actor, security::LEAVE_EXECUTE_APPROVALS, "LEAVE_EXECUTE_APPROVALS")?;

    let (current_status, employee_id): (String, i64) = sqlx::query_as(
        "SELECT status, employee_id FROM leave_requests WHERE id = $1",
    )
    .bind(request_id)
    .fetch_one(&state.db)
    .await
    .map_err(|_| (StatusCode::NOT_FOUND, "Request not found".to_string()))?;

    if current_status != "PendingManager" {
        return Err(blocked("Blocked (workflow): request is not in PendingManager status".to_string()));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    sqlx::query("UPDATE leave_requests SET status = 'Rejected', updated_at = now() WHERE id = $1")
        .bind(request_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "leave", "request.reject", Some("PendingManager"), Some("Rejected"))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    broadcast_leave_sync(&state, employee_id, "Rejected").await;
    resolve_leave_notifications(&state, request_id, "rejected").await;

    Ok(Json("Rejected".to_string()))
}

pub async fn get_team_absences(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Result<Json<Vec<TeamAbsenceDto>>, ApiError> {
    let _actor = security::authenticate(&state.db, &headers).await?;

    let start_date = params.get("start_date").ok_or_else(|| (StatusCode::BAD_REQUEST, "Missing start_date".to_string()))?;
    let end_date = params.get("end_date").ok_or_else(|| (StatusCode::BAD_REQUEST, "Missing end_date".to_string()))?;

    gates::check_len("start_date", start_date, 10).map_err(blocked)?;
    gates::check_len("end_date", end_date, 10).map_err(blocked)?;

    let start = NaiveDate::parse_from_str(start_date, "%Y-%m-%d")
        .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid start_date".to_string()))?;
    let end = NaiveDate::parse_from_str(end_date, "%Y-%m-%d")
        .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid end_date".to_string()))?;

    let rows = sqlx::query_as::<_, (String, String)>(
        "SELECT start_date, end_date FROM leave_requests \
         WHERE status = 'Approved' AND NOT (end_date < $1 OR start_date > $2)"
    )
    .bind(start_date)
    .bind(end_date)
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let mut curr = start;
    let mut absences = Vec::new();

    while curr <= end {
        let mut count = 0;
        for row in &rows {
            let r_start = NaiveDate::parse_from_str(&row.0, "%Y-%m-%d").unwrap();
            let r_end = NaiveDate::parse_from_str(&row.1, "%Y-%m-%d").unwrap();
            if curr >= r_start && curr <= r_end {
                count += 1;
            }
        }
        absences.push(TeamAbsenceDto {
            date: curr.format("%Y-%m-%d").to_string(),
            count,
        });
        curr = curr.succ_opt().unwrap();
    }

    Ok(Json(absences))
}

fn blocked(msg: String) -> ApiError {
    (StatusCode::UNPROCESSABLE_ENTITY, msg)
}

fn internal<E: std::fmt::Display>(e: E) -> ApiError {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        format!("storage error: {e}"),
    )
}
