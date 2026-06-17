use crate::security::{authenticate, require_payroll_clearance};
use crate::AppState;
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::{Deserialize, Serialize};

type ApiError = (StatusCode, String);

#[derive(Deserialize)]
pub struct TelemetryReq {
    pub model_name: String,
    pub token_input: i64,
    pub token_output: i64,
    pub context: String, // 'CLI', 'IDE', 'Automation'
}

#[derive(Deserialize)]
pub struct SettingsReq {
    pub ai_float_enabled: bool,
    pub ai_float_opacity: f64,
    pub ai_tray_enabled: bool,
    pub ai_hover_details: bool,
    pub ai_alert_threshold: f64,
    pub ai_sound_enabled: bool,
}

#[derive(Deserialize)]
pub struct AllocateCreditsReq {
    pub employee_id: i64,
    pub ai_budget_limit: f64,
    pub ai_model_tier: String,
}

#[derive(Deserialize)]
pub struct ResetTimerReq {
    pub employee_id: i64,
}

#[derive(Serialize)]
pub struct QuotaDto {
    pub ai_budget_limit: f64,
    pub budget_consumed: f64,
    pub budget_remaining: f64,
    pub ai_model_tier: String,
    pub session_start: Option<chrono::DateTime<chrono::Utc>>,
    pub session_end: Option<chrono::DateTime<chrono::Utc>>,
    pub session_budget_consumed: f64,
    pub ai_float_enabled: bool,
    pub ai_float_opacity: f64,
    pub ai_tray_enabled: bool,
    pub ai_hover_details: bool,
    pub ai_alert_threshold: f64,
    pub ai_sound_enabled: bool,
}

/// Helper to estimate cost based on model name and token sizes
fn estimate_cost(model: &str, input: i64, output: i64) -> f64 {
    let (in_rate, out_rate) = match model.to_lowercase().as_str() {
        m if m.contains("gemini") => (0.0000025, 0.0000075),
        m if m.contains("claude") => (0.0000100, 0.0000500),
        _ => (0.0000050, 0.0000150), // default Cursor / generic rate
    };
    (input as f64 * in_rate) + (output as f64 * out_rate)
}

/// POST /api/v1/ai-monitoring/telemetry
/// Logs token usage, computes costs, and locks them into database session telemetry.
pub async fn log_telemetry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<TelemetryReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    let cost = estimate_cost(&req.model_name, req.token_input, req.token_output);

    let mut tx = state.db.begin().await.map_err(internal)?;

    // 1. Insert telemetry record
    sqlx::query!(
        "INSERT INTO ai_usage_telemetry (employee_id, model_name, token_input, token_output, cost, context, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, now())",
        actor.employee_id,
        req.model_name,
        req.token_input,
        req.token_output,
        cost as f64,
        req.context
    )
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    // 2. Fetch or create active 5-hour session window
    let session = sqlx::query!(
        r#"SELECT id, budget_consumed::FLOAT8 as budget_consumed, session_end
           FROM ai_session_windows
           WHERE employee_id = $1 AND is_active = 1 AND session_end > now()
           LIMIT 1"#,
        actor.employee_id
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal)?;

    if let Some(s) = session {
        sqlx::query!(
            "UPDATE ai_session_windows SET budget_consumed = budget_consumed + $1 WHERE id = $2",
            cost as f64,
            s.id
        )
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    } else {
        // Mark old sessions inactive
        sqlx::query!(
            "UPDATE ai_session_windows SET is_active = 0 WHERE employee_id = $1",
            actor.employee_id
        )
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

        // Create new 5-hour session window
        let now = chrono::Utc::now();
        let end = now + chrono::Duration::hours(5);
        sqlx::query!(
            "INSERT INTO ai_session_windows (employee_id, session_start, session_end, budget_consumed, is_active)
             VALUES ($1, $2, $3, $4, 1)",
            actor.employee_id,
            now,
            end,
            cost as f64
        )
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    }

    tx.commit().await.map_err(internal)?;

    Ok(Json(serde_json::json!({ "status": "logged", "cost": cost })))
}

