use crate::gates;
use crate::security;
use crate::AppState;
use axum::{
    extract::{Json, State},
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};
use chrono::{NaiveDate, Duration};
use std::collections::HashMap;

type ApiError = (StatusCode, String);

#[derive(Serialize)]
pub struct ShiftTemplateDto {
    pub id: i64,
    pub name: String,
    pub slot_mask: i64,
    pub color: String,
}

#[derive(Serialize)]
pub struct RotaAssignmentDto {
    pub id: i64,
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub shift_id: Option<i64>,
    pub shift_name: Option<String>,
    pub date_string: String,
    pub slot_mask: i64,
    pub total_hours: f64,
    pub night_hours: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DefineShiftTemplate {
    pub name: String,
    pub slot_mask: i64,
    pub color: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommitRotaAssignment {
    pub employee_id: i64,
    pub shift_id: Option<i64>,
    pub date_string: String,
    pub override_conflict: bool,
}

// ── shift allowance parameters ───────────────────────────────────────────────

const NIGHT_SHIFT_MASK: i64 = 0x3FC0003F;

fn calculate_shift_metrics(slot_mask: i64) -> (f64, f64) {
    let total_hours = slot_mask.count_ones() as f64;
    let night_hours = (slot_mask & NIGHT_SHIFT_MASK).count_ones() as f64;
    (total_hours, night_hours)
}

// ── overlap and rest gap validation ──────────────────────────────────────────

async fn get_daily_mask(db: &sqlx::PgPool, employee_id: i64, date_str: &str) -> i64 {
    sqlx::query_scalar::<_, Option<i64>>(
        "SELECT slot_mask FROM rota_assignments WHERE employee_id = $1 AND date_string = $2"
    )
    .bind(employee_id)
    .bind(date_str)
    .fetch_one(db)
    .await
    .unwrap_or(None)
    .unwrap_or(0)
}

fn check_rest_period_violation(mask_prev: i64, mask_curr: i64, mask_next: i64) -> bool {
    let timeline: u128 = (mask_prev as u128) 
        | ((mask_curr as u128) << 24) 
        | ((mask_next as u128) << 48);

    let mut last_active: Option<usize> = None;
    for i in 0..80 {
        let bit_active = (timeline & (1 << i)) != 0;
        if bit_active {
            if let Some(prev) = last_active {
                let gap = i - prev - 1;
                if gap > 0 && gap < 11 {
                    return true; // violation
                }
            }
            last_active = Some(i);
        }
    }
    false
}

// ── Endpoint Handlers ────────────────────────────────────────────────────────

pub async fn get_shift_templates(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ShiftTemplateDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_shift_clearance(&actor, security::SHIFT_VIEW_ROSTER, "SHIFT_VIEW_ROSTER")?;

    let rows = sqlx::query_as!(
        ShiftTemplateDto,
        "SELECT id, name, slot_mask, color FROM shift_templates ORDER BY name"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json(rows))
}

pub async fn define_shift_template(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<DefineShiftTemplate>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_shift_clearance(&actor, security::SHIFT_DEFINE_PATTERNS, "SHIFT_DEFINE_PATTERNS")?;

    // G2/G3 validations
    gates::check_len("name", &req.name, 50).map_err(blocked)?;
    gates::check_len("color", &req.color, 20).map_err(blocked)?;

    let name = gates::sanitize_text("name", &req.name).map_err(blocked)?;
    let color = gates::sanitize_text("color", &req.color).map_err(blocked)?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO shift_templates (name, slot_mask, color) VALUES ($1, $2, $3) RETURNING id"
    )
    .bind(name)
    .bind(req.slot_mask)
    .bind(color)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    let id_str = id.to_string();
    security::audit_append(&mut tx, Some(actor.employee_id), "shifts", "template.define", None, Some(&id_str))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Shift template defined successfully".to_string()))
}

pub async fn get_rota_assignments(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Query(params): axum::extract::Query<HashMap<String, String>>,
) -> Result<Json<Vec<RotaAssignmentDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_shift_clearance(&actor, security::SHIFT_VIEW_ROSTER, "SHIFT_VIEW_ROSTER")?;

    let start_date = params.get("start_date").ok_or_else(|| (StatusCode::BAD_REQUEST, "Missing start_date".to_string()))?;
    let end_date = params.get("end_date").ok_or_else(|| (StatusCode::BAD_REQUEST, "Missing end_date".to_string()))?;

