//! Module `people_integration` over HTTP — the hub re-host of the desktop People module integration commands.
use crate::gates;
use crate::security;
use crate::AppState;
use axum::{
    extract::{Json, Query, State},
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};
use sqlx::Row;

type ApiError = (StatusCode, String);

#[derive(Serialize)]
pub struct CandidateDto {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub onboarding_stage: String,
    pub mapped_equipment: String,
    pub created_at: String,
}

#[derive(Deserialize)]
pub struct ConvertCandidateReq {
    pub candidate_id: i64,
}

#[derive(Serialize)]
pub struct OnboardingTaskDto {
    pub id: i64,
    pub employee_id: i64,
    pub task_name: String,
    pub department_mask: i32,
    pub status: String,
    pub dependency_id: Option<i64>,
    pub document_id: Option<i64>,
    pub created_at: String,
}

#[derive(Deserialize)]
pub struct EmployeeQuery {
    pub employee_id: i64,
}

#[derive(Deserialize)]
pub struct FinalizeTaskReq {
    pub task_id: i64,
}

#[derive(Serialize)]
pub struct SecureDocumentDto {
    pub id: i64,
    pub employee_id: i64,
    pub title: String,
    pub document_type: String,
    pub file_hash: String,
    pub signature: Option<String>,
    pub signed_at: Option<String>,
    pub status: String,
    pub created_at: String,
}

#[derive(Deserialize)]
pub struct SignDocumentReq {
    pub document_id: i64,
    pub signature: String,
}

#[derive(Serialize)]
pub struct ExitRequestDto {
    pub id: i64,
    pub employee_id: i64,
    pub category: String,
    pub reason: String,
    pub last_working_day: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct ExitClearanceDto {
    pub id: i64,
    pub exit_request_id: i64,
    pub department: String,
    pub signed_off_by: Option<i64>,
    pub signed_off_at: Option<String>,
    pub status: String,
}

#[derive(Deserialize)]
pub struct ExitClearancesQuery {
    pub exit_request_id: i64,
}

#[derive(Deserialize)]
pub struct InitiateExitReq {
    pub employee_id: i64,
    pub category: String,
    pub reason: String,
    pub last_working_day: String,
}

#[derive(Deserialize)]
pub struct ClearExitReq {
    pub exit_request_id: i64,
    pub department: String,
}

fn internal<E: std::fmt::Display>(e: E) -> ApiError {
    (StatusCode::INTERNAL_SERVER_ERROR, format!("internal error: {e}"))
}

fn blocked<S: Into<String>>(msg: S) -> ApiError {
    (StatusCode::BAD_REQUEST, msg.into())
}

// ── Recruitment Handlers ─────────────────────────────────────────────────────

pub async fn get_candidates(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<CandidateDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let rows = sqlx::query(
        "SELECT id, name, email, onboarding_stage, mapped_equipment, created_at::text FROM candidates ORDER BY created_at DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| CandidateDto {
            id: r.get(0),
            name: r.get(1),
            email: r.get(2),
            onboarding_stage: r.get(3),
            mapped_equipment: r.get(4),
            created_at: r.get(5),
        })
        .collect();

    Ok(Json(list))
}

