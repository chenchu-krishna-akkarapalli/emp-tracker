use crate::gates;
use crate::security;
use crate::AppState;
use axum::{
    extract::{Json, Path, State},
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};
use sqlx::Row;

type ApiError = (StatusCode, String);

#[derive(Serialize)]
pub struct RoleDto {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub is_system: bool,
    pub clearance_mask: i64,
    pub attendance_mask: i64,
    pub leave_clearance_mask: i64,
    pub shift_clearance_mask: i64,
    pub timesheet_clearance_mask: i64,
    pub payroll_clearance_mask: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize)]
pub struct EmployeeRoleDto {
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub role_id: Option<i64>,
    pub role_name: Option<String>,
    pub clearance_mask: i64,
    pub attendance_mask: i64,
    pub leave_clearance_mask: i64,
    pub shift_clearance_mask: i64,
    pub timesheet_clearance_mask: i64,
    pub payroll_clearance_mask: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateRoleReq {
    pub name: String,
    pub description: String,
    pub clearance_mask: i64,
    pub attendance_mask: i64,
    pub leave_clearance_mask: i64,
    pub shift_clearance_mask: i64,
    pub timesheet_clearance_mask: i64,
    pub payroll_clearance_mask: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateRoleReq {
    pub name: Option<String>,
    pub description: Option<String>,
    pub clearance_mask: i64,
    pub attendance_mask: i64,
    pub leave_clearance_mask: i64,
    pub shift_clearance_mask: i64,
    pub timesheet_clearance_mask: i64,
    pub payroll_clearance_mask: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssignRoleReq {
    pub employee_id: i64,
    pub role_id: i64,
}

fn internal<E: std::fmt::Display>(e: E) -> ApiError {
    (StatusCode::INTERNAL_SERVER_ERROR, format!("internal error: {e}"))
}

fn blocked<S: Into<String>>(msg: S) -> ApiError {
    (StatusCode::BAD_REQUEST, msg.into())
}

/// GET /api/v1/rbac/roles
pub async fn get_roles(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<RoleDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let rows = sqlx::query(
        "SELECT id, name, description, is_system, \
                clearance_mask, attendance_mask, leave_clearance_mask, \
                shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask, \
                created_at, updated_at \
         FROM roles ORDER BY is_system DESC, name"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let dtos = rows
        .into_iter()
        .map(|r| RoleDto {
            id: r.get::<i64, _>("id"),
            name: r.get::<String, _>("name"),
            description: r.get::<String, _>("description"),
            is_system: r.get::<bool, _>("is_system"),
            clearance_mask: r.get::<i64, _>("clearance_mask"),
            attendance_mask: r.get::<i64, _>("attendance_mask"),
            leave_clearance_mask: r.get::<i64, _>("leave_clearance_mask"),
            shift_clearance_mask: r.get::<i64, _>("shift_clearance_mask"),
            timesheet_clearance_mask: r.get::<i64, _>("timesheet_clearance_mask"),
            payroll_clearance_mask: r.get::<i64, _>("payroll_clearance_mask"),
            created_at: r.get::<chrono::DateTime<chrono::Utc>, _>("created_at").to_rfc3339(),
            updated_at: r.get::<chrono::DateTime<chrono::Utc>, _>("updated_at").to_rfc3339(),
        })
        .collect();

    Ok(Json(dtos))
}

/// POST /api/v1/rbac/roles
pub async fn create_role(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateRoleReq>,
) -> Result<Json<RoleDto>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    gates::check_len("name", &req.name, 50).map_err(blocked)?;
    gates::check_len("description", &req.description, 200).map_err(blocked)?;

    let name = gates::sanitize_text("name", &req.name).map_err(blocked)?;
    let description = gates::sanitize_text("description", &req.description).map_err(blocked)?;

    if name.trim().is_empty() {
        return Err(blocked("Role name must be 1-50 characters"));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;

    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO roles (name, description, is_system, clearance_mask, attendance_mask, \
                            leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, \
                            payroll_clearance_mask) \
         VALUES ($1, $2, false, $3, $4, $5, $6, $7, $8) RETURNING id"
    )
    .bind(name.trim())
    .bind(description.trim())
    .bind(req.clearance_mask)
    .bind(req.attendance_mask)
    .bind(req.leave_clearance_mask)
    .bind(req.shift_clearance_mask)
    .bind(req.timesheet_clearance_mask)
    .bind(req.payroll_clearance_mask)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| {
        if e.to_string().contains("unique") || e.to_string().contains("duplicate") {
            blocked("A role with this name already exists")
        } else {
            internal(e)
        }
    })?;

    let id_str = id.to_string();
    security::audit_append(
        &mut tx,
        Some(actor.employee_id),
        "rbac",
        "role.create",
        None,
        Some(&security::sha256_hex(&id_str)),
    )
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    let created_at = chrono::Utc::now().to_rfc3339();

    Ok(Json(RoleDto {
        id,
        name: name.trim().to_string(),
        description: description.trim().to_string(),
        is_system: false,
        clearance_mask: req.clearance_mask,
        attendance_mask: req.attendance_mask,
        leave_clearance_mask: req.leave_clearance_mask,
        shift_clearance_mask: req.shift_clearance_mask,
        timesheet_clearance_mask: req.timesheet_clearance_mask,
        payroll_clearance_mask: req.payroll_clearance_mask,
        created_at: created_at.clone(),
        updated_at: created_at,
    }))
}

/// PUT /api/v1/rbac/roles/{role_id}
pub async fn update_role(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(role_id): Path<i64>,
    Json(req): Json<UpdateRoleReq>,
) -> Result<Json<RoleDto>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let row_opt = sqlx::query("SELECT is_system FROM roles WHERE id = $1")
        .bind(role_id)
        .fetch_optional(&state.db)
        .await
        .map_err(internal)?;

    let row = row_opt.ok_or_else(|| (StatusCode::NOT_FOUND, "Role not found".to_string()))?;
    let is_system = row.get::<bool, _>("is_system");

    let name = match &req.name {
        Some(n) => {
            gates::check_len("name", n, 50).map_err(blocked)?;
            let sanitized = gates::sanitize_text("name", n).map_err(blocked)?;
            if sanitized.trim().is_empty() {
                return Err(blocked("Role name must be 1-50 characters"));
            }
            Some(sanitized.trim().to_string())
        }
        None => None,
    };

    let description = match &req.description {
        Some(d) => {
            gates::check_len("description", d, 200).map_err(blocked)?;
            let sanitized = gates::sanitize_text("description", d).map_err(blocked)?;
            Some(sanitized.trim().to_string())
        }
        None => None,
    };

    let mut tx = state.db.begin().await.map_err(internal)?;

    if is_system {
        // System roles: only masks can be updated
        sqlx::query(
            "UPDATE roles SET clearance_mask = $1, attendance_mask = $2, \
                             leave_clearance_mask = $3, shift_clearance_mask = $4, \
                             timesheet_clearance_mask = $5, payroll_clearance_mask = $6, \
                             updated_at = now() WHERE id = $7"
        )
        .bind(req.clearance_mask)
        .bind(req.attendance_mask)
        .bind(req.leave_clearance_mask)
        .bind(req.shift_clearance_mask)
        .bind(req.timesheet_clearance_mask)
        .bind(req.payroll_clearance_mask)
        .bind(role_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    } else {
        if let Some(ref n) = name {
            sqlx::query(
                "UPDATE roles SET name = $1 WHERE id = $2"
            )
            .bind(n)
            .bind(role_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                if e.to_string().contains("unique") || e.to_string().contains("duplicate") {
                    blocked("A role with this name already exists")
                } else {
                    internal(e)
                }
            })?;
        }

        if let Some(ref d) = description {
            sqlx::query(
                "UPDATE roles SET description = $1 WHERE id = $2"
            )
            .bind(d)
            .bind(role_id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        }

        sqlx::query(
            "UPDATE roles SET clearance_mask = $1, attendance_mask = $2, \
                             leave_clearance_mask = $3, shift_clearance_mask = $4, \
                             timesheet_clearance_mask = $5, payroll_clearance_mask = $6, \
                             updated_at = now() WHERE id = $7"
        )
        .bind(req.clearance_mask)
        .bind(req.attendance_mask)
        .bind(req.leave_clearance_mask)
        .bind(req.shift_clearance_mask)
        .bind(req.timesheet_clearance_mask)
        .bind(req.payroll_clearance_mask)
        .bind(role_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    }

    // Cascade update to all employees assigned to this role
    sqlx::query(
        "UPDATE employees SET clearance_mask = $1, attendance_mask = $2, \
                             leave_clearance_mask = $3, shift_clearance_mask = $4, \
                             timesheet_clearance_mask = $5, payroll_clearance_mask = $6, \
                             updated_at = now() WHERE role_id = $7"
    )
    .bind(req.clearance_mask)
    .bind(req.attendance_mask)
    .bind(req.leave_clearance_mask)
    .bind(req.shift_clearance_mask)
    .bind(req.timesheet_clearance_mask)
    .bind(req.payroll_clearance_mask)
    .bind(role_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    let id_str = role_id.to_string();
    security::audit_append(
        &mut tx,
        Some(actor.employee_id),
        "rbac",
        "role.update",
        None,
        Some(&security::sha256_hex(&id_str)),
    )
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    // Retrieve updated role details
    let row = sqlx::query(
        "SELECT id, name, description, is_system, \
                clearance_mask, attendance_mask, leave_clearance_mask, \
                shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask, \
                created_at, updated_at \
         FROM roles WHERE id = $1"
    )
    .bind(role_id)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;

    Ok(Json(RoleDto {
        id: row.get::<i64, _>("id"),
        name: row.get::<String, _>("name"),
        description: row.get::<String, _>("description"),
        is_system: row.get::<bool, _>("is_system"),
        clearance_mask: row.get::<i64, _>("clearance_mask"),
        attendance_mask: row.get::<i64, _>("attendance_mask"),
        leave_clearance_mask: row.get::<i64, _>("leave_clearance_mask"),
        shift_clearance_mask: row.get::<i64, _>("shift_clearance_mask"),
        timesheet_clearance_mask: row.get::<i64, _>("timesheet_clearance_mask"),
        payroll_clearance_mask: row.get::<i64, _>("payroll_clearance_mask"),
        created_at: row.get::<chrono::DateTime<chrono::Utc>, _>("created_at").to_rfc3339(),
        updated_at: row.get::<chrono::DateTime<chrono::Utc>, _>("updated_at").to_rfc3339(),
    }))
}

/// DELETE /api/v1/rbac/roles/{role_id}
pub async fn delete_role(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(role_id): Path<i64>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let row_opt = sqlx::query("SELECT is_system FROM roles WHERE id = $1")
        .bind(role_id)
        .fetch_optional(&state.db)
        .await
        .map_err(internal)?;

    let row = row_opt.ok_or_else(|| (StatusCode::NOT_FOUND, "Role not found".to_string()))?;
    let is_system = row.get::<bool, _>("is_system");

    if is_system {
        return Err(blocked("Cannot delete a built-in system role"));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;

    // Unassign all employees from this role first
    sqlx::query("UPDATE employees SET role_id = NULL WHERE role_id = $1")
        .bind(role_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    sqlx::query("DELETE FROM roles WHERE id = $1")
        .bind(role_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    let id_str = role_id.to_string();
    security::audit_append(
        &mut tx,
        Some(actor.employee_id),
        "rbac",
        "role.delete",
        Some(&security::sha256_hex(&id_str)),
        None,
    )
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(()))
}

/// POST /api/v1/rbac/assign
pub async fn assign_role(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<AssignRoleReq>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let role_opt = sqlx::query(
        "SELECT clearance_mask, attendance_mask, leave_clearance_mask, \
                shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask \
         FROM roles WHERE id = $1"
    )
    .bind(req.role_id)
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?;

    let role_row = role_opt.ok_or_else(|| (StatusCode::NOT_FOUND, "Role not found".to_string()))?;

    let clearance_mask = role_row.get::<i64, _>("clearance_mask");
    let attendance_mask = role_row.get::<i64, _>("attendance_mask");
    let leave_clearance_mask = role_row.get::<i64, _>("leave_clearance_mask");
    let shift_clearance_mask = role_row.get::<i64, _>("shift_clearance_mask");
    let timesheet_clearance_mask = role_row.get::<i64, _>("timesheet_clearance_mask");
    let payroll_clearance_mask = role_row.get::<i64, _>("payroll_clearance_mask");

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE employees SET role_id = $1, clearance_mask = $2, attendance_mask = $3, \
                             leave_clearance_mask = $4, shift_clearance_mask = $5, \
                             timesheet_clearance_mask = $6, payroll_clearance_mask = $7, \
                             updated_at = now() WHERE id = $8"
    )
    .bind(req.role_id)
    .bind(clearance_mask)
    .bind(attendance_mask)
    .bind(leave_clearance_mask)
    .bind(shift_clearance_mask)
    .bind(timesheet_clearance_mask)
    .bind(payroll_clearance_mask)
    .bind(req.employee_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    let hash_content = format!("{}:{}", req.employee_id, req.role_id);
    security::audit_append(
        &mut tx,
        Some(actor.employee_id),
        "rbac",
        "role.assign",
        None,
        Some(&security::sha256_hex(&hash_content)),
    )
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(()))
}

/// POST /api/v1/rbac/unassign/{employee_id}
pub async fn unassign_role(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(employee_id): Path<i64>,
) -> Result<Json<()>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let mut tx = state.db.begin().await.map_err(internal)?;

    sqlx::query(
        "UPDATE employees SET role_id = NULL, clearance_mask = 0, attendance_mask = 0, \
                             leave_clearance_mask = 0, shift_clearance_mask = 0, \
                             timesheet_clearance_mask = 0, payroll_clearance_mask = 0, \
                             updated_at = now() WHERE id = $1"
    )
    .bind(employee_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    let emp_id_str = employee_id.to_string();
    security::audit_append(
        &mut tx,
        Some(actor.employee_id),
        "rbac",
        "role.unassign",
        Some(&security::sha256_hex(&emp_id_str)),
        None,
    )
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    Ok(Json(()))
}

/// GET /api/v1/rbac/employees
pub async fn get_employees_with_roles(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<EmployeeRoleDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?;

    let rows = sqlx::query(
        "SELECT e.id, e.employee_code, e.full_name, e.role_id, r.name as role_name, \
                e.clearance_mask, e.attendance_mask, e.leave_clearance_mask, \
                e.shift_clearance_mask, e.timesheet_clearance_mask, e.payroll_clearance_mask \
         FROM employees e \
         LEFT JOIN roles r ON e.role_id = r.id \
         WHERE e.status = 'active' \
         ORDER BY e.employee_code"
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let dtos = rows
        .into_iter()
        .map(|r| EmployeeRoleDto {
            employee_id: r.get::<i64, _>("id"),
            employee_code: r.get::<String, _>("employee_code"),
            full_name: r.get::<String, _>("full_name"),
            role_id: r.get::<Option<i64>, _>("role_id"),
            role_name: r.get::<Option<String>, _>("role_name"),
            clearance_mask: r.get::<i64, _>("clearance_mask"),
            attendance_mask: r.get::<i64, _>("attendance_mask"),
            leave_clearance_mask: r.get::<i64, _>("leave_clearance_mask"),
            shift_clearance_mask: r.get::<i64, _>("shift_clearance_mask"),
            timesheet_clearance_mask: r.get::<i64, _>("timesheet_clearance_mask"),
            payroll_clearance_mask: r.get::<i64, _>("payroll_clearance_mask"),
        })
        .collect();

    Ok(Json(dtos))
}