    gates::check_len("start_date", start_date, 10).map_err(blocked)?;
    gates::check_len("end_date", end_date, 10).map_err(blocked)?;

    let rows = sqlx::query!(
        r#"
        SELECT r.id, r.employee_id, e.employee_code, e.full_name, r.shift_id, s.name as "shift_name?", r.date_string, r.slot_mask
        FROM rota_assignments r
        JOIN employees e ON r.employee_id = e.id
        LEFT JOIN shift_templates s ON r.shift_id = s.id
        WHERE r.date_string BETWEEN $1 AND $2
        ORDER BY r.date_string ASC, e.employee_code ASC
        "#,
        start_date,
        end_date
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| {
            let slot_mask = r.slot_mask;
            let (total_hours, night_hours) = calculate_shift_metrics(slot_mask);
            RotaAssignmentDto {
                id: r.id,
                employee_id: r.employee_id,
                employee_code: r.employee_code,
                full_name: r.full_name,
                shift_id: r.shift_id,
                shift_name: r.shift_name,
                date_string: r.date_string,
                slot_mask,
                total_hours,
                night_hours,
            }
        })
        .collect();

    Ok(Json(list))
}

pub async fn commit_rota_assignment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CommitRotaAssignment>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_shift_clearance(&actor, security::SHIFT_MODIFY_SCHEDULE, "SHIFT_MODIFY_SCHEDULE")?;

    gates::check_len("date_string", &req.date_string, 10).map_err(blocked)?;
    let date_string = gates::sanitize_text("date_string", &req.date_string).map_err(blocked)?;

    // Load proposed slot mask
    let proposed_mask = if let Some(s_id) = req.shift_id {
        sqlx::query_scalar::<_, i64>("SELECT slot_mask FROM shift_templates WHERE id = $1")
            .bind(s_id)
            .fetch_one(&state.db)
            .await
            .map_err(|_| blocked("Invalid shift template ID".to_string()))?
    } else {
        0
    };

    // Parse dates to query adjacent days D-1 and D+1
    let curr_date = NaiveDate::parse_from_str(&date_string, "%Y-%m-%d")
        .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid date format".to_string()))?;
    let prev_date = (curr_date - Duration::days(1)).format("%Y-%m-%d").to_string();
    let next_date = (curr_date + Duration::days(1)).format("%Y-%m-%d").to_string();

    let mask_prev = get_daily_mask(&state.db, req.employee_id, &prev_date).await;
    let mask_next = get_daily_mask(&state.db, req.employee_id, &next_date).await;

    // 1. Overlap Conflict Checks
    let overlap_prev = ((mask_prev >> 24) & proposed_mask) != 0;
    let overlap_next = ((proposed_mask >> 24) & mask_next) != 0;

    if overlap_prev || overlap_next {
        return Err(blocked("Blocked (overlap): Overlapping shift hours detected".to_string()));
    }

    // 2. Rest Period Violation Checks
    let rest_violation = check_rest_period_violation(mask_prev, proposed_mask, mask_next);
    if rest_violation && !req.override_conflict {
        return Err(blocked(
            "Blocked (policy): Scheduling violates the minimum 11-hour consecutive rest gap limit. Requires OVERRIDE_CONFLICT."
                .to_string(),
        ));
    }

    if rest_violation && req.override_conflict {
        // Enforce the override bitmask clearance
        security::require_shift_clearance(&actor, security::SHIFT_OVERRIDE_CONFLICT, "SHIFT_OVERRIDE_CONFLICT")?;
    }

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "INSERT INTO rota_assignments (employee_id, shift_id, date_string, slot_mask, override_conflict) \
         VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (employee_id, date_string) DO UPDATE SET \
            shift_id = excluded.shift_id, \
            slot_mask = excluded.slot_mask, \
            override_conflict = excluded.override_conflict, \
            updated_at = now()"
    )
    .bind(req.employee_id)
    .bind(req.shift_id)
    .bind(&date_string)
    .bind(proposed_mask)
    .bind(if req.override_conflict { 1 } else { 0 })
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    let shift_id_str = req.shift_id.map(|id| id.to_string());
    security::audit_append(&mut tx, Some(actor.employee_id), "shifts", "assignment.commit", None, shift_id_str.as_deref())
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Rota assignment committed successfully".to_string()))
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