pub async fn convert_candidate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ConvertCandidateReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    // Load candidate
    let cand_row = sqlx::query("SELECT name, email, onboarding_stage FROM candidates WHERE id = $1")
        .bind(req.candidate_id)
        .fetch_optional(&state.db)
        .await
        .map_err(internal)?;

    let (cand_name, cand_email, cand_stage) = match cand_row {
        Some(r) => (r.get::<String, _>(0), r.get::<String, _>(1), r.get::<String, _>(2)),
        None => return Err((StatusCode::NOT_FOUND, "Candidate not found".to_string())),
    };

    if cand_stage != "PreOnboarding" {
        return Err(blocked("Candidate status is not PreOnboarding"));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query("UPDATE candidates SET onboarding_stage = 'Converted' WHERE id = $1")
        .bind(req.candidate_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    let tmp_code = format!("EMP-TMP-CAND-{}", req.candidate_id);
    let employee_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO employees (employee_code, full_name, email, status, updated_at) \
         VALUES ($1, $2, $3, 'pre_onboarding', now()) RETURNING id"
    )
    .bind(&tmp_code)
    .bind(&cand_name)
    .bind(&cand_email)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    let employee_code = format!("EMP-{employee_id:04}");
    sqlx::query("UPDATE employees SET employee_code = $1 WHERE id = $2")
        .bind(&employee_code)
        .bind(employee_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    // Initialize Onboarding Tasks checklist
    let tasks = vec![
        ("Sign employment contract", 1, None),
        ("Provision corporate email", 2, Some("Sign employment contract")),
        ("Workspace setup", 4, Some("Provision corporate email")),
        ("Setup payroll routing", 8, Some("Sign employment contract")),
    ];

    for (task_name, dept_mask, dep_name) in tasks {
        let dep_id = if let Some(dn) = dep_name {
            sqlx::query_scalar::<_, i64>("SELECT id FROM onboarding_tasks WHERE employee_id = $1 AND task_name = $2")
                .bind(employee_id)
                .bind(dn)
                .fetch_optional(&mut *tx)
                .await
                .map_err(internal)?
        } else {
            None
        };

        let status = if dep_id.is_some() { "Blocked" } else { "Pending" };

        sqlx::query(
            "INSERT INTO onboarding_tasks (employee_id, task_name, department_mask, status, dependency_id, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, now(), now())"
        )
        .bind(employee_id)
        .bind(task_name)
        .bind(dept_mask)
        .bind(status)
        .bind(dep_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    }

    security::audit_append(&mut tx, Some(employee_id), "recruitment", "convert_candidate", None, Some("Converted"))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(employee_id))
}

// ── Onboarding Handlers ──────────────────────────────────────────────────────

pub async fn get_onboarding_tasks(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<EmployeeQuery>,
) -> Result<Json<Vec<OnboardingTaskDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::READ_PROFILE, "READ_PROFILE")?;

    let rows = sqlx::query(
        "SELECT id, employee_id, task_name, department_mask, status, dependency_id, document_id, created_at::text \
         FROM onboarding_tasks WHERE employee_id = $1"
    )
    .bind(query.employee_id)
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| OnboardingTaskDto {
            id: r.get(0),
            employee_id: r.get(1),
            task_name: r.get(2),
            department_mask: r.get(3),
            status: r.get(4),
            dependency_id: r.get(5),
            document_id: r.get(6),
            created_at: r.get(7),
        })
        .collect();

    Ok(Json(list))
}

