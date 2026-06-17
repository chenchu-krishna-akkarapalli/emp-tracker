use crate::gates;
use crate::security;
use crate::AppState;
use axum::{
    extract::{Json, State},
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};
use chrono::{NaiveDate, Duration, Datelike};
use std::collections::HashMap;

type ApiError = (StatusCode, String);

#[derive(Serialize)]
pub struct TaskDto {
    pub id: i64,
    pub name: String,
    pub is_billable: bool,
}

#[derive(Serialize)]
pub struct ProjectDto {
    pub id: i64,
    pub name: String,
    pub customer_name: String,
    pub tasks: Vec<TaskDto>,
}

#[derive(Serialize)]
pub struct TimesheetEntryDto {
    pub id: i64,
    pub employee_id: i64,
    pub task_id: i64,
    pub project_id: i64,
    pub project_name: String,
    pub task_name: String,
    pub date_string: String,
    pub hours: f64,
    pub notes: Option<String>,
    pub status: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitTimesheetEntry {
    pub task_id: i64,
    pub date_string: String,
    pub hours: f64,
    pub notes: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitWeekReq {
    pub start_date: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApproveWeekReq {
    pub employee_id: i64,
    pub start_date: String,
    pub approve: bool,
}

#[derive(Serialize)]
pub struct ProjectAggregateDto {
    pub project_id: i64,
    pub project_name: String,
    pub customer_name: String,
    pub total_hours: f64,
    pub total_cost: f64,
    pub is_billable: bool,
}

// Helper: Parse date and compute Monday/Sunday of its week
fn get_week_range(date_str: &str) -> Result<(String, String), ApiError> {
    let date = NaiveDate::parse_from_str(date_str, "%Y-%m-%d")
        .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid date format (expected YYYY-MM-DD)".to_string()))?;
    let day = date.weekday().num_days_from_monday();
    let monday = date - Duration::days(day as i64);
    let sunday = monday + Duration::days(6);
    Ok((monday.format("%Y-%m-%d").to_string(), sunday.format("%Y-%m-%d").to_string()))
}

// ── Endpoint Handlers ────────────────────────────────────────────────────────

pub async fn get_projects(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ProjectDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_LOG_HOURS, "TIMESHEET_LOG_HOURS")?;

    // Load projects that the worker is allocated to
    let project_rows = sqlx::query!(
        "SELECT p.id, p.name, p.customer_name \
         FROM projects p \
         JOIN project_allocations pa ON p.id = pa.project_id \
         WHERE pa.employee_id = $1 \
         ORDER BY p.name",
        actor.employee_id
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let mut projects = Vec::new();
    for p_row in project_rows {
        // Load tasks for this project
        let task_rows = sqlx::query!(
            "SELECT id, name, is_billable FROM project_tasks \
             WHERE project_id = $1 \
             ORDER BY name",
            p_row.id
        )
        .fetch_all(&state.db)
        .await
        .map_err(internal)?;

        let tasks = task_rows
            .into_iter()
            .map(|t| TaskDto {
                id: t.id,
                name: t.name,
                is_billable: t.is_billable == 1,
            })
            .collect();

        projects.push(ProjectDto {
            id: p_row.id,
            name: p_row.name,
            customer_name: p_row.customer_name,
            tasks,
        });
    }

    Ok(Json(projects))
}

pub async fn get_timesheet_entries(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Query(params): axum::extract::Query<HashMap<String, String>>,
) -> Result<Json<Vec<TimesheetEntryDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_LOG_HOURS, "TIMESHEET_LOG_HOURS")?;

    let start_date = params.get("start_date").ok_or_else(|| (StatusCode::BAD_REQUEST, "Missing start_date".to_string()))?;
    let end_date = params.get("end_date").ok_or_else(|| (StatusCode::BAD_REQUEST, "Missing end_date".to_string()))?;

    gates::check_len("start_date", start_date, 10).map_err(blocked)?;
    gates::check_len("end_date", end_date, 10).map_err(blocked)?;

    let rows = sqlx::query!(
        r#"
        SELECT t.id, t.employee_id, t.task_id, p.id as project_id, p.name as project_name, pt.name as task_name, t.date_string, t.hours, t.notes, t.status
        FROM timesheet_entries t
        JOIN project_tasks pt ON t.task_id = pt.id
        JOIN projects p ON pt.project_id = p.id
        WHERE t.employee_id = $1 AND t.date_string BETWEEN $2 AND $3
        ORDER BY t.date_string ASC, p.name ASC, pt.name ASC
        "#,
        actor.employee_id,
        start_date,
        end_date
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| TimesheetEntryDto {
            id: r.id,
            employee_id: r.employee_id,
            task_id: r.task_id,
            project_id: r.project_id,
            project_name: r.project_name,
            task_name: r.task_name,
            date_string: r.date_string,
            hours: r.hours,
            notes: r.notes,
            status: r.status,
        })
        .collect();

    Ok(Json(list))
}

pub async fn submit_timesheet_entry(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SubmitTimesheetEntry>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_LOG_HOURS, "TIMESHEET_LOG_HOURS")?;