/// GET /api/v1/ai-monitoring/quota
/// Retrieves budget limits, cumulative spend, active session timer progress, and preferences.
pub async fn get_quota(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<QuotaDto>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;

    // Fetch budget limit and settings from employee profile
    let emp = sqlx::query!(
        r#"SELECT ai_budget_limit::FLOAT8 as ai_budget_limit, ai_model_tier,
                  ai_float_enabled, ai_float_opacity::FLOAT8 as ai_float_opacity,
                  ai_tray_enabled, ai_hover_details,
                  ai_alert_threshold::FLOAT8 as ai_alert_threshold, ai_sound_enabled
           FROM employees WHERE id = $1"#,
        actor.employee_id
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;

    // Calculate total cost consumed
    let total_consumed = sqlx::query_scalar!(
        r#"SELECT COALESCE(SUM(cost), 0.0)::FLOAT8 FROM ai_usage_telemetry WHERE employee_id = $1"#,
        actor.employee_id
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?
    .unwrap_or(0.0);

    // Fetch active session window details
    let session = sqlx::query!(
        r#"SELECT session_start, session_end, budget_consumed::FLOAT8 as budget_consumed
           FROM ai_session_windows
           WHERE employee_id = $1 AND is_active = 1 AND session_end > now()
           LIMIT 1"#,
        actor.employee_id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?;

    let (start, end, sess_consumed) = match session {
        Some(s) => (Some(s.session_start), Some(s.session_end), s.budget_consumed.unwrap_or(0.0)),
        None => (None, None, 0.0),
    };

    let limit = emp.ai_budget_limit.unwrap_or(50.0);

    Ok(Json(QuotaDto {
        ai_budget_limit: limit,
        budget_consumed: total_consumed,
        budget_remaining: (limit - total_consumed).max(0.0),
        ai_model_tier: emp.ai_model_tier,
        session_start: start,
        session_end: end,
        session_budget_consumed: sess_consumed,
        ai_float_enabled: emp.ai_float_enabled != 0,
        ai_float_opacity: emp.ai_float_opacity.unwrap_or(0.85),
        ai_tray_enabled: emp.ai_tray_enabled != 0,
        ai_hover_details: emp.ai_hover_details != 0,
        ai_alert_threshold: emp.ai_alert_threshold.unwrap_or(5.0),
        ai_sound_enabled: emp.ai_sound_enabled != 0,
    }))
}

/// POST /api/v1/ai-monitoring/settings
/// Saves float HUD opacity and preferences.
pub async fn update_hud_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SettingsReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;

    sqlx::query!(
        "UPDATE employees SET
            ai_float_enabled = $1,
            ai_float_opacity = $2,
            ai_tray_enabled = $3,
            ai_hover_details = $4,
            ai_alert_threshold = $5,
            ai_sound_enabled = $6
         WHERE id = $7",
        if req.ai_float_enabled { 1 } else { 0 },
        req.ai_float_opacity as f64,
        if req.ai_tray_enabled { 1 } else { 0 },
        if req.ai_hover_details { 1 } else { 0 },
        req.ai_alert_threshold as f64,
        if req.ai_sound_enabled { 1 } else { 0 },
        actor.employee_id
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json(serde_json::json!({ "status": "updated" })))
}

/// POST /api/v1/ai-monitoring/allocate
/// Allocates computing budgets (admin only, requires PAYROLL_EXECUTE_PAY_RUN parity).
pub async fn allocate_credits(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<AllocateCreditsReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, crate::security::PAYROLL_EXECUTE_PAY_RUN, "ALLOCATE_CREDIT")?;

    sqlx::query!(
        "UPDATE employees SET ai_budget_limit = $1, ai_model_tier = $2 WHERE id = $3",
        req.ai_budget_limit as f64,
        req.ai_model_tier,
        req.employee_id
    )
    .execute(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json(serde_json::json!({ "status": "allocated" })))
}

/// POST /api/v1/ai-monitoring/reset
/// Resets active 5-hour session timer for a specific subordinate (requires PAYROLL_EXECUTE_PAY_RUN).
pub async fn reset_timers(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ResetTimerReq>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, crate::security::PAYROLL_EXECUTE_PAY_RUN, "RESET_TIMERS")?;

    // Create a new 5-hour window, resetting/cancelling any previous active ones.
    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query!(
        "UPDATE ai_session_windows SET is_active = 0 WHERE employee_id = $1",
        req.employee_id
    )
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    let now = chrono::Utc::now();
    let end = now + chrono::Duration::hours(5);

    sqlx::query!(
        "INSERT INTO ai_session_windows (employee_id, session_start, session_end, budget_consumed, is_active)
         VALUES ($1, $2, $3, 0.0, 1)",
        req.employee_id,
        now,
        end
    )
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(serde_json::json!({ "status": "reset" })))
}

fn internal<E: std::fmt::Display>(e: E) -> ApiError {
    (StatusCode::INTERNAL_SERVER_ERROR, format!("ai-monitoring error: {e}"))
}

#[derive(Serialize, Deserialize)]
pub struct TelemetryLogDto {
    pub id: i64,
    pub employee_id: i64,
    pub employee_name: Option<String>,
    pub model_name: String,
    pub token_input: i64,
    pub token_output: i64,
    pub cost: f64,
    pub context: String,
    pub created_at: String,
}

#[derive(Serialize, Deserialize)]
pub struct ModelCostDto {
    pub model_name: String,
    pub total_cost: f64,
    pub total_invocations: i64,
}

#[derive(Serialize, Deserialize)]
pub struct UserSpendDto {
    pub employee_id: i64,
    pub employee_name: String,
    pub total_cost: f64,
    pub total_invocations: i64,
    pub budget_limit: f64,
}

#[derive(Serialize, Deserialize)]
pub struct EnterpriseSummaryDto {
    pub total_spend: f64,
    pub total_tokens_input: i64,
    pub total_tokens_output: i64,
    pub active_sessions_count: i64,
    pub model_costs: Vec<ModelCostDto>,
    pub top_users: Vec<UserSpendDto>,
}