pub async fn finalize_onboarding_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<FinalizeTaskReq>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::READ_PROFILE, "READ_PROFILE")?;

    let task_row = sqlx::query(
        "SELECT employee_id, task_name, department_mask, status, dependency_id \
         FROM onboarding_tasks WHERE id = $1"
    )
    .bind(req.task_id)
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?;

    let (employee_id, task_name, dept_mask, status, dep_id) = match task_row {
        Some(r) => (
            r.get::<i64, _>(0),
            r.get::<String, _>(1),
            r.get::<i32, _>(2),
            r.get::<String, _>(3),
            r.get::<Option<i64>, _>(4),
        ),
        None => return Err((StatusCode::NOT_FOUND, "Task not found".to_string())),
    };

    if status == "Completed" {
        return Ok(Json(()));
    }

    if status == "Blocked" {
        if let Some(did) = dep_id {
            let dep_status = sqlx::query_scalar::<_, String>("SELECT status FROM onboarding_tasks WHERE id = $1")
                .bind(did)
                .fetch_one(&state.db)
                .await
                .map_err(internal)?;
            if dep_status != "Completed" {
                return Err(blocked("Task is blocked by incomplete dependency"));
            }
        }
    }

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query("UPDATE onboarding_tasks SET status = 'Completed', updated_at = now() WHERE id = $1")
        .bind(req.task_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    // Cascade: Unblock dependent tasks
    let to_unblock = sqlx::query_scalar::<_, i64>("SELECT id FROM onboarding_tasks WHERE dependency_id = $1 AND status = 'Blocked'")
        .bind(req.task_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(internal)?;

    for tid in to_unblock {
        sqlx::query("UPDATE onboarding_tasks SET status = 'Pending', updated_at = now() WHERE id = $1")
            .bind(tid)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
    }

    // Check if onboarding is fully complete
    let incomplete_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM onboarding_tasks WHERE employee_id = $1 AND status <> 'Completed'"
    )
    .bind(employee_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    if incomplete_count == 0 {
        // Activate employee
        sqlx::query("UPDATE employees SET status = 'active', updated_at = now() WHERE id = $1")
            .bind(employee_id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;

        security::audit_append(&mut tx, Some(employee_id), "onboarding", "activate_employee", Some("pre_onboarding"), Some("active"))
            .await
            .map_err(internal)?;
    }

    tx.commit().await.map_err(internal)?;

    Ok(Json(()))
}

// ── Documents Handlers ───────────────────────────────────────────────────────

pub async fn get_secure_documents(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<EmployeeQuery>,
) -> Result<Json<Vec<SecureDocumentDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::READ_PROFILE, "READ_PROFILE")?;

    let rows = sqlx::query(
        "SELECT id, employee_id, title, document_type, file_hash, signature, signed_at::text, status, created_at::text \
         FROM secure_documents WHERE employee_id = $1"
    )
    .bind(query.employee_id)
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| SecureDocumentDto {
            id: r.get(0),
            employee_id: r.get(1),
            title: r.get(2),
            document_type: r.get(3),
            file_hash: r.get(4),
            signature: r.get(5),
            signed_at: r.get(6),
            status: r.get(7),
            created_at: r.get(8),
        })
        .collect();

    Ok(Json(list))
}

pub async fn sign_document(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SignDocumentReq>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::WRITE_PERSONAL, "WRITE_PERSONAL")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE secure_documents SET signature = $1, signed_at = now(), status = 'Signed', updated_at = now() \
         WHERE id = $2 AND employee_id = $3"
    )
    .bind(&req.signature)
    .bind(req.document_id)
    .bind(actor.employee_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    // Callback event: check if this document is linked to any onboarding tasks
    let task_id_opt = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM onboarding_tasks WHERE document_id = $1 AND employee_id = $2 AND status <> 'Completed'"
    )
    .bind(req.document_id)
    .bind(actor.employee_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal)?;

    if let Some(tid) = task_id_opt {
        sqlx::query("UPDATE onboarding_tasks SET status = 'Completed', updated_at = now() WHERE id = $1")
            .bind(tid)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
    }

    tx.commit().await.map_err(internal)?;

    Ok(Json(()))
}

// ── Exits Handlers ───────────────────────────────────────────────────────────

pub async fn get_exit_requests(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ExitRequestDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let rows = sqlx::query(
        "SELECT id, employee_id, category, reason, last_working_day, status, created_at::text FROM exit_requests ORDER BY created_at DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| ExitRequestDto {
            id: r.get(0),
            employee_id: r.get(1),
            category: r.get(2),
            reason: r.get(3),
            last_working_day: r.get(4),
            status: r.get(5),
            created_at: r.get(6),
        })
        .collect();

    Ok(Json(list))
}

pub async fn get_exit_clearances(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ExitClearancesQuery>,
) -> Result<Json<Vec<ExitClearanceDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::READ_PROFILE, "READ_PROFILE")?;

    let rows = sqlx::query(
        "SELECT id, exit_request_id, department, signed_off_by, signed_off_at::text, status FROM exit_clearances WHERE exit_request_id = $1"
    )
    .bind(query.exit_request_id)
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| ExitClearanceDto {
            id: r.get(0),
            exit_request_id: r.get(1),
            department: r.get(2),
            signed_off_by: r.get(3),
            signed_off_at: r.get(4),
            status: r.get(5),
        })
        .collect();

    Ok(Json(list))
}