    gates::check_len("date_string", &req.date_string, 10).map_err(blocked)?;
    let date_string = gates::sanitize_text("date_string", &req.date_string).map_err(blocked)?;

    let notes = if let Some(ref note) = req.notes {
        gates::check_len("notes", note, 200).map_err(blocked)?;
        Some(gates::sanitize_text("notes", note).map_err(blocked)?)
    } else {
        None
    };

    if req.hours <= 0.0 || req.hours > 24.0 {
        return Err(blocked("Blocked: Hours must be between 0.1 and 24.0".to_string()));
    }

    // 1. Project Allocation check
    let allocated = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM project_allocations pa \
         JOIN project_tasks pt ON pa.project_id = pt.project_id \
         WHERE pa.employee_id = $1 AND pt.id = $2"
    )
    .bind(actor.employee_id)
    .bind(req.task_id)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;

    if allocated == 0 {
        return Err((StatusCode::FORBIDDEN, "Access denied: Employee is not allocated to this project task".to_string()));
    }

    // 2. Week Lock / Immutability check
    let (mon, sun) = get_week_range(&date_string)?;
    let locked_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM timesheet_entries \
         WHERE employee_id = $1 AND date_string BETWEEN $2 AND $3 AND status != 'draft'"
    )
    .bind(actor.employee_id)
    .bind(&mon)
    .bind(&sun)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    if locked_count > 0 {
        return Err(blocked("Blocked: Timesheet week is submitted or approved/locked".to_string()));
    }

    // 3. Daily Hours Cap check (total <= 24.0 on that date)
    let sum_others = sqlx::query_scalar::<_, Option<f64>>(
        "SELECT SUM(hours) FROM timesheet_entries \
         WHERE employee_id = $1 AND date_string = $2 AND task_id != $3"
    )
    .bind(actor.employee_id)
    .bind(&date_string)
    .bind(req.task_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(None)
    .unwrap_or(0.0);

    if sum_others + req.hours > 24.0 {
        return Err(blocked(format!(
            "Blocked: Cannot log more than 24 hours on a single date. Already logged: {sum_others}h"
        )));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "INSERT INTO timesheet_entries (employee_id, task_id, date_string, hours, notes, status, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, 'draft', now(), now()) \
         ON CONFLICT(employee_id, task_id, date_string) DO UPDATE SET \
            hours = excluded.hours, \
            notes = excluded.notes, \
            status = 'draft', \
            updated_at = now()"
    )
    .bind(actor.employee_id)
    .bind(req.task_id)
    .bind(&date_string)
    .bind(req.hours)
    .bind(&notes)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    let task_id_str = req.task_id.to_string();
    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", "entry.submit", None, Some(&task_id_str))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json("Timesheet entry committed successfully".to_string()))
}