/// GET /api/v1/ai-monitoring/my-history
/// Returns the current caller's personal telemetry history logs.
pub async fn get_my_history(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<TelemetryLogDto>>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;

    let rows = sqlx::query!(
        r#"SELECT t.id, t.employee_id, e.full_name as employee_name, t.model_name,
                  t.token_input, t.token_output, t.cost::FLOAT8 as cost, t.context, t.created_at
           FROM ai_usage_telemetry t
           JOIN employees e ON t.employee_id = e.id
           WHERE t.employee_id = $1
           ORDER BY t.created_at DESC"#,
        actor.employee_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let logs = rows
        .into_iter()
        .map(|r| TelemetryLogDto {
            id: r.id,
            employee_id: r.employee_id,
            employee_name: Some(r.employee_name),
            model_name: r.model_name,
            token_input: r.token_input,
            token_output: r.token_output,
            cost: r.cost.unwrap_or(0.0),
            context: r.context,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(logs))
}

/// GET /api/v1/ai-monitoring/enterprise/logs
/// Returns global telemetry logs across all employees (HR/admin only).
pub async fn get_enterprise_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<TelemetryLogDto>>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, crate::security::PAYROLL_REVIZE_CONFIG, "AUDIT_ENTERPRISE")?;

    let rows = sqlx::query!(
        r#"SELECT t.id, t.employee_id, e.full_name as employee_name, t.model_name,
                  t.token_input, t.token_output, t.cost::FLOAT8 as cost, t.context, t.created_at
           FROM ai_usage_telemetry t
           JOIN employees e ON t.employee_id = e.id
           ORDER BY t.created_at DESC"#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let logs = rows
        .into_iter()
        .map(|r| TelemetryLogDto {
            id: r.id,
            employee_id: r.employee_id,
            employee_name: Some(r.employee_name),
            model_name: r.model_name,
            token_input: r.token_input,
            token_output: r.token_output,
            cost: r.cost.unwrap_or(0.0),
            context: r.context,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(logs))
}

/// GET /api/v1/ai-monitoring/enterprise/summary
/// Returns enterprise cost aggregates, model splits, and top developer spending charts (HR/admin only).
pub async fn get_enterprise_summary(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<EnterpriseSummaryDto>, ApiError> {
    let actor = authenticate(&state.db, &headers).await?;
    require_payroll_clearance(&actor, crate::security::PAYROLL_REVIZE_CONFIG, "AUDIT_ENTERPRISE")?;

    let total_spend = sqlx::query_scalar!(
        r#"SELECT COALESCE(SUM(cost), 0.0)::FLOAT8 FROM ai_usage_telemetry"#
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?
    .unwrap_or(0.0);

    let total_tokens_input = sqlx::query_scalar!(
        r#"SELECT COALESCE(SUM(token_input), 0)::BIGINT FROM ai_usage_telemetry"#
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?
    .unwrap_or(0);

    let total_tokens_output = sqlx::query_scalar!(
        r#"SELECT COALESCE(SUM(token_output), 0)::BIGINT FROM ai_usage_telemetry"#
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?
    .unwrap_or(0);

    let active_sessions_count = sqlx::query_scalar!(
        r#"SELECT COUNT(DISTINCT employee_id)::BIGINT FROM ai_session_windows WHERE is_active = 1 AND session_end > now()"#
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)?
    .unwrap_or(0);

    let model_cost_rows = sqlx::query!(
        r#"SELECT model_name,
                  COALESCE(SUM(cost), 0.0)::FLOAT8 as total_cost,
                  COUNT(*)::BIGINT as total_invocations
           FROM ai_usage_telemetry
           GROUP BY model_name
           ORDER BY total_cost DESC"#
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let model_costs = model_cost_rows
        .into_iter()
        .map(|r| ModelCostDto {
            model_name: r.model_name,
            total_cost: r.total_cost.unwrap_or(0.0),
            total_invocations: r.total_invocations.unwrap_or(0),
        })
        .collect();

    let user_spend_rows = sqlx::query!(
        r#"SELECT e.id,
                  e.full_name as employee_name,
                  COALESCE(SUM(t.cost), 0.0)::FLOAT8 as total_cost,
                  COUNT(t.id)::BIGINT as total_invocations,
                  e.ai_budget_limit::FLOAT8 as budget_limit
           FROM employees e
           LEFT JOIN ai_usage_telemetry t ON e.id = t.employee_id
           GROUP BY e.id, e.full_name, e.ai_budget_limit
           ORDER BY total_cost DESC
           LIMIT 15"#
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let top_users = user_spend_rows
        .into_iter()
        .map(|r| UserSpendDto {
            employee_id: r.id,
            employee_name: r.employee_name,
            total_cost: r.total_cost.unwrap_or(0.0),
            total_invocations: r.total_invocations.unwrap_or(0),
            budget_limit: r.budget_limit.unwrap_or(50.0),
        })
        .collect();

    Ok(Json(EnterpriseSummaryDto {
        total_spend,
        total_tokens_input,
        total_tokens_output,
        active_sessions_count,
        model_costs,
        top_users,
    }))
}

