//! Module `ai_monitoring` — AI Usage Telemetry & Budget controls.
use crate::auth::{enforce_payroll, enforce_rbac, EssAccess, PayrollClearance, SessionState};
use crate::storage::Db;
use crate::core::Provider;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct TelemetryReq {
    pub model_name: String,
    pub token_input: i64,
    pub token_output: i64,
    pub context: String, // 'CLI', 'IDE', 'Automation'
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct SettingsReq {
    pub ai_float_enabled: bool,
    pub ai_float_opacity: f64,
    pub ai_tray_enabled: bool,
    pub ai_hover_details: bool,
    pub ai_alert_threshold: f64,
    pub ai_sound_enabled: bool,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct AllocateCreditsReq {
    pub employee_id: String,
    pub ai_budget_limit: f64,
    pub ai_model_tier: String,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct ResetTimerReq {
    pub employee_id: String,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct QuotaDto {
    pub ai_budget_limit: f64,
    pub budget_consumed: f64,
    pub budget_remaining: f64,
    pub ai_model_tier: String,
    pub session_start: Option<String>,
    pub session_end: Option<String>,
    pub session_budget_consumed: f64,
    pub ai_float_enabled: bool,
    pub ai_float_opacity: f64,
    pub ai_tray_enabled: bool,
    pub ai_hover_details: bool,
    pub ai_alert_threshold: f64,
    pub ai_sound_enabled: bool,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct TelemetryLogDto {
    pub id: String,
    pub employee_id: String,
    pub employee_name: Option<String>,
    pub model_name: String,
    pub token_input: i64,
    pub token_output: i64,
    pub cost: f64,
    pub context: String,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct ModelCostDto {
    pub model_name: String,
    pub total_cost: f64,
    pub total_invocations: i64,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct UserSpendDto {
    pub employee_id: String,
    pub employee_name: String,
    pub total_cost: f64,
    pub total_invocations: i64,
    pub budget_limit: f64,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct EnterpriseSummaryDto {
    pub total_spend: f64,
    pub total_tokens_input: i64,
    pub total_tokens_output: i64,
    pub active_sessions_count: i64,
    pub model_costs: Vec<ModelCostDto>,
    pub top_users: Vec<UserSpendDto>,
}

/// Helper to estimate cost based on model name and token sizes (mirrors server)
fn estimate_cost(model: &str, input: i64, output: i64) -> f64 {
    let (in_rate, out_rate) = match model.to_lowercase().as_str() {
        m if m.contains("gemini") => (0.0000025, 0.0000075),
        m if m.contains("claude") => (0.0000100, 0.0000500),
        _ => (0.0000050, 0.0000150), // default Cursor / generic rate
    };
    (input as f64 * in_rate) + (output as f64 * out_rate)
}

/// Records a local CLI or IDE token usage fact.
#[tauri::command]
pub fn log_cli_invocation_local(
    req: TelemetryReq,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<f64, String> {
    let actor = enforce_rbac(&session, EssAccess::READ_PROFILE)?;
    let cost = estimate_cost(&req.model_name, req.token_input, req.token_output);

    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
    let tx = conn.transaction().map_err(|e| format!("transaction error: {e}"))?;

    let now_str = chrono::Utc::now().to_rfc3339();

    // 1. Insert telemetry record
    tx.execute(
        "INSERT INTO ai_usage_telemetry (id, employee_id, model_name, token_input, token_output, cost, context, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            Uuid::new_v4().to_string(),
            actor.employee_id,
            req.model_name,
            req.token_input,
            req.token_output,
            cost,
            req.context,
            now_str
        ],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    // 2. Fetch or create active 5-hour session window
    let mut stmt = tx
        .prepare(
            "SELECT id, budget_consumed, session_end FROM ai_session_windows
             WHERE employee_id = ?1 AND is_active = 1 AND session_end > ?2
             LIMIT 1",
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let active_session = stmt
        .query_row(rusqlite::params![actor.employee_id, now_str], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, f64>(1)?,
                row.get::<_, String>(2)?,
            ))
        });

    match active_session {
        Ok((session_id, current_consumed, _)) => {
            tx.execute(
                "UPDATE ai_session_windows SET budget_consumed = ?1 WHERE id = ?2",
                rusqlite::params![current_consumed + cost, session_id],
            )
            .map_err(|e| format!("storage error: {e}"))?;
        }
        Err(_) => {
            // Mark all old sessions inactive
            tx.execute(
                "UPDATE ai_session_windows SET is_active = 0 WHERE employee_id = ?1",
                rusqlite::params![actor.employee_id],
            )
            .map_err(|e| format!("storage error: {e}"))?;

            // Create new 5-hour window
            let start = chrono::Utc::now();
            let end = start + chrono::Duration::hours(5);

            tx.execute(
                "INSERT INTO ai_session_windows (id, employee_id, session_start, session_end, budget_consumed, is_active)
                 VALUES (?1, ?2, ?3, ?4, ?5, 1)",
                rusqlite::params![
                    Uuid::new_v4().to_string(),
                    actor.employee_id,
                    start.to_rfc3339(),
                    end.to_rfc3339(),
                    cost
                ],
            )
            .map_err(|e| format!("storage error: {e}"))?;
        }
    }

    drop(stmt);
    tx.commit().map_err(|e| format!("commit error: {e}"))?;
    Ok(cost)
}

/// Retrieves budget limits, cumulative spend, active session timer progress, and preferences.
#[tauri::command]
pub fn get_local_quota_state(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<QuotaDto, String> {
    let actor = enforce_rbac(&session, EssAccess::READ_PROFILE)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // 1. Fetch budget limit and settings from employee profile
    let emp = conn
        .query_row(
            "SELECT ai_budget_limit, ai_model_tier, ai_float_enabled, ai_float_opacity,
                    ai_tray_enabled, ai_hover_details, ai_alert_threshold, ai_sound_enabled
             FROM employees WHERE id = ?1",
            rusqlite::params![actor.employee_id],
            |row| {
                Ok((
                    row.get::<_, f64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i32>(2)?,
                    row.get::<_, f64>(3)?,
                    row.get::<_, i32>(4)?,
                    row.get::<_, i32>(5)?,
                    row.get::<_, f64>(6)?,
                    row.get::<_, i32>(7)?,
                ))
            },
        )
        .map_err(|e| format!("storage error (employee): {e}"))?;

    // 2. Calculate total cost consumed
    let total_consumed: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(cost), 0.0) FROM ai_usage_telemetry WHERE employee_id = ?1",
            rusqlite::params![actor.employee_id],
            |row| row.get(0),
        )
        .unwrap_or(0.0);

    // 3. Fetch active session window details
    let now_str = chrono::Utc::now().to_rfc3339();
    let session_details = conn
        .query_row(
            "SELECT session_start, session_end, budget_consumed
             FROM ai_session_windows
             WHERE employee_id = ?1 AND is_active = 1 AND session_end > ?2
             LIMIT 1",
            rusqlite::params![actor.employee_id, now_str],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, f64>(2)?,
                ))
            },
        )
        .ok();

    let (sess_start, sess_end, sess_budget_consumed) = match session_details {
        Some((start, end, consumed)) => (Some(start), Some(end), consumed),
        None => (None, None, 0.0),
    };

    Ok(QuotaDto {
        ai_budget_limit: emp.0,
        budget_consumed: total_consumed,
        budget_remaining: (emp.0 - total_consumed).max(0.0),
        ai_model_tier: emp.1,
        session_start: sess_start,
        session_end: sess_end,
        session_budget_consumed: sess_budget_consumed,
        ai_float_enabled: emp.2 != 0,
        ai_float_opacity: emp.3,
        ai_tray_enabled: emp.4 != 0,
        ai_hover_details: emp.5 != 0,
        ai_alert_threshold: emp.6,
        ai_sound_enabled: emp.7 != 0,
    })
}

/// Saves local HUD preference settings and applies window opacity settings if possible.
#[tauri::command]
pub fn update_local_hud_settings(
    req: SettingsReq,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<String, String> {
    let actor = enforce_rbac(&session, EssAccess::READ_PROFILE)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    conn.execute(
        "UPDATE employees SET
            ai_float_enabled = ?1,
            ai_float_opacity = ?2,
            ai_tray_enabled = ?3,
            ai_hover_details = ?4,
            ai_alert_threshold = ?5,
            ai_sound_enabled = ?6
         WHERE id = ?7",
        rusqlite::params![
            if req.ai_float_enabled { 1 } else { 0 },
            req.ai_float_opacity,
            if req.ai_tray_enabled { 1 } else { 0 },
            if req.ai_hover_details { 1 } else { 0 },
            req.ai_alert_threshold,
            if req.ai_sound_enabled { 1 } else { 0 },
            actor.employee_id
        ],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    Ok("updated".to_string())
}

/// Admin allocate credits local
#[tauri::command]
pub fn allocate_local_credits(
    req: AllocateCreditsReq,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<String, String> {
    let _actor = enforce_payroll(&session, PayrollClearance::EXECUTE_PAY_RUN)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    conn.execute(
        "UPDATE employees SET ai_budget_limit = ?1, ai_model_tier = ?2 WHERE id = ?3",
        rusqlite::params![req.ai_budget_limit, req.ai_model_tier, req.employee_id],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    Ok("allocated".to_string())
}

/// Admin reset active timers local
#[tauri::command]
pub fn reset_local_timers(
    req: ResetTimerReq,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<String, String> {
    let _actor = enforce_payroll(&session, PayrollClearance::EXECUTE_PAY_RUN)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
    let tx = conn.transaction().map_err(|e| format!("transaction error: {e}"))?;

    // Mark previous active session window inactive
    tx.execute(
        "UPDATE ai_session_windows SET is_active = 0 WHERE employee_id = ?1",
        rusqlite::params![req.employee_id],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    // Create a new 5-hour session window with 0 budget consumed
    let start = chrono::Utc::now();
    let end = start + chrono::Duration::hours(5);

    tx.execute(
        "INSERT INTO ai_session_windows (id, employee_id, session_start, session_end, budget_consumed, is_active)
         VALUES (?1, ?2, ?3, ?4, 0.0, 1)",
        rusqlite::params![
            Uuid::new_v4().to_string(),
            req.employee_id,
            start.to_rfc3339(),
            end.to_rfc3339()
        ],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    tx.commit().map_err(|e| format!("commit error: {e}"))?;
    Ok("reset".to_string())
}

#[tauri::command]
pub fn get_local_telemetry_history(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<TelemetryLogDto>, String> {
    let actor = enforce_rbac(&session, EssAccess::READ_PROFILE)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let mut stmt = conn
        .prepare(
            "SELECT t.id, t.employee_id, e.full_name as employee_name, t.model_name,
                    t.token_input, t.token_output, t.cost, t.context, t.created_at
             FROM ai_usage_telemetry t
             JOIN employees e ON t.employee_id = e.id
             WHERE t.employee_id = ?1
             ORDER BY t.created_at DESC",
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let rows = stmt
        .query_map(rusqlite::params![actor.employee_id], |row| {
            Ok(TelemetryLogDto {
                id: row.get(0)?,
                employee_id: row.get(1)?,
                employee_name: Some(row.get(2)?),
                model_name: row.get(3)?,
                token_input: row.get(4)?,
                token_output: row.get(5)?,
                cost: row.get(6)?,
                context: row.get(7)?,
                created_at: row.get(8)?,
            })
        })
        .map_err(|e| format!("query map error: {e}"))?;

    let mut logs = Vec::new();
    for r in rows {
        logs.push(r.map_err(|e| format!("row extract error: {e}"))?);
    }
    Ok(logs)
}

#[tauri::command]
pub fn get_local_enterprise_logs(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<TelemetryLogDto>, String> {
    let _actor = enforce_payroll(&session, PayrollClearance::REVIZE_CONFIG)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let mut stmt = conn
        .prepare(
            "SELECT t.id, t.employee_id, e.full_name as employee_name, t.model_name,
                    t.token_input, t.token_output, t.cost, t.context, t.created_at
             FROM ai_usage_telemetry t
             JOIN employees e ON t.employee_id = e.id
             ORDER BY t.created_at DESC",
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let rows = stmt
        .query_map([], |row| {
            Ok(TelemetryLogDto {
                id: row.get(0)?,
                employee_id: row.get(1)?,
                employee_name: Some(row.get(2)?),
                model_name: row.get(3)?,
                token_input: row.get(4)?,
                token_output: row.get(5)?,
                cost: row.get(6)?,
                context: row.get(7)?,
                created_at: row.get(8)?,
            })
        })
        .map_err(|e| format!("query map error: {e}"))?;

    let mut logs = Vec::new();
    for r in rows {
        logs.push(r.map_err(|e| format!("row extract error: {e}"))?);
    }
    Ok(logs)
}

#[tauri::command]
pub fn get_local_enterprise_summary(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<EnterpriseSummaryDto, String> {
    let _actor = enforce_payroll(&session, PayrollClearance::REVIZE_CONFIG)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let total_spend: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(cost), 0.0) FROM ai_usage_telemetry",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0.0);

    let total_tokens_input: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(token_input), 0) FROM ai_usage_telemetry",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let total_tokens_output: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(token_output), 0) FROM ai_usage_telemetry",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let now_str = chrono::Utc::now().to_rfc3339();
    let active_sessions_count: i64 = conn
        .query_row(
            "SELECT COUNT(DISTINCT employee_id) FROM ai_session_windows WHERE is_active = 1 AND session_end > ?1",
            rusqlite::params![now_str],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let mut stmt_models = conn
        .prepare(
            "SELECT model_name, COALESCE(SUM(cost), 0.0), COUNT(*)
             FROM ai_usage_telemetry
             GROUP BY model_name
             ORDER BY COALESCE(SUM(cost), 0.0) DESC",
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let model_rows = stmt_models
        .query_map([], |row| {
            Ok(ModelCostDto {
                model_name: row.get(0)?,
                total_cost: row.get(1)?,
                total_invocations: row.get(2)?,
            })
        })
        .map_err(|e| format!("query map error: {e}"))?;

    let mut model_costs = Vec::new();
    for mr in model_rows {
        model_costs.push(mr.map_err(|e| format!("row extract error: {e}"))?);
    }

    let mut stmt_users = conn
        .prepare(
            "SELECT e.id, e.full_name, COALESCE(SUM(t.cost), 0.0), COUNT(t.id), e.ai_budget_limit
             FROM employees e
             LEFT JOIN ai_usage_telemetry t ON e.id = t.employee_id
             GROUP BY e.id, e.full_name, e.ai_budget_limit
             ORDER BY COALESCE(SUM(t.cost), 0.0) DESC
             LIMIT 15",
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let user_rows = stmt_users
        .query_map([], |row| {
            Ok(UserSpendDto {
                employee_id: row.get(0)?,
                employee_name: row.get(1)?,
                total_cost: row.get(2)?,
                total_invocations: row.get(3)?,
                budget_limit: row.get(4)?,
            })
        })
        .map_err(|e| format!("query map error: {e}"))?;

    let mut top_users = Vec::new();
    for ur in user_rows {
        top_users.push(ur.map_err(|e| format!("row extract error: {e}"))?);
    }

    Ok(EnterpriseSummaryDto {
        total_spend,
        total_tokens_input,
        total_tokens_output,
        active_sessions_count,
        model_costs,
        top_users,
    })
}

/// Live usage fetch from the provider's appropriate source (Auto mode walks
/// Admin API → Web → OAuth → CLI per provider). Returns `None` for providers
/// without an API integration yet (gemini, cursor) — those rely solely on the
/// env/config/cookie heuristics in `verify_session_integrity_impl`.
async fn fetch_live_provider_usage(
    provider_key: &str,
) -> Option<Result<crate::core::ProviderFetchResult, crate::core::ProviderError>> {
    if !provider_has_live_api(provider_key) {
        return None;
    }
    let ctx = crate::core::FetchContext {
        source_mode: crate::core::SourceMode::Auto,
        api_key: None,
        manual_cookie_header: None,
    };
    match provider_key {
        "claude" => Some(
            crate::modules::providers::claude::ClaudeProvider::new()
                .fetch_usage(&ctx)
                .await,
        ),
        "copilot" => Some(
            crate::modules::providers::copilot::CopilotProvider::new()
                .fetch_usage(&ctx)
                .await,
        ),
        "codex" => Some(
            crate::modules::providers::codex::CodexProvider::new()
                .fetch_usage(&ctx)
                .await,
        ),
        "antigravity" => Some(
            crate::modules::providers::antigravity::AntigravityProvider::new()
                .fetch_usage(&ctx)
                .await,
        ),
        _ => None,
    }
}

/// Providers with a real usage API behind `fetch_live_provider_usage`.
fn provider_has_live_api(provider_key: &str) -> bool {
    matches!(provider_key, "claude" | "copilot" | "codex" | "antigravity")
}

#[tauri::command]
pub async fn verify_session_integrity(
    provider: String,
    db: State<'_, Db>,
    session: State<'_, SessionState>,
) -> Result<bool, String> {
    let actor = enforce_rbac(&session, EssAccess::READ_PROFILE)?;

    let provider_key = crate::modules::providers::archive::canonical_provider_key(&provider);

    // 1. Live fetch from the provider's own source. None = no API integration.
    let live_result = match provider_key {
        Some(key) => fetch_live_provider_usage(key).await,
        None => None,
    };

    // 2. Liveness verdict: a successful live fetch is proof; otherwise fall back
    //    to the local heuristics (env keys, config files, browser cookies).
    let session_active = match &live_result {
        Some(Ok(_)) => true,
        _ => verify_session_integrity_impl(&provider).unwrap_or(false),
    };

    if session_active {
        if let Ok(conn) = db.conn.lock() {
            // 3. Data resolution: live result refreshes the archive; a failed live
            //    fetch is answered from the archived last-known-good snapshot.
            let fetched_result: Option<crate::core::ProviderFetchResult> =
                match (provider_key, live_result) {
                    (Some(key), Some(live)) => {
                        crate::modules::providers::archive::resolve_with_archive(
                            &conn,
                            actor.employee_id,
                            key,
                            live,
                        )
                    }
                    _ => None,
                };
            if let Some(ref res) = fetched_result {
                if let Some(plan) = &res.usage.login_method {
                    let _ = conn.execute(
                        "UPDATE employees SET ai_model_tier = ?1 WHERE id = ?2",
                        rusqlite::params![plan.to_lowercase(), actor.employee_id],
                    );
                }
                if let Some(cost) = &res.cost {
                    let _ = conn.execute(
                        "UPDATE employees SET ai_budget_limit = ?1 WHERE id = ?2",
                        rusqlite::params![cost.balance, actor.employee_id],
                    );
                }
            }

            let now_str = chrono::Utc::now().to_rfc3339();
            let active_session_id: Option<String> = conn.query_row(
                "SELECT id FROM ai_session_windows WHERE employee_id = ?1 AND is_active = 1 AND session_end > ?2 LIMIT 1",
                rusqlite::params![actor.employee_id, now_str],
                |r| r.get(0)
            ).ok();

            if let Some(sess_id) = active_session_id {
                if let Some(ref res) = fetched_result {
                    let used_percent = res.usage.primary.used_percent;
                    let limit: f64 = conn.query_row(
                        "SELECT ai_budget_limit FROM employees WHERE id = ?1",
                        rusqlite::params![actor.employee_id],
                        |r| r.get(0)
                    ).unwrap_or(50.0);
                    let estimated_consumed = limit * (used_percent / 100.0);
                    let _ = conn.execute(
                        "UPDATE ai_session_windows SET budget_consumed = ?1 WHERE id = ?2",
                        rusqlite::params![estimated_consumed, sess_id],
                    );
                }
            } else {
                let mut estimated_consumed = 0.0;
                if let Some(ref res) = fetched_result {
                    let used_percent = res.usage.primary.used_percent;
                    let limit: f64 = conn.query_row(
                        "SELECT ai_budget_limit FROM employees WHERE id = ?1",
                        rusqlite::params![actor.employee_id],
                        |r| r.get(0)
                    ).unwrap_or(50.0);
                    estimated_consumed = limit * (used_percent / 100.0);
                }

                let start = chrono::Utc::now();
                let end = start + chrono::Duration::hours(5);
                let _ = conn.execute(
                    "INSERT INTO ai_session_windows (id, employee_id, session_start, session_end, budget_consumed, is_active)
                     VALUES (?1, ?2, ?3, ?4, ?5, 1)",
                    rusqlite::params![
                        uuid::Uuid::new_v4().to_string(),
                        actor.employee_id,
                        start.to_rfc3339(),
                        end.to_rfc3339(),
                        estimated_consumed
                    ],
                );
            }
        }
    }

    Ok(session_active)
}

/// Standalone terminal interface bridge (alias for log_cli_invocation_local)
#[tauri::command]
pub fn log_cli_invocation(
    req: TelemetryReq,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<f64, String> {
    log_cli_invocation_local(req, db, session)
}

fn verify_session_integrity_impl(provider: &str) -> Result<bool, String> {
    let provider_lower = provider.to_lowercase();

    // Check Antigravity process presence
    if provider_lower == "antigravity" {
        #[cfg(target_os = "windows")]
        {
            use std::process::Command;
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;

            let mut cmd = Command::new("powershell.exe");
            cmd.args([
                "-ExecutionPolicy", "Bypass",
                "-Command",
                "Get-CimInstance Win32_Process | Where-Object { $_.Name -like '*language_server_windows*' }"
            ]);
            cmd.creation_flags(CREATE_NO_WINDOW);

            if let Ok(output) = cmd.output() {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    if stdout.contains("language_server_windows") {
                        return Ok(true);
                    }
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let mut cmd = std::process::Command::new("pgrep");
            cmd.arg("-f").arg("language_server");
            if let Ok(output) = cmd.output() {
                if output.status.success() {
                    return Ok(true);
                }
            }
        }
        return Ok(false);
    }

    // Fast path 1: Check environment variables
    if provider_lower == "claude" {
        if std::env::var("ANTHROPIC_API_KEY").is_ok() || std::env::var("CLAUDE_API_KEY").is_ok() {
            return Ok(true);
        }
    } else if provider_lower == "gemini" {
        if std::env::var("GEMINI_API_KEY").is_ok() || std::env::var("GOOGLE_API_KEY").is_ok() {
            return Ok(true);
        }
    } else if provider_lower == "codex" || provider_lower == "openai" {
        if std::env::var("OPENAI_API_KEY").is_ok() {
            return Ok(true);
        }
    }

    // Fast path 2: Check local configuration files
    if provider_lower == "claude" {
        if let Ok(user_profile) = std::env::var("USERPROFILE") {
            let cred_path = std::path::PathBuf::from(user_profile).join(".claude").join(".credentials.json");
            if cred_path.exists() {
                if let Ok(content) = std::fs::read_to_string(cred_path) {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                        if json.get("token").is_some() || json.get("oauthToken").is_some() || json.get("sessionKey").is_some() {
                            return Ok(true);
                        }
                    }
                }
            }
        }
    } else if provider_lower == "copilot" {
        if let Ok(app_data) = std::env::var("APPDATA") {
            let copilot_path = std::path::PathBuf::from(app_data).join("github-copilot").join("hosts.json");
            if copilot_path.exists() {
                if let Ok(content) = std::fs::read_to_string(copilot_path) {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                        if let Some(obj) = json.as_object() {
                            for (_host, details) in obj {
                                if details.get("oauth_token").is_some() {
                                    return Ok(true);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Fallback: Check Chrome and Edge cookies via get_cookie_header
    let Some(domain) = provider_cookie_domain(&provider_lower) else {
        return Ok(false);
    };

    match crate::browser::cookies::get_cookie_header(domain) {
        Ok(cookies) => Ok(!cookies.is_empty()),
        Err(e) => {
            tracing::warn!("Failed to check cookies for {}: {}", provider, e);
            Ok(false)
        }
    }
}

/// Browser cookie domain each provider's session heuristic inspects — the
/// "appropriate source" for liveness when no usage API answers. Unknown
/// providers map to nothing and are reported inactive.
fn provider_cookie_domain(provider_lower: &str) -> Option<&'static str> {
    match provider_lower {
        "claude" => Some("claude.ai"),
        "gemini" => Some("google.com"),
        "cursor" => Some("cursor"),
        "copilot" => Some("github.com"),
        "codex" | "openai" => Some("openai.com"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every provider the HUD exposes must route its liveness check to its own
    /// source — never to another provider's domain (Gate: appropriate-source).
    #[test]
    fn every_provider_routes_to_its_own_cookie_domain() {
        assert_eq!(provider_cookie_domain("claude"), Some("claude.ai"));
        assert_eq!(provider_cookie_domain("gemini"), Some("google.com"));
        assert_eq!(provider_cookie_domain("cursor"), Some("cursor"));
        assert_eq!(provider_cookie_domain("copilot"), Some("github.com"));
        assert_eq!(provider_cookie_domain("codex"), Some("openai.com"));
        assert_eq!(provider_cookie_domain("openai"), Some("openai.com"));
        // Antigravity is process-probed, not cookie-probed; unknowns get nothing.
        assert_eq!(provider_cookie_domain("antigravity"), None);
        assert_eq!(provider_cookie_domain("notaprovider"), None);
    }

    /// The four API-integrated providers fetch live usage; gemini and cursor
    /// intentionally have no live API yet and rely on heuristics + archive.
    #[test]
    fn live_api_dispatch_covers_exactly_the_integrated_providers() {
        for key in ["claude", "copilot", "codex", "antigravity"] {
            assert!(provider_has_live_api(key), "{key} must have a live API path");
        }
        for key in ["gemini", "cursor", "notaprovider"] {
            assert!(!provider_has_live_api(key), "{key} must not claim a live API");
        }
    }

    /// Every alias accepted from the UI/transport resolves to an archive slot,
    /// so a fetch failure for any provider can be answered from the archive.
    #[test]
    fn every_ui_provider_alias_has_an_archive_slot() {
        for alias in ["claude", "gemini", "cursor", "copilot", "codex", "openai", "antigravity"] {
            assert!(
                crate::modules::providers::archive::canonical_provider_key(alias).is_some(),
                "{alias} must map to an archive key"
            );
        }
    }

    /// Cost telemetry must price each model family on its own rate card
    /// (USD per token: gemini 2.5/7.5 per M, claude 10/50 per M, default 5/15 per M).
    #[test]
    fn cost_estimates_match_provider_rate_cards() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;

        assert!(close(estimate_cost("gemini-1.5-pro", 100_000, 20_000), 0.40));
        assert!(close(estimate_cost("gemini-1.5-flash", 100_000, 20_000), 0.40));
        assert!(close(estimate_cost("claude-code", 100_000, 20_000), 2.00));
        assert!(close(estimate_cost("openai-codex", 100_000, 20_000), 0.80));
        assert!(close(estimate_cost("cursor-copilot", 100_000, 20_000), 0.80));
        assert!(close(estimate_cost("github-copilot", 100_000, 20_000), 0.80));
        assert!(close(estimate_cost("antigravity", 100_000, 20_000), 0.80));
        // Case-insensitive model matching.
        assert!(close(estimate_cost("CLAUDE-CODE", 100_000, 20_000), 2.00));
        // Zero tokens must cost exactly nothing.
        assert!(close(estimate_cost("gemini-1.5-pro", 0, 0), 0.0));
    }
}