pub async fn initiate_exit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<InitiateExitReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    // Update status in employees to exit_in_progress
    sqlx::query("UPDATE employees SET status = 'exit_in_progress', updated_at = now() WHERE id = $1")
        .bind(req.employee_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO exit_requests (employee_id, category, reason, last_working_day, status, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, 'PendingClearance', now(), now()) RETURNING id"
    )
    .bind(req.employee_id)
    .bind(&req.category)
    .bind(&req.reason)
    .bind(&req.last_working_day)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    // Spawn clearances for departments: IT, Finance, HR, Operations
    let depts = vec!["IT", "Finance", "HR", "Operations"];
    for dept in depts {
        sqlx::query(
            "INSERT INTO exit_clearances (exit_request_id, department, status) VALUES ($1, $2, 'Pending')"
        )
        .bind(id)
        .bind(dept)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    }

    tx.commit().await.map_err(internal)?;

    Ok(Json(id))
}

pub async fn update_clearance_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ClearExitReq>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    // Check off department clearance
    sqlx::query(
        "UPDATE exit_clearances SET status = 'Completed', signed_off_by = $1, signed_off_at = now() \
         WHERE exit_request_id = $2 AND department = $3"
    )
    .bind(actor.employee_id)
    .bind(req.exit_request_id)
    .bind(&req.department)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    // Check if all clearances completed
    let pending_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM exit_clearances WHERE exit_request_id = $1 AND status <> 'Completed'"
    )
    .bind(req.exit_request_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    if pending_count == 0 {
        // Load target employee
        let employee_id = sqlx::query_scalar::<_, i64>("SELECT employee_id FROM exit_requests WHERE id = $1")
            .bind(req.exit_request_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(internal)?;

        // Update exit request status to Approved
        sqlx::query("UPDATE exit_requests SET status = 'Approved', updated_at = now() WHERE id = $1")
            .bind(req.exit_request_id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;

        // Update employee status to Terminated
        sqlx::query("UPDATE employees SET status = 'terminated', updated_at = now() WHERE id = $1")
            .bind(employee_id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;

        // Kill active sessions
        sqlx::query("DELETE FROM sessions WHERE employee_id = $1")
            .bind(employee_id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;

        security::audit_append(&mut tx, Some(employee_id), "exit-offboarding", "terminate_employee", Some("exit_in_progress"), Some("terminated"))
            .await
            .map_err(internal)?;
    }

    tx.commit().await.map_err(internal)?;

    Ok(Json(()))
}

// ── CRUD - ACID Operations ──────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct CreateCandidateReq {
    pub name: String,
    pub email: String,
    pub onboarding_stage: String,
    pub mapped_equipment: String,
}

#[derive(Deserialize)]
pub struct CreateOnboardingTaskReq {
    pub employee_id: i64,
    pub task_name: String,
    pub department_mask: i32,
    pub status: String,
    pub dependency_id: Option<i64>,
    pub document_id: Option<i64>,
}

#[derive(Deserialize)]
pub struct UpdateOnboardingTaskReq {
    pub task_name: String,
    pub department_mask: i32,
    pub status: String,
    pub dependency_id: Option<i64>,
    pub document_id: Option<i64>,
}

#[derive(Deserialize)]
pub struct CreateSecureDocumentReq {
    pub employee_id: i64,
    pub title: String,
    pub document_type: String,
    pub file_hash: String,
}

#[derive(Deserialize)]
pub struct UpdateSecureDocumentReq {
    pub title: String,
    pub document_type: String,
    pub file_hash: String,
    pub signature: Option<String>,
    pub status: String,
}

#[derive(Deserialize)]
pub struct UpdateExitRequestReq {
    pub category: String,
    pub reason: String,
    pub last_working_day: String,
    pub status: String,
}

pub async fn create_candidate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateCandidateReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO candidates (name, email, onboarding_stage, mapped_equipment, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, now(), now()) RETURNING id"
    )
    .bind(&req.name)
    .bind(&req.email)
    .bind(&req.onboarding_stage)
    .bind(&req.mapped_equipment)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(id))
}

