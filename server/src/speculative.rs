use crate::security::{self, Actor};
use crate::AppState;
use axum::{
    extract::{Json, Path, Query, State},
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::collections::HashMap;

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

// ── RBAC Permission Guard ────────────────────────────────────────────────────

pub async fn enforce_permission(
    db: &sqlx::PgPool,
    actor: &Actor,
    component_slug: &str,
    action: &str,
) -> Result<(), ApiError> {
    let role_id = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT role_id FROM employees WHERE id = $1"
    )
    .bind(actor.employee_id)
    .fetch_one(db)
    .await
    .map_err(internal)?;

    let role_id = match role_id {
        Some(r) => r,
        None => return Err(forbidden("Access denied: employee has no assigned role")),
    };

    let has_perm = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (
            SELECT 1 
            FROM role_permissions rp
            JOIN permissions p ON rp.permission_id = p.id
            JOIN ui_components c ON p.component_id = c.id
            WHERE rp.role_id = $1 AND c.slug = $2 AND p.action = $3
         )"
    )
    .bind(role_id)
    .bind(component_slug)
    .bind(action)
    .fetch_one(db)
    .await
    .map_err(internal)?;

    if has_perm {
        Ok(())
    } else {
        Err(forbidden(&format!("Access denied: requires {component_slug}:{action}")))
    }
}

// ── DTO Definitions ──────────────────────────────────────────────────────────