pub async fn submit_week(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SubmitWeekReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_LOG_HOURS, "TIMESHEET_LOG_HOURS")?;

    gates::check_len("start_date", &req.start_date, 10).map_err(blocked)?;
    let start_date = gates::sanitize_text("start_date", &req.start_date).map_err(blocked)?;
    let (mon, sun) = get_week_range(&start_date)?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    let updated = sqlx::query!(
        "UPDATE timesheet_entries SET status = 'submitted', updated_at = now() \
         WHERE employee_id = $1 AND date_string BETWEEN $2 AND $3 AND status = 'draft'",
        actor.employee_id,
        mon,
        sun
    )
    .execute(&mut *tx)
    .await
    .map_err(internal)?
    .rows_affected();

    if updated == 0 {
        return Err(blocked("No draft entries found in the specified week".to_string()));
    }

    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", "week.submit", None, Some(&mon))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(format!("Submitted {updated} entries for approval")))
}

pub async fn approve_week(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ApproveWeekReq>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_APPROVE_TIMESHEET, "TIMESHEET_APPROVE_TIMESHEET")?;

    gates::check_len("start_date", &req.start_date, 10).map_err(blocked)?;
    let start_date = gates::sanitize_text("start_date", &req.start_date).map_err(blocked)?;
    let (mon, sun) = get_week_range(&start_date)?;
    let next_status = if req.approve { "approved" } else { "rejected" };

    let mut tx = state.db.begin().await.map_err(internal)?;

    let updated = sqlx::query!(
        "UPDATE timesheet_entries SET status = $1, updated_at = now() \
         WHERE employee_id = $2 AND date_string BETWEEN $3 AND $4 AND status = 'submitted'",
        next_status,
        req.employee_id,
        mon,
        sun
    )
    .execute(&mut *tx)
    .await
    .map_err(internal)?
    .rows_affected();

    if updated == 0 {
        return Err(blocked("No submitted entries found for this employee in the specified week".to_string()));
    }

    let action = format!("week.{}", next_status);
    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", &action, Some(&req.employee_id.to_string()), Some(&mon))
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(format!("Successfully {next_status} {updated} timesheet entries")))
}

pub async fn get_billing_report(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Query(params): axum::extract::Query<HashMap<String, String>>,
) -> Result<Json<Vec<ProjectAggregateDto>>, ApiError> {
    let _actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&_actor, security::TIMESHEET_EXPORT_FINANCIALS, "TIMESHEET_EXPORT_FINANCIALS")?;

    let start_date = params.get("start_date").ok_or_else(|| (StatusCode::BAD_REQUEST, "Missing start_date".to_string()))?;
    let end_date = params.get("end_date").ok_or_else(|| (StatusCode::BAD_REQUEST, "Missing end_date".to_string()))?;

    gates::check_len("start_date", start_date, 10).map_err(blocked)?;
    gates::check_len("end_date", end_date, 10).map_err(blocked)?;

    let rows = sqlx::query!(
        r#"
        SELECT p.id as project_id, p.name as project_name, p.customer_name, pt.is_billable, SUM(t.hours) as "total_hours?", SUM(t.hours * pt.billing_rate) as "total_cost?"
        FROM timesheet_entries t
        JOIN project_tasks pt ON t.task_id = pt.id
        JOIN projects p ON pt.project_id = p.id
        WHERE t.date_string BETWEEN $1 AND $2 AND t.status = 'approved'
        GROUP BY p.id, pt.is_billable
        ORDER BY p.name ASC
        "#,
        start_date,
        end_date
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let aggregates = rows
        .into_iter()
        .map(|r| ProjectAggregateDto {
            project_id: r.project_id,
            project_name: r.project_name,
            customer_name: r.customer_name,
            is_billable: r.is_billable == 1,
            total_hours: r.total_hours.unwrap_or(0.0),
            total_cost: r.total_cost.unwrap_or(0.0),
        })
        .collect();

    Ok(Json(aggregates))
}

// ── Project / Task / Checklist administration (MANAGE_PROJECTS) ───────────────
// Mirrors the native commands in src-tauri/src/modules/timesheets.rs. Runtime
// sqlx (no compile-time .sqlx cache needed). Every mutation is ACID + audited.