pub async fn update_candidate(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(req): Json<CreateCandidateReq>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE candidates SET name = $1, email = $2, onboarding_stage = $3, mapped_equipment = $4, updated_at = now() WHERE id = $5"
    )
    .bind(&req.name)
    .bind(&req.email)
    .bind(&req.onboarding_stage)
    .bind(&req.mapped_equipment)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(()))
}

pub async fn delete_candidate(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query("DELETE FROM candidates WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(()))
}

pub async fn create_onboarding_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateOnboardingTaskReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO onboarding_tasks (employee_id, task_name, department_mask, status, dependency_id, document_id, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, $6, now(), now()) RETURNING id"
    )
    .bind(req.employee_id)
    .bind(&req.task_name)
    .bind(req.department_mask)
    .bind(&req.status)
    .bind(req.dependency_id)
    .bind(req.document_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(id))
}

pub async fn update_onboarding_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(req): Json<UpdateOnboardingTaskReq>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE onboarding_tasks SET task_name = $1, department_mask = $2, status = $3, dependency_id = $4, document_id = $5, updated_at = now() WHERE id = $6"
    )
    .bind(&req.task_name)
    .bind(req.department_mask)
    .bind(&req.status)
    .bind(req.dependency_id)
    .bind(req.document_id)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(()))
}

pub async fn delete_onboarding_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query("DELETE FROM onboarding_tasks WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(()))
}

pub async fn create_secure_document(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateSecureDocumentReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO secure_documents (employee_id, title, document_type, file_hash, signature, signed_at, status, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, NULL, NULL, 'Draft', now(), now()) RETURNING id"
    )
    .bind(req.employee_id)
    .bind(&req.title)
    .bind(&req.document_type)
    .bind(&req.file_hash)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(id))
}

pub async fn update_secure_document(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(req): Json<UpdateSecureDocumentReq>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE secure_documents SET title = $1, document_type = $2, file_hash = $3, signature = $4, status = $5, updated_at = now() WHERE id = $6"
    )
    .bind(&req.title)
    .bind(&req.document_type)
    .bind(&req.file_hash)
    .bind(req.signature)
    .bind(&req.status)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(()))
}

pub async fn delete_secure_document(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query("DELETE FROM secure_documents WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(()))
}

pub async fn update_exit_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(req): Json<UpdateExitRequestReq>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE exit_requests SET category = $1, reason = $2, last_working_day = $3, status = $4, updated_at = now() WHERE id = $5"
    )
    .bind(&req.category)
    .bind(&req.reason)
    .bind(&req.last_working_day)
    .bind(&req.status)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(()))
}

pub async fn delete_exit_request(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    // Check target employee first
    let employee_id = sqlx::query_scalar::<_, i64>("SELECT employee_id FROM exit_requests WHERE id = $1")
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(internal)?;

    // Delete clearances and request
    sqlx::query("DELETE FROM exit_clearances WHERE exit_request_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    sqlx::query("DELETE FROM exit_requests WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    // Restore employee status to active if they were in offboarding mode
    sqlx::query("UPDATE employees SET status = 'active', updated_at = now() WHERE id = $1 AND status = 'exit_in_progress'")
        .bind(employee_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(()))
}

// ── Intern Handlers ──────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct HubInternDto {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub start_date: String,
    pub end_date: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Deserialize)]
pub struct CreateInternReq {
    pub name: String,
    pub email: String,
    pub start_date: String,
    pub end_date: String,
}