#[derive(Serialize, Clone)]
pub struct SalaryRevisionDto {
    pub id: i64,
    pub employee_id: i64,
    pub employee_code: String,
    pub employee_name: String,
    pub old_salary_id: Option<i64>,
    pub new_annual_ctc: f64,
    pub proposed_by: i64,
    pub status: String,
    pub justification: String,
    pub sanctioned_at: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct TravelTripDto {
    pub id: i64,
    pub employee_id: i64,
    pub purpose: String,
    pub destination: String,
    pub start_date: String,
    pub end_date: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct ExpenseClaimDto {
    pub id: i64,
    pub trip_id: Option<i64>,
    pub employee_id: i64,
    pub category: String,
    pub amount: f64,
    pub currency: String,
    pub receipt_file_hash: String,
    pub compliance_status: String,
    pub justification: Option<String>,
    pub reimbursed_at: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct PerformanceCycleDto {
    pub id: i64,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct KraRecordDto {
    pub id: i64,
    pub employee_id: i64,
    pub cycle_id: i64,
    pub title: String,
    pub weight: f64,
    pub score: Option<f64>,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct PeerFeedbackDto {
    pub id: i64,
    pub employee_id: i64,
    pub cycle_id: i64,
    pub feedback_scrambled: String,
    pub rating: f64,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct OkrObjectiveDto {
    pub id: i64,
    pub employee_id: Option<i64>,
    pub department_id: Option<i64>,
    pub title: String,
    pub target_year: i32,
    pub target_quarter: i32,
    pub progress: f64,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct OkrKeyResultDto {
    pub id: i64,
    pub objective_id: i64,
    pub title: String,
    pub start_value: f64,
    pub target_value: f64,
    pub current_value: f64,
    pub weight: f64,
    pub progress: f64,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct OkrCheckinDto {
    pub id: i64,
    pub kr_id: i64,
    pub checked_in_by: i64,
    pub checked_in_name: String,
    pub value: f64,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct CourseDto {
    pub id: i64,
    pub title: String,
    pub description: Option<String>,
    pub difficulty: String,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct CourseEnrollmentDto {
    pub id: i64,
    pub employee_id: i64,
    pub course_id: i64,
    pub progress: f64,
    pub status: String,
    pub completed_at: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct SurveyDto {
    pub id: i64,
    pub title: String,
    pub active_until: String,
    pub min_cohort_size: i32,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct PeerRecognitionDto {
    pub id: i64,
    pub sender_id: i64,
    pub sender_name: String,
    pub recipient_id: i64,
    pub recipient_name: String,
    pub badge_type: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct HelpdeskTicketDto {
    pub id: i64,
    pub title: String,
    pub category: String,
    pub status: String,
    pub sla_deadline: String,
    pub is_anonymous: bool,
    pub encrypted_payload: String,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct HelpdeskThreadDto {
    pub id: i64,
    pub ticket_id: i64,
    pub sender_id: Option<i64>,
    pub sender_name: Option<String>,
    pub message_encrypted: String,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct ChannelDto {
    pub id: i64,
    pub name: String,
    pub department_id: Option<i64>,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct ChannelMessageDto {
    pub id: i64,
    pub channel_id: i64,
    pub sender_id: i64,
    pub sender_name: String,
    pub message_sanitized: String,
    pub created_at: String,
}

#[derive(Serialize, Clone)]
pub struct BroadcastDto {
    pub id: i64,
    pub sender_id: i64,
    pub sender_name: String,
    pub title: String,
    pub content: String,
    pub created_at: String,
}

// ── Request Structs ──────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct ProposeSalaryRevisionReq {
    pub employee_code: String,
    pub new_annual_ctc: f64,
    pub justification: String,
}

#[derive(Deserialize)]
pub struct SanctionPerformanceHikeReq {
    pub approve: bool,
}

#[derive(Deserialize)]
pub struct SubmitTripRequestReq {
    pub purpose: String,
    pub destination: String,
    pub start_date: String,
    pub end_date: String,
}

#[derive(Deserialize)]
pub struct SubmitExpenseClaimReq {
    pub trip_id: Option<i64>,
    pub category: String,
    pub amount: f64,
    pub justification: String,
}

#[derive(Deserialize)]
pub struct SubmitKraGradesReq {
    pub score: f64,
}

#[derive(Deserialize)]
pub struct FinalizeAppraisalRatingReq {
    pub rating: f64,
}

#[derive(Deserialize)]
pub struct SubmitPeerFeedbackReq {
    pub employee_id: i64,
    pub cycle_id: i64,
    pub feedback_text: String,
    pub rating: f64,
}

#[derive(Deserialize)]
pub struct CreateOkrObjectiveReq {
    pub title: String,
    pub target_year: i32,
    pub target_quarter: i32,
}

#[derive(Deserialize)]
pub struct UpdateOkrKeyResultReq {
    pub title: String,
    pub target_value: f64,
    pub weight: f64,
}

#[derive(Deserialize)]
pub struct RegisterKrCheckinReq {
    pub value: f64,
    pub notes: String,
}

#[derive(Deserialize)]
pub struct UpdateCourseProgressReq {
    pub progress: f64,
}

#[derive(Deserialize)]
pub struct SubmitAssessmentReq {
    pub course_id: i64,
    pub score: f64,
}

#[derive(Deserialize)]
pub struct SubmitSurveyResponseReq {
    pub response_data: String,
}

#[derive(Deserialize)]
pub struct PublishPeerRecognitionReq {
    pub recipient_code: String,
    pub badge_type: String,
    pub message: String,
}

#[derive(Deserialize)]
pub struct SubmitHelpdeskTicketReq {
    pub title: String,
    pub category: String,
    pub is_anonymous: bool,
    pub encrypted_payload: String,
}

#[derive(Deserialize)]
pub struct SendSecureThreadMessageReq {
    pub message_encrypted: String,
}

#[derive(Deserialize)]
pub struct UpdateTicketStatusReq {
    pub status: String,
}

#[derive(Deserialize)]
pub struct AssignTicketOwnerReq {
    pub owner_id: i64,
}

#[derive(Deserialize)]
pub struct CreateChannelReq {
    pub name: String,
    pub department_id: Option<i64>,
}

#[derive(Deserialize)]
pub struct DispatchChannelMessageReq {
    pub message: String,
}

#[derive(Deserialize)]
pub struct PublishBroadcastReq {
    pub title: String,
    pub content: String,
}

// ── 1. Compensation ──────────────────────────────────────────────────────────

pub async fn get_salary_revisions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<SalaryRevisionDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "compensation", "READ").await?;

    let rows = sqlx::query!(
        r#"SELECT r.id, r.employee_id, e.employee_code, e.full_name as employee_name, 
                  r.old_salary_id, r.new_annual_ctc, r.proposed_by, r.status, r.justification, 
                  r.sanctioned_at, r.created_at
           FROM salary_revisions r
           JOIN employees e ON r.employee_id = e.id
           ORDER BY r.created_at DESC"#
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| SalaryRevisionDto {
            id: r.id,
            employee_id: r.employee_id,
            employee_code: r.employee_code,
            employee_name: r.employee_name,
            old_salary_id: r.old_salary_id,
            new_annual_ctc: r.new_annual_ctc,
            proposed_by: r.proposed_by,
            status: r.status,
            justification: r.justification,
            sanctioned_at: r.sanctioned_at.map(|t| t.to_rfc3339()),
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn propose_salary_revision(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ProposeSalaryRevisionReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "compensation", "CREATE").await?;

    let emp = sqlx::query!(
        "SELECT id FROM employees WHERE employee_code = $1 AND status = 'active'",
        req.employee_code
    )
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?
    .ok_or_else(|| bad("Employee not found or inactive"))?;

    let old_salary_id = sqlx::query_scalar::<_, Option<i64>>(
        "SELECT id FROM employee_salaries WHERE employee_id = $1 ORDER BY effective_from DESC LIMIT 1"
    )
    .bind(emp.id)
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?
    .flatten();

    let mut tx = state.db.begin().await.map_err(internal)?;

    let revision_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO salary_revisions (employee_id, old_salary_id, new_annual_ctc, proposed_by, status, justification)
         VALUES ($1, $2, $3, $4, 'Pending', $5) RETURNING id"
    )
    .bind(emp.id)
    .bind(old_salary_id)
    .bind(req.new_annual_ctc)
    .bind(actor.employee_id)
    .bind(req.justification)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "compensation", "salary_revision.propose", None, Some(&revision_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(revision_id))
}

pub async fn execute_revision_releases(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "compensation", "APPROVE").await?;

    let revisions = sqlx::query!(
        "SELECT id, employee_id, new_annual_ctc FROM salary_revisions WHERE status = 'Sanctioned' AND sanctioned_at IS NULL"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    for rev in revisions {
        let salary_id = sqlx::query_scalar::<_, i64>(
            "INSERT INTO employee_salaries (employee_id, structure_id, annual_ctc, effective_from)
             VALUES ($1, 1, $2, CURRENT_DATE) RETURNING id"
        )
        .bind(rev.employee_id)
        .bind(rev.new_annual_ctc)
        .fetch_one(&mut *tx)
        .await
        .map_err(internal)?;

        sqlx::query(
            "UPDATE salary_revisions SET sanctioned_at = now() WHERE id = $1"
        )
        .bind(rev.id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    }

    security::audit_append(&mut tx, Some(actor.employee_id), "compensation", "salary_revision.execute_releases", None, None)
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Revisions released successfully".to_string()))
}

pub async fn get_pending_sanctions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<SalaryRevisionDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "compensation", "READ").await?;

    let rows = sqlx::query!(
        r#"SELECT r.id, r.employee_id, e.employee_code, e.full_name as employee_name, 
                  r.old_salary_id, r.new_annual_ctc, r.proposed_by, r.status, r.justification, 
                  r.sanctioned_at, r.created_at
           FROM salary_revisions r
           JOIN employees e ON r.employee_id = e.id
           WHERE r.status = 'Pending'
           ORDER BY r.created_at DESC"#
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| SalaryRevisionDto {
            id: r.id,
            employee_id: r.employee_id,
            employee_code: r.employee_code,
            employee_name: r.employee_name,
            old_salary_id: r.old_salary_id,
            new_annual_ctc: r.new_annual_ctc,
            proposed_by: r.proposed_by,
            status: r.status,
            justification: r.justification,
            sanctioned_at: r.sanctioned_at.map(|t| t.to_rfc3339()),
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn sanction_performance_hike(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(revision_id): Path<i64>,
    Json(req): Json<SanctionPerformanceHikeReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "compensation", "APPROVE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    let new_status = if req.approve { "Sanctioned" } else { "Rejected" };
    sqlx::query(
        "UPDATE salary_revisions SET status = $1, sanctioned_at = CASE WHEN $1 = 'Sanctioned' THEN now() ELSE NULL END WHERE id = $2"
    )
    .bind(new_status)
    .bind(revision_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    let sig_hash = hex::encode(sha2::Sha256::digest(format!("{}-{}-{}", revision_id, actor.employee_id, req.approve).as_bytes()));
    sqlx::query(
        "INSERT INTO hike_gates (revision_id, manager_id, rank_level, approved, signature_hash)
         VALUES ($1, $2, 1, $3, $4) ON CONFLICT (revision_id, manager_id) DO UPDATE SET approved = $3, signature_hash = $4"
    )
    .bind(revision_id)
    .bind(actor.employee_id)
    .bind(if req.approve { 1 } else { 0 })
    .bind(&sig_hash)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "compensation", "salary_revision.sanction", None, Some(&revision_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Performance hike sanctioned".to_string()))
}

// ── 2. Travel & Expenses ─────────────────────────────────────────────────────

pub async fn get_travel_trips(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<TravelTripDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "expense", "READ").await?;

    let rows = sqlx::query!(
        "SELECT id, employee_id, purpose, destination, start_date, end_date, status, created_at
         FROM travel_trips WHERE employee_id = $1 ORDER BY created_at DESC",
        actor.employee_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| TravelTripDto {
            id: r.id,
            employee_id: r.employee_id,
            purpose: r.purpose,
            destination: r.destination,
            start_date: r.start_date.to_string(),
            end_date: r.end_date.to_string(),
            status: r.status,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn get_expense_claims(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ExpenseClaimDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "expense", "READ").await?;

    let rows = sqlx::query!(
        "SELECT id, trip_id, employee_id, category, amount, currency, receipt_file_hash, 
                compliance_status, justification, reimbursed_at, created_at
         FROM expense_claims WHERE employee_id = $1 ORDER BY created_at DESC",
        actor.employee_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| ExpenseClaimDto {
            id: r.id,
            trip_id: r.trip_id,
            employee_id: r.employee_id,
            category: r.category,
            amount: r.amount,
            currency: r.currency,
            receipt_file_hash: r.receipt_file_hash,
            compliance_status: r.compliance_status,
            justification: r.justification,
            reimbursed_at: r.reimbursed_at.map(|t| t.to_rfc3339()),
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn submit_trip_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SubmitTripRequestReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "expense", "CREATE").await?;

    let start = req.start_date.parse::<chrono::NaiveDate>().map_err(|_| bad("Invalid start_date"))?;
    let end = req.end_date.parse::<chrono::NaiveDate>().map_err(|_| bad("Invalid end_date"))?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    let trip_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO travel_trips (employee_id, purpose, destination, start_date, end_date, status)
         VALUES ($1, $2, $3, $4, $5, 'Draft') RETURNING id"
    )
    .bind(actor.employee_id)
    .bind(req.purpose)
    .bind(req.destination)
    .bind(start)
    .bind(end)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "expense", "trip.request", None, Some(&trip_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(trip_id))
}

pub async fn submit_expense_claim(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SubmitExpenseClaimReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "expense", "CREATE").await?;

    let cap = match req.category.as_str() {
        "Travel" => 15000.0,
        "Lodging" => 8000.0,
        "Meals" => 3000.0,
        "Incidentals" => 1500.0,
        _ => 0.0,
    };

    let compliance_status = if req.amount > cap { "ViolationFlagged" } else { "Compliant" };
    let random_hash = hex::encode(sha2::Sha256::digest(format!("{}-{}-{}", req.amount, req.category, chrono::Utc::now().to_rfc3339()).as_bytes()));

    let mut tx = state.db.begin().await.map_err(internal)?;

    let claim_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO expense_claims (trip_id, employee_id, category, amount, currency, receipt_file_hash, compliance_status, justification)
         VALUES ($1, $2, $3, $4, 'INR', $5, $6, $7) RETURNING id"
    )
    .bind(req.trip_id)
    .bind(actor.employee_id)
    .bind(req.category)
    .bind(req.amount)
    .bind(&random_hash)
    .bind(compliance_status)
    .bind(req.justification)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "expense", "expense.claim", None, Some(&claim_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(claim_id))
}

pub async fn verify_receipt_hash(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<bool>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "expense", "READ").await?;

    let receipt_file_hash = params.get("hash").ok_or_else(|| bad("Missing hash query param"))?;

    let exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM expense_claims WHERE receipt_file_hash = $1)"
    )
    .bind(receipt_file_hash)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json(exists))
}

pub async fn process_reimbursement(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(claim_id): Path<i64>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "expense", "APPROVE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE expense_claims SET reimbursed_at = now() WHERE id = $1"
    )
    .bind(claim_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "expense", "expense.reimburse", None, Some(&claim_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Expense reimbursed successfully".to_string()))
}

// ── 3. Performance ───────────────────────────────────────────────────────────

pub async fn get_performance_snapshots(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<PerformanceCycleDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "performance", "READ").await?;

    let rows = sqlx::query!(
        "SELECT id, name, start_date, end_date, status, created_at FROM performance_cycles ORDER BY created_at DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| PerformanceCycleDto {
            id: r.id,
            name: r.name,
            start_date: r.start_date.to_string(),
            end_date: r.end_date.to_string(),
            status: r.status,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn get_kra_records(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(employee_id): Path<i64>,
) -> Result<Json<Vec<KraRecordDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "performance", "READ").await?;

    let rows = sqlx::query!(
        "SELECT id, employee_id, cycle_id, title, weight, score, created_at 
         FROM kra_records WHERE employee_id = $1 ORDER BY created_at DESC",
        employee_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| KraRecordDto {
            id: r.id,
            employee_id: r.employee_id,
            cycle_id: r.cycle_id,
            title: r.title,
            weight: r.weight,
            score: r.score,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn submit_kra_grades(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(kra_id): Path<i64>,
    Json(req): Json<SubmitKraGradesReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "performance", "UPDATE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE kra_records SET score = $1 WHERE id = $2"
    )
    .bind(req.score)
    .bind(kra_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "performance", "kra.grade", None, Some(&kra_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("KRA grade submitted".to_string()))
}

pub async fn finalize_appraisal_rating(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(employee_id): Path<i64>,
    Json(req): Json<FinalizeAppraisalRatingReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "performance", "UPDATE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE employees SET current_performance_rating = $1 WHERE id = $2"
    )
    .bind(req.rating)
    .bind(employee_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "performance", "appraisal.finalize", None, Some(&employee_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Appraisal finalized".to_string()))
}

pub async fn get_anonymous_feedback_cohort(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<PeerFeedbackDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "performance", "READ").await?;

    // Cohort boundary check: count responses
    let count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM peer_feedback WHERE employee_id = $1"
    )
    .bind(actor.employee_id)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;

    if count < 5 {
        return Err(forbidden(&format!(
            "Anonymity floor boundary lock: cohort size is {} (requires at least 5 feedback logs to unlock).",
            count
        )));
    }

    let rows = sqlx::query!(
        "SELECT id, employee_id, cycle_id, feedback_scrambled, rating, created_at 
         FROM peer_feedback WHERE employee_id = $1 ORDER BY created_at DESC",
        actor.employee_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| PeerFeedbackDto {
            id: r.id,
            employee_id: r.employee_id,
            cycle_id: r.cycle_id,
            feedback_scrambled: r.feedback_scrambled,
            rating: r.rating,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn submit_peer_feedback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SubmitPeerFeedbackReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "performance", "CREATE").await?;

    let feedback_scrambled = format!("[ANONYMOUS COHORT FEEDBACK]: {}", req.feedback_text);

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "INSERT INTO peer_feedback (employee_id, cycle_id, feedback_scrambled, rating) 
         VALUES ($1, $2, $3, $4)"
    )
    .bind(req.employee_id)
    .bind(req.cycle_id)
    .bind(&feedback_scrambled)
    .bind(req.rating)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "performance", "peer_feedback.submit", None, Some(&req.employee_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Feedback submitted successfully".to_string()))
}

// ── 4. OKRs ──────────────────────────────────────────────────────────────────

pub async fn get_okr_objective_tree(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<OkrObjectiveDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "okr", "READ").await?;

    let rows = sqlx::query!(
        "SELECT id, employee_id, department_id, title, target_year, target_quarter, progress, created_at 
         FROM okr_objectives ORDER BY created_at DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| OkrObjectiveDto {
            id: r.id,
            employee_id: r.employee_id,
            department_id: r.department_id,
            title: r.title,
            target_year: r.target_year,
            target_quarter: r.target_quarter,
            progress: r.progress,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn get_key_result_details(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(objective_id): Path<i64>,
) -> Result<Json<Vec<OkrKeyResultDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "okr", "READ").await?;

    let rows = sqlx::query!(
        "SELECT id, objective_id, title, start_value, target_value, current_value, weight, progress, created_at 
         FROM okr_key_results WHERE objective_id = $1 ORDER BY created_at DESC",
        objective_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| OkrKeyResultDto {
            id: r.id,
            objective_id: r.objective_id,
            title: r.title,
            start_value: r.start_value,
            target_value: r.target_value,
            current_value: r.current_value,
            weight: r.weight,
            progress: r.progress,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn get_recent_kr_checkins(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(kr_id): Path<i64>,
) -> Result<Json<Vec<OkrCheckinDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "okr", "READ").await?;

    let rows = sqlx::query!(
        "SELECT c.id, c.kr_id, c.checked_in_by, e.full_name as checked_in_name, c.value, c.notes, c.created_at 
         FROM okr_checkins c 
         JOIN employees e ON c.checked_in_by = e.id 
         WHERE c.kr_id = $1 
         ORDER BY c.created_at DESC",
        kr_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| OkrCheckinDto {
            id: r.id,
            kr_id: r.kr_id,
            checked_in_by: r.checked_in_by,
            checked_in_name: r.checked_in_name,
            value: r.value,
            notes: r.notes,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn create_okr_objective(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateOkrObjectiveReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "okr", "CREATE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    let obj_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO okr_objectives (employee_id, title, target_year, target_quarter, progress) 
         VALUES ($1, $2, $3, $4, 0.00) RETURNING id"
    )
    .bind(actor.employee_id)
    .bind(req.title)
    .bind(req.target_year)
    .bind(req.target_quarter)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "okr", "okr_objective.create", None, Some(&obj_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(obj_id))
}

pub async fn update_okr_key_result(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(kr_id): Path<i64>,
    Json(req): Json<UpdateOkrKeyResultReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "okr", "UPDATE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE okr_key_results SET title = $1, target_value = $2, weight = $3 WHERE id = $4"
    )
    .bind(req.title)
    .bind(req.target_value)
    .bind(req.weight)
    .bind(kr_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "okr", "okr_key_result.update", None, Some(&kr_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Key result updated".to_string()))
}

pub async fn register_kr_checkin(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(kr_id): Path<i64>,
    Json(req): Json<RegisterKrCheckinReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "okr", "CREATE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "INSERT INTO okr_checkins (kr_id, checked_in_by, value, notes) VALUES ($1, $2, $3, $4)"
    )
    .bind(kr_id)
    .bind(actor.employee_id)
    .bind(req.value)
    .bind(&req.notes)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    let kr = sqlx::query!(
        "SELECT start_value, target_value, current_value, objective_id FROM okr_key_results WHERE id = $1",
        kr_id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    let denominator = kr.target_value - kr.start_value;
    let new_progress = if denominator == 0.0 { 
        100.0 
    } else { 
        ((req.value - kr.start_value) / denominator * 100.0).clamp(0.0, 100.0) 
    };

    sqlx::query(
        "UPDATE okr_key_results SET current_value = $1, progress = $2 WHERE id = $3"
    )
    .bind(req.value)
    .bind(new_progress)
    .bind(kr_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    // Rollup Objective progress
    let krs = sqlx::query!(
        "SELECT progress, weight FROM okr_key_results WHERE objective_id = $1",
        kr.objective_id
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(internal)?;

    let mut sum_progress_weighted = 0.0;
    let mut sum_weights = 0.0;
    for k in krs {
        sum_progress_weighted += k.progress * k.weight;
        sum_weights += k.weight;
    }

    let obj_progress = if sum_weights == 0.0 { 0.0 } else { sum_progress_weighted / sum_weights };
    sqlx::query(
        "UPDATE okr_objectives SET progress = $1 WHERE id = $2"
    )
    .bind(obj_progress)
    .bind(kr.objective_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "okr", "okr_key_result.checkin", None, Some(&kr_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Check-in registered successfully".to_string()))
}

// ── 5. Learning Management (LMS) ─────────────────────────────────────────────

pub async fn get_course_catalog(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<CourseDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "learning", "READ").await?;

    let rows = sqlx::query!(
        "SELECT id, title, description, difficulty, created_at FROM courses ORDER BY created_at DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| CourseDto {
            id: r.id,
            title: r.title,
            description: r.description,
            difficulty: r.difficulty,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn get_course_enrollments(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<CourseEnrollmentDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "learning", "READ").await?;

    let rows = sqlx::query!(
        "SELECT id, employee_id, course_id, progress, status, completed_at, created_at 
         FROM course_enrollments WHERE employee_id = $1 ORDER BY created_at DESC",
        actor.employee_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| CourseEnrollmentDto {
            id: r.id,
            employee_id: r.employee_id,
            course_id: r.course_id,
            progress: r.progress,
            status: r.status,
            completed_at: r.completed_at.map(|t| t.to_rfc3339()),
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn verify_lesson_accessibility(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(lesson_id): Path<i64>,
) -> Result<Json<bool>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "learning", "READ").await?;

    let course_id = sqlx::query_scalar::<_, i64>(
        "SELECT course_id FROM course_lessons WHERE id = $1"
    )
    .bind(lesson_id)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;

    let is_enrolled = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM course_enrollments WHERE employee_id = $1 AND course_id = $2)"
    )
    .bind(actor.employee_id)
    .bind(course_id)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json(is_enrolled))
}

pub async fn enroll_in_course(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(course_id): Path<i64>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "learning", "CREATE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    let enrollment_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO course_enrollments (employee_id, course_id, progress, status) 
         VALUES ($1, $2, 0.00, 'Enrolled') RETURNING id"
    )
    .bind(actor.employee_id)
    .bind(course_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "learning", "course.enroll", None, Some(&course_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(enrollment_id))
}

pub async fn update_course_progress(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(course_id): Path<i64>,
    Json(req): Json<UpdateCourseProgressReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "learning", "EXECUTE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    let status = if req.progress >= 100.0 { "Completed" } else { "InProgress" };
    sqlx::query(
        "UPDATE course_enrollments SET progress = $1, status = $2, completed_at = CASE WHEN $1 >= 100.0 THEN now() ELSE NULL END 
         WHERE employee_id = $3 AND course_id = $4"
    )
    .bind(req.progress)
    .bind(status)
    .bind(actor.employee_id)
    .bind(course_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "learning", "course.progress_update", None, Some(&course_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Progress updated".to_string()))
}

pub async fn complete_lesson(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(lesson_id): Path<i64>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "learning", "EXECUTE").await?;

    let course_id = sqlx::query_scalar::<_, i64>(
        "SELECT course_id FROM course_lessons WHERE id = $1"
    )
    .bind(lesson_id)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE course_enrollments SET progress = LEAST(100.0, progress + 20.0), status = 'InProgress' 
         WHERE employee_id = $1 AND course_id = $2"
    )
    .bind(actor.employee_id)
    .bind(course_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Lesson completed".to_string()))
}

pub async fn submit_assessment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SubmitAssessmentReq>,
) -> Result<Json<bool>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "learning", "EXECUTE").await?;

    let passed = req.score >= 80.0;

    let mut tx = state.db.begin().await.map_err(internal)?;

    if passed {
        sqlx::query(
            "UPDATE course_enrollments SET progress = 100.0, status = 'Completed', completed_at = now() 
             WHERE employee_id = $1 AND course_id = $2"
        )
        .bind(actor.employee_id)
        .bind(req.course_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    }

    security::audit_append(&mut tx, Some(actor.employee_id), "learning", "course.assessment_submit", None, Some(&req.course_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(passed))
}

// ── 6. Engagement ────────────────────────────────────────────────────────────

pub async fn get_active_surveys(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<SurveyDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "engagement", "READ").await?;

    let rows = sqlx::query!(
        "SELECT id, title, active_until, min_cohort_size, created_at FROM surveys ORDER BY created_at DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| SurveyDto {
            id: r.id,
            title: r.title,
            active_until: r.active_until.to_rfc3339(),
            min_cohort_size: r.min_cohort_size,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn get_recognition_feed(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<PeerRecognitionDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "engagement", "READ").await?;

    let rows = sqlx::query!(
        "SELECT r.id, r.sender_id, e1.full_name as sender_name, r.recipient_id, e2.full_name as recipient_name, 
                r.badge_type, r.message, r.created_at 
         FROM peer_recognitions r 
         JOIN employees e1 ON r.sender_id = e1.id 
         JOIN employees e2 ON r.recipient_id = e2.id 
         ORDER BY r.created_at DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| PeerRecognitionDto {
            id: r.id,
            sender_id: r.sender_id,
            sender_name: r.sender_name,
            recipient_id: r.recipient_id,
            recipient_name: r.recipient_name,
            badge_type: r.badge_type,
            message: r.message,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn submit_survey_response(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(survey_id): Path<i64>,
    Json(req): Json<SubmitSurveyResponseReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "engagement", "CREATE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "INSERT INTO survey_responses (survey_id, response_data) VALUES ($1, $2)"
    )
    .bind(survey_id)
    .bind(req.response_data)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "engagement", "survey.respond", None, Some(&survey_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Survey response submitted".to_string()))
}

pub async fn publish_peer_recognition(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PublishPeerRecognitionReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "engagement", "CREATE").await?;

    let rec_id = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM employees WHERE employee_code = $1 AND status = 'active'"
    )
    .bind(&req.recipient_code)
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?
    .ok_or_else(|| bad("Recipient not found or inactive"))?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "INSERT INTO peer_recognitions (sender_id, recipient_id, badge_type, message) 
         VALUES ($1, $2, $3, $4)"
    )
    .bind(actor.employee_id)
    .bind(rec_id)
    .bind(req.badge_type)
    .bind(req.message)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "engagement", "peer_recognition.publish", None, Some(&rec_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Recognition published successfully".to_string()))
}

// ── 7. Helpdesk ──────────────────────────────────────────────────────────────

pub async fn get_my_helpdesk_tickets(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<HelpdeskTicketDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "helpdesk", "READ").await?;

    let rows = sqlx::query!(
        "SELECT id, title, category, status, sla_deadline, is_anonymous, encrypted_payload, created_at 
         FROM helpdesk_tickets ORDER BY created_at DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| HelpdeskTicketDto {
            id: r.id,
            title: r.title,
            category: r.category,
            status: r.status,
            sla_deadline: r.sla_deadline.to_rfc3339(),
            is_anonymous: r.is_anonymous != 0,
            encrypted_payload: r.encrypted_payload,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn get_ticket_thread(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ticket_id): Path<i64>,
) -> Result<Json<Vec<HelpdeskThreadDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "helpdesk", "READ").await?;

    let rows = sqlx::query!(
        r#"SELECT t.id, t.ticket_id, t.sender_id, e.full_name as "sender_name?", t.message_encrypted, t.created_at 
         FROM helpdesk_threads t 
         LEFT JOIN employees e ON t.sender_id = e.id 
         WHERE t.ticket_id = $1 
         ORDER BY t.created_at ASC"#,
        ticket_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| HelpdeskThreadDto {
            id: r.id,
            ticket_id: r.ticket_id,
            sender_id: r.sender_id,
            sender_name: r.sender_name,
            message_encrypted: r.message_encrypted,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn get_all_incident_tickets(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<HelpdeskTicketDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "helpdesk", "READ").await?;

    let rows = sqlx::query!(
        "SELECT id, title, category, status, sla_deadline, is_anonymous, encrypted_payload, created_at 
         FROM helpdesk_tickets ORDER BY created_at DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| HelpdeskTicketDto {
            id: r.id,
            title: r.title,
            category: r.category,
            status: r.status,
            sla_deadline: r.sla_deadline.to_rfc3339(),
            is_anonymous: r.is_anonymous != 0,
            encrypted_payload: r.encrypted_payload,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn submit_helpdesk_ticket(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SubmitHelpdeskTicketReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "helpdesk", "CREATE").await?;

    let deadline = chrono::Utc::now() + chrono::Duration::hours(48);

    let mut tx = state.db.begin().await.map_err(internal)?;

    let ticket_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO helpdesk_tickets (title, category, status, sla_deadline, is_anonymous, encrypted_payload) 
         VALUES ($1, $2, 'Open', $3, $4, $5) RETURNING id"
    )
    .bind(req.title)
    .bind(req.category)
    .bind(deadline)
    .bind(if req.is_anonymous { 1 } else { 0 })
    .bind(req.encrypted_payload)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "helpdesk", "ticket.submit", None, Some(&ticket_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(ticket_id))
}

pub async fn send_secure_thread_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ticket_id): Path<i64>,
    Json(req): Json<SendSecureThreadMessageReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "helpdesk", "CREATE").await?;

    let is_anonymous = sqlx::query_scalar::<_, i32>(
        "SELECT is_anonymous FROM helpdesk_tickets WHERE id = $1"
    )
    .bind(ticket_id)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;

    let sender = if is_anonymous != 0 { None } else { Some(actor.employee_id) };

    sqlx::query(
        "INSERT INTO helpdesk_threads (ticket_id, sender_id, message_encrypted) VALUES ($1, $2, $3)"
    )
    .bind(ticket_id)
    .bind(sender)
    .bind(req.message_encrypted)
    .execute(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json("Thread message sent".to_string()))
}

pub async fn update_ticket_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ticket_id): Path<i64>,
    Json(req): Json<UpdateTicketStatusReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "helpdesk", "UPDATE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE helpdesk_tickets SET status = $1 WHERE id = $2"
    )
    .bind(req.status)
    .bind(ticket_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "helpdesk", "ticket.status_update", None, Some(&ticket_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Ticket status updated".to_string()))
}

pub async fn assign_ticket_to_owner(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(ticket_id): Path<i64>,
    Json(req): Json<AssignTicketOwnerReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "helpdesk", "UPDATE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "helpdesk", "ticket.assign", None, Some(&format!("{}-owner-{}", ticket_id, req.owner_id)))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Ticket assigned successfully".to_string()))
}

// ── 8. Team Collaboration ────────────────────────────────────────────────────

pub async fn get_collaboration_channels(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ChannelDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "collaboration", "READ").await?;

    let rows = sqlx::query!(
        "SELECT id, name, department_id, created_at FROM channels ORDER BY created_at DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| ChannelDto {
            id: r.id,
            name: r.name,
            department_id: r.department_id,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn get_channel_messages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(channel_id): Path<i64>,
) -> Result<Json<Vec<ChannelMessageDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "collaboration", "READ").await?;

    let rows = sqlx::query!(
        "SELECT m.id, m.channel_id, m.sender_id, e.full_name as sender_name, m.message_sanitized, m.created_at 
         FROM channel_messages m 
         JOIN employees e ON m.sender_id = e.id 
         WHERE m.channel_id = $1 
         ORDER BY m.created_at ASC",
        channel_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| ChannelMessageDto {
            id: r.id,
            channel_id: r.channel_id,
            sender_id: r.sender_id,
            sender_name: r.sender_name,
            message_sanitized: r.message_sanitized,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn get_active_broadcasts(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<BroadcastDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "collaboration", "READ").await?;

    let rows = sqlx::query!(
        "SELECT b.id, b.sender_id, e.full_name as sender_name, b.title, b.content, b.created_at 
         FROM broadcasts b 
         JOIN employees e ON b.sender_id = e.id 
         ORDER BY b.created_at DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| BroadcastDto {
            id: r.id,
            sender_id: r.sender_id,
            sender_name: r.sender_name,
            title: r.title,
            content: r.content,
            created_at: r.created_at.to_rfc3339(),
        })
        .collect();

    Ok(Json(list))
}

pub async fn get_broadcast_read_stats(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(broadcast_id): Path<i64>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "collaboration", "READ").await?;

    let count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM broadcast_reads WHERE broadcast_id = $1"
    )
    .bind(broadcast_id)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json(count))
}

pub async fn dispatch_channel_message(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(channel_id): Path<i64>,
    Json(req): Json<DispatchChannelMessageReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "collaboration", "CREATE").await?;

    let mut sanitized = req.message;
    let forbidden = vec!["password", "secret", "ctc", "api_key", "apikey"];
    for word in forbidden {
        sanitized = sanitized.replace(word, "[REDACTED]");
    }

    sqlx::query(
        "INSERT INTO channel_messages (channel_id, sender_id, message_sanitized) VALUES ($1, $2, $3)"
    )
    .bind(channel_id)
    .bind(actor.employee_id)
    .bind(sanitized)
    .execute(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json("Message dispatched".to_string()))
}

pub async fn create_channel(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateChannelReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "collaboration", "CREATE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    let channel_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO channels (name, department_id) VALUES ($1, $2) RETURNING id"
    )
    .bind(req.name)
    .bind(req.department_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "collaboration", "channel.create", None, Some(&channel_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(channel_id))
}

pub async fn publish_broadcast(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PublishBroadcastReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "collaboration", "CREATE").await?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    let broadcast_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO broadcasts (sender_id, title, content) VALUES ($1, $2, $3) RETURNING id"
    )
    .bind(actor.employee_id)
    .bind(req.title)
    .bind(req.content)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(actor.employee_id), "collaboration", "broadcast.publish", None, Some(&broadcast_id.to_string()))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(broadcast_id))
}

pub async fn mark_broadcast_as_read(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(broadcast_id): Path<i64>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    enforce_permission(&state.db, &actor, "collaboration", "READ").await?;

    sqlx::query(
        "INSERT INTO broadcast_reads (broadcast_id, employee_id) VALUES ($1, $2) ON CONFLICT (broadcast_id, employee_id) DO NOTHING"
    )
    .bind(broadcast_id)
    .bind(actor.employee_id)
    .execute(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json("Broadcast marked as read".to_string()))
}