use axum::extract::Path;

#[derive(Serialize)]
pub struct ManagedTaskDto {
    pub id: i64,
    pub project_id: i64,
    pub name: String,
    pub is_billable: bool,
    pub billing_rate: f64,
    pub checklist_total: i64,
    pub checklist_done: i64,
}

#[derive(Serialize)]
pub struct ManagedProjectDto {
    pub id: i64,
    pub name: String,
    pub customer_name: String,
    pub allocation_count: i64,
    pub tasks: Vec<ManagedTaskDto>,
}

#[derive(Serialize)]
pub struct AllocationMemberDto {
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub allocated: bool,
}

#[derive(Serialize)]
pub struct ChecklistItemDto {
    pub id: i64,
    pub task_id: i64,
    pub label: String,
    pub is_done: bool,
    pub position: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectInput {
    pub name: String,
    pub customer_name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllocationInput {
    pub employee_id: i64,
    pub allocate: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskInput {
    pub name: String,
    pub is_billable: bool,
    pub billing_rate: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChecklistItemInput {
    pub label: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToggleChecklistInput {
    pub is_done: bool,
}

pub async fn get_managed_projects(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ManagedProjectDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_MANAGE_PROJECTS, "TIMESHEET_MANAGE_PROJECTS")?;

    let project_rows = sqlx::query_as::<_, (i64, String, String, i64)>(
        "SELECT p.id, p.name, p.customer_name, \
                (SELECT COUNT(*) FROM project_allocations pa WHERE pa.project_id = p.id) \
         FROM projects p ORDER BY p.name",
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let mut projects = Vec::new();
    for (pid, name, customer, allocs) in project_rows {
        let task_rows = sqlx::query_as::<_, (i64, i64, String, i32, f64, i64, i64)>(
            "SELECT t.id, t.project_id, t.name, t.is_billable, t.billing_rate, \
                    (SELECT COUNT(*) FROM task_checklist_items c WHERE c.task_id = t.id), \
                    (SELECT COUNT(*) FROM task_checklist_items c WHERE c.task_id = t.id AND c.is_done = 1) \
             FROM project_tasks t WHERE t.project_id = $1 ORDER BY t.name",
        )
        .bind(pid)
        .fetch_all(&state.db)
        .await
        .map_err(internal)?;

        let tasks = task_rows
            .into_iter()
            .map(|(id, project_id, tname, billable, rate, total, done)| ManagedTaskDto {
                id,
                project_id,
                name: tname,
                is_billable: billable == 1,
                billing_rate: rate,
                checklist_total: total,
                checklist_done: done,
            })
            .collect();

        projects.push(ManagedProjectDto {
            id: pid,
            name,
            customer_name: customer,
            allocation_count: allocs,
            tasks,
        });
    }
    Ok(Json(projects))
}

pub async fn create_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ProjectInput>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_MANAGE_PROJECTS, "TIMESHEET_MANAGE_PROJECTS")?;

    let name = gates::sanitize_text("name", &req.name).map_err(blocked)?;
    let customer = gates::sanitize_text("customer_name", &req.customer_name).map_err(blocked)?;
    if name.trim().is_empty() || customer.trim().is_empty() {
        return Err(blocked("Project name and customer are required".to_string()));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO projects (name, customer_name, created_at, updated_at) VALUES ($1, $2, now(), now()) RETURNING id",
    )
    .bind(name.trim())
    .bind(customer.trim())
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;
    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", "project.create", None, Some(&id.to_string()))
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json(id))
}

pub async fn update_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<ProjectInput>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_MANAGE_PROJECTS, "TIMESHEET_MANAGE_PROJECTS")?;

    let name = gates::sanitize_text("name", &req.name).map_err(blocked)?;
    let customer = gates::sanitize_text("customer_name", &req.customer_name).map_err(blocked)?;
    if name.trim().is_empty() || customer.trim().is_empty() {
        return Err(blocked("Project name and customer are required".to_string()));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    let rows = sqlx::query("UPDATE projects SET name = $1, customer_name = $2, updated_at = now() WHERE id = $3")
        .bind(name.trim())
        .bind(customer.trim())
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?
        .rows_affected();
    if rows == 0 {
        return Err((StatusCode::NOT_FOUND, "Project not found".to_string()));
    }
    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", "project.update", None, Some(&id.to_string()))
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json("Project updated".to_string()))
}