#[derive(Deserialize)]
pub struct UpdateInternReq {
    pub name: String,
    pub email: String,
    pub start_date: String,
    pub end_date: String,
    pub status: String,
}

#[derive(Serialize)]
pub struct HubConversionResultDto {
    pub employee_id: i64,
    pub employee_code: String,
}

pub async fn get_interns(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<HubInternDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let rows = sqlx::query(
        "SELECT id, name, email, start_date, end_date, status, created_at::text, updated_at::text FROM interns ORDER BY created_at DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| HubInternDto {
            id: r.get(0),
            name: r.get(1),
            email: r.get(2),
            start_date: r.get(3),
            end_date: r.get(4),
            status: r.get(5),
            created_at: r.get(6),
            updated_at: r.get(7),
        })
        .collect();

    Ok(Json(list))
}

pub async fn create_intern(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateInternReq>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    if req.name.trim().is_empty() || req.email.trim().is_empty() {
        return Err(blocked("Name and email are required"));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;

    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO interns (name, email, start_date, end_date, status, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, 'Interning', now(), now()) RETURNING id"
    )
    .bind(req.name.trim())
    .bind(req.email.trim())
    .bind(&req.start_date)
    .bind(&req.end_date)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(id), "people_integration", "create_intern", None, Some("Interning"))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(id))
}

pub async fn update_intern(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(req): Json<UpdateInternReq>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE interns SET name = $1, email = $2, start_date = $3, end_date = $4, status = $5, updated_at = now() WHERE id = $6"
    )
    .bind(req.name.trim())
    .bind(req.email.trim())
    .bind(&req.start_date)
    .bind(&req.end_date)
    .bind(&req.status)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(id), "people_integration", "update_intern", None, Some(&req.status))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(()))
}

pub async fn delete_intern(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query("DELETE FROM interns WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    security::audit_append(&mut tx, Some(id), "people_integration", "delete_intern", None, None)
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(()))
}

pub async fn convert_intern_to_employee(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<Json<HubConversionResultDto>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    // Load intern details
    let intern_row = sqlx::query("SELECT name, email, status FROM interns WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(internal)?;

    let (name, email, status) = match intern_row {
        Some(r) => (r.get::<String, _>(0), r.get::<String, _>(1), r.get::<String, _>(2)),
        None => return Err((StatusCode::NOT_FOUND, "Intern not found".to_string())),
    };

    if status == "Converted" {
        return Err(blocked("Intern already converted"));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;

    // Mark intern as converted
    sqlx::query("UPDATE interns SET status = 'Converted', updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    // Use a temporary placeholder code for the insert; update it after we get the BIGINT id
    let tmp_code = format!("EMP-TMP-{id}");
    let employee_id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO employees (employee_code, full_name, email, status, updated_at, clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask) \
         VALUES ($1, $2, $3, 'active', now(), 3, 1, 3, 1, 1, 1) RETURNING id"
    )
    .bind(&tmp_code)
    .bind(&name)
    .bind(&email)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    let employee_code = format!("EMP-{employee_id:04}");
    sqlx::query("UPDATE employees SET employee_code = $1 WHERE id = $2")
        .bind(&employee_code)
        .bind(employee_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    security::audit_append(&mut tx, Some(employee_id), "people_integration", "convert_intern", Some(&status), Some("Converted"))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    // SMTP Credential Delivery
    if let Ok(config) = crate::mailer::SmtpConfig::from_env() {
        // Run async Lettre delivery in a spawned task so we don't block API response
        let email_clone = email.clone();
        let name_clone = name.clone();
        let code_clone = employee_code.clone();
        tokio::spawn(async move {
            let _ = crate::mailer::send_credentials_email(&config, &email_clone, &name_clone, &code_clone).await;
        });
    } else {
        println!("[SMTP] Warning: SMTP env variables not fully configured. Generated credentials for {}: {}", name, employee_code);
    }

    Ok(Json(HubConversionResultDto {
        employee_id,
        employee_code,
    }))
}