pub async fn delete_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_MANAGE_PROJECTS, "TIMESHEET_MANAGE_PROJECTS")?;

    let logged = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM timesheet_entries t JOIN project_tasks pt ON t.task_id = pt.id WHERE pt.project_id = $1",
    )
    .bind(id)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;
    if logged > 0 {
        return Err(blocked(format!("Cannot delete: {logged} timesheet entries reference this project's tasks")));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    let rows = sqlx::query("DELETE FROM projects WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?
        .rows_affected();
    if rows == 0 {
        return Err((StatusCode::NOT_FOUND, "Project not found".to_string()));
    }
    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", "project.delete", Some(&id.to_string()), None)
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json("Project deleted".to_string()))
}

pub async fn get_project_roster(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<i64>,
) -> Result<Json<Vec<AllocationMemberDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_MANAGE_PROJECTS, "TIMESHEET_MANAGE_PROJECTS")?;

    let rows = sqlx::query_as::<_, (i64, String, String, bool)>(
        "SELECT e.id, e.employee_code, e.full_name, \
                EXISTS(SELECT 1 FROM project_allocations pa WHERE pa.project_id = $1 AND pa.employee_id = e.id) \
         FROM employees e WHERE e.status = 'active' ORDER BY e.employee_code",
    )
    .bind(project_id)
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|(employee_id, employee_code, full_name, allocated)| AllocationMemberDto {
            employee_id,
            employee_code,
            full_name,
            allocated,
        })
        .collect();
    Ok(Json(list))
}

pub async fn set_project_allocation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<i64>,
    Json(req): Json<AllocationInput>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_MANAGE_PROJECTS, "TIMESHEET_MANAGE_PROJECTS")?;

    let mut tx = state.db.begin().await.map_err(internal)?;
    if req.allocate {
        sqlx::query("INSERT INTO project_allocations (project_id, employee_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(project_id)
            .bind(req.employee_id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
    } else {
        sqlx::query("DELETE FROM project_allocations WHERE project_id = $1 AND employee_id = $2")
            .bind(project_id)
            .bind(req.employee_id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
    }
    let action = if req.allocate { "project.allocate" } else { "project.deallocate" };
    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", action, Some(&project_id.to_string()), Some(&req.employee_id.to_string()))
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json("Allocation updated".to_string()))
}

pub async fn create_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project_id): Path<i64>,
    Json(req): Json<TaskInput>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_MANAGE_PROJECTS, "TIMESHEET_MANAGE_PROJECTS")?;

    let name = gates::sanitize_text("name", &req.name).map_err(blocked)?;
    if name.trim().is_empty() {
        return Err(blocked("Task name is required".to_string()));
    }
    if req.billing_rate < 0.0 {
        return Err(blocked("Billing rate cannot be negative".to_string()));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO project_tasks (project_id, name, is_billable, billing_rate, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, now(), now()) RETURNING id",
    )
    .bind(project_id)
    .bind(name.trim())
    .bind(req.is_billable as i32)
    .bind(req.billing_rate)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;
    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", "task.create", None, Some(&id.to_string()))
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json(id))
}

pub async fn update_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<TaskInput>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_MANAGE_PROJECTS, "TIMESHEET_MANAGE_PROJECTS")?;

    let name = gates::sanitize_text("name", &req.name).map_err(blocked)?;
    if name.trim().is_empty() {
        return Err(blocked("Task name is required".to_string()));
    }
    if req.billing_rate < 0.0 {
        return Err(blocked("Billing rate cannot be negative".to_string()));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    let rows = sqlx::query("UPDATE project_tasks SET name = $1, is_billable = $2, billing_rate = $3, updated_at = now() WHERE id = $4")
        .bind(name.trim())
        .bind(req.is_billable as i32)
        .bind(req.billing_rate)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?
        .rows_affected();
    if rows == 0 {
        return Err((StatusCode::NOT_FOUND, "Task not found".to_string()));
    }
    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", "task.update", None, Some(&id.to_string()))
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json("Task updated".to_string()))
}

pub async fn delete_task(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_MANAGE_PROJECTS, "TIMESHEET_MANAGE_PROJECTS")?;

    let logged = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM timesheet_entries WHERE task_id = $1")
        .bind(id)
        .fetch_one(&state.db)
        .await
        .map_err(internal)?;
    if logged > 0 {
        return Err(blocked(format!("Cannot delete: {logged} timesheet entries reference this task")));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    let rows = sqlx::query("DELETE FROM project_tasks WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?
        .rows_affected();
    if rows == 0 {
        return Err((StatusCode::NOT_FOUND, "Task not found".to_string()));
    }
    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", "task.delete", Some(&id.to_string()), None)
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json("Task deleted".to_string()))
}

pub async fn get_task_checklist(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<i64>,
) -> Result<Json<Vec<ChecklistItemDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_LOG_HOURS, "TIMESHEET_LOG_HOURS")?;

    let rows = sqlx::query_as::<_, (i64, i64, String, i32, i64)>(
        "SELECT id, task_id, label, is_done, position FROM task_checklist_items WHERE task_id = $1 ORDER BY position, id",
    )
    .bind(task_id)
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|(id, task_id, label, is_done, position)| ChecklistItemDto {
            id,
            task_id,
            label,
            is_done: is_done == 1,
            position,
        })
        .collect();
    Ok(Json(list))
}

pub async fn add_checklist_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(task_id): Path<i64>,
    Json(req): Json<ChecklistItemInput>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_MANAGE_PROJECTS, "TIMESHEET_MANAGE_PROJECTS")?;

    let label = gates::sanitize_text("label", &req.label).map_err(blocked)?;
    if label.trim().is_empty() {
        return Err(blocked("Checklist item label is required".to_string()));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    let next_pos = sqlx::query_scalar::<_, i32>(
        "SELECT COALESCE(MAX(position), 0) + 1 FROM task_checklist_items WHERE task_id = $1",
    )
    .bind(task_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO task_checklist_items (task_id, label, is_done, position, created_at, updated_at) \
         VALUES ($1, $2, 0, $3, now(), now()) RETURNING id",
    )
    .bind(task_id)
    .bind(label.trim())
    .bind(next_pos)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;
    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", "checklist.add", Some(&task_id.to_string()), Some(&id.to_string()))
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json(id))
}

pub async fn toggle_checklist_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<ToggleChecklistInput>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_LOG_HOURS, "TIMESHEET_LOG_HOURS")?;

    let mut tx = state.db.begin().await.map_err(internal)?;
    let rows = sqlx::query("UPDATE task_checklist_items SET is_done = $1, updated_at = now() WHERE id = $2")
        .bind(req.is_done as i32)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?
        .rows_affected();
    if rows == 0 {
        return Err((StatusCode::NOT_FOUND, "Checklist item not found".to_string()));
    }
    let action = if req.is_done { "checklist.complete" } else { "checklist.reopen" };
    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", action, None, Some(&id.to_string()))
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json("Checklist item updated".to_string()))
}

pub async fn delete_checklist_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_timesheet_clearance(&actor, security::TIMESHEET_MANAGE_PROJECTS, "TIMESHEET_MANAGE_PROJECTS")?;

    let mut tx = state.db.begin().await.map_err(internal)?;
    let rows = sqlx::query("DELETE FROM task_checklist_items WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?
        .rows_affected();
    if rows == 0 {
        return Err((StatusCode::NOT_FOUND, "Checklist item not found".to_string()));
    }
    security::audit_append(&mut tx, Some(actor.employee_id), "timesheets", "checklist.delete", Some(&id.to_string()), None)
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json("Checklist item deleted".to_string()))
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
