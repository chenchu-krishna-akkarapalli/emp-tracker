//! Module `rbac` — Role-Based Access Control with hybrid sync.
//! Implements PLAYBOOK_RBAC_SECURITY Tasks 1-3: role CRUD, permission matrix,
//! employee assignment with cascading mask updates.
//! Guard: MANAGER_REVIEW from ESS space — only HR admins manage roles.

use crate::auth::{enforce_rbac, EssAccess, SessionState};
use crate::storage::{audit_append, sha256_hex, Db};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct RoleDto {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub is_system: bool,
    pub clearance_mask: u32,
    pub attendance_mask: u32,
    pub leave_clearance_mask: u32,
    pub shift_clearance_mask: u32,
    pub timesheet_clearance_mask: u32,
    pub payroll_clearance_mask: u32,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct EmployeeRoleDto {
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub role_id: Option<i64>,
    pub role_name: Option<String>,
    pub clearance_mask: u32,
    pub attendance_mask: u32,
    pub leave_clearance_mask: u32,
    pub shift_clearance_mask: u32,
    pub timesheet_clearance_mask: u32,
    pub payroll_clearance_mask: u32,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct CreateRoleReq {
    pub name: String,
    pub description: String,
    pub clearance_mask: u32,
    pub attendance_mask: u32,
    pub leave_clearance_mask: u32,
    pub shift_clearance_mask: u32,
    pub timesheet_clearance_mask: u32,
    pub payroll_clearance_mask: u32,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct UpdateRoleReq {
    pub role_id: i64,
    pub name: Option<String>,
    pub description: Option<String>,
    pub clearance_mask: u32,
    pub attendance_mask: u32,
    pub leave_clearance_mask: u32,
    pub shift_clearance_mask: u32,
    pub timesheet_clearance_mask: u32,
    pub payroll_clearance_mask: u32,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct AssignRoleReq {
    pub employee_id: i64,
    pub role_id: i64,
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

#[tauri::command]
pub fn list_roles(db: State<Db>, session: State<SessionState>) -> Result<Vec<RoleDto>, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare(
            "SELECT id, name, description, is_system, clearance_mask, attendance_mask,
                    leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask,
                    payroll_clearance_mask, created_at, updated_at
             FROM roles ORDER BY is_system DESC, name",
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let rows = stmt
        .query_map([], |r| {
            Ok(RoleDto {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                is_system: r.get::<_, i64>(3)? != 0,
                clearance_mask: r.get::<_, i64>(4)? as u32,
                attendance_mask: r.get::<_, i64>(5)? as u32,
                leave_clearance_mask: r.get::<_, i64>(6)? as u32,
                shift_clearance_mask: r.get::<_, i64>(7)? as u32,
                timesheet_clearance_mask: r.get::<_, i64>(8)? as u32,
                payroll_clearance_mask: r.get::<_, i64>(9)? as u32,
                created_at: r.get(10)?,
                updated_at: r.get(11)?,
            })
        })
        .map_err(|e| format!("storage error: {e}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("storage error: {e}"))
}

#[tauri::command]
pub fn create_role(
    req: CreateRoleReq,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<RoleDto, String> {
    let actor = enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    if req.name.trim().is_empty() || req.name.len() > 50 {
        return Err("Role name must be 1-50 characters".to_string());
    }

    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let ts = now();

    conn.execute(
        "INSERT INTO roles (name, description, is_system, clearance_mask, attendance_mask,
                            leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask,
                            payroll_clearance_mask, created_at, updated_at)
         VALUES (?1, ?2, 0, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![
            req.name.trim(),
            req.description.trim(),
            req.clearance_mask as i64,
            req.attendance_mask as i64,
            req.leave_clearance_mask as i64,
            req.shift_clearance_mask as i64,
            req.timesheet_clearance_mask as i64,
            req.payroll_clearance_mask as i64,
            ts,
        ],
    )
    .map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            "A role with this name already exists".to_string()
        } else {
            format!("storage error: {e}")
        }
    })?;

    let id = conn.last_insert_rowid();

    audit_append(
        &conn,
        Some(actor.employee_id),
        "rbac",
        "role.create",
        None,
        Some(&sha256_hex(&id.to_string())),
    )?;

    Ok(RoleDto {
        id,
        name: req.name.trim().to_string(),
        description: req.description.trim().to_string(),
        is_system: false,
        clearance_mask: req.clearance_mask,
        attendance_mask: req.attendance_mask,
        leave_clearance_mask: req.leave_clearance_mask,
        shift_clearance_mask: req.shift_clearance_mask,
        timesheet_clearance_mask: req.timesheet_clearance_mask,
        payroll_clearance_mask: req.payroll_clearance_mask,
        created_at: ts.clone(),
        updated_at: ts,
    })
}

#[tauri::command]
pub fn update_role(
    req: UpdateRoleReq,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<RoleDto, String> {
    let actor = enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let is_system: bool = conn
        .query_row(
            "SELECT is_system FROM roles WHERE id = ?1",
            [&req.role_id],
            |r| r.get::<_, i64>(0).map(|v| v != 0),
        )
        .map_err(|_| "Role not found".to_string())?;

    let ts = now();
    let name = req.name.as_deref().map(|n| n.trim());
    let desc = req.description.as_deref().map(|d| d.trim());

    if is_system {
        // System roles: only masks can be updated, not name/description
        conn.execute(
            "UPDATE roles SET clearance_mask = ?1, attendance_mask = ?2,
                    leave_clearance_mask = ?3, shift_clearance_mask = ?4,
                    timesheet_clearance_mask = ?5, payroll_clearance_mask = ?6,
                    updated_at = ?7 WHERE id = ?8",
            params![
                req.clearance_mask as i64,
                req.attendance_mask as i64,
                req.leave_clearance_mask as i64,
                req.shift_clearance_mask as i64,
                req.timesheet_clearance_mask as i64,
                req.payroll_clearance_mask as i64,
                ts,
                req.role_id,
            ],
        )
        .map_err(|e| format!("storage error: {e}"))?;
    } else {
        let final_name = name.unwrap_or("");
        let final_desc = desc.unwrap_or("");
        if !final_name.is_empty() && final_name.len() > 50 {
            return Err("Role name must be 1-50 characters".to_string());
        }
        conn.execute(
            "UPDATE roles SET
                    name = CASE WHEN ?1 = '' THEN name ELSE ?1 END,
                    description = CASE WHEN ?2 = '' THEN description ELSE ?2 END,
                    clearance_mask = ?3, attendance_mask = ?4,
                    leave_clearance_mask = ?5, shift_clearance_mask = ?6,
                    timesheet_clearance_mask = ?7, payroll_clearance_mask = ?8,
                    updated_at = ?9 WHERE id = ?10",
            params![
                final_name,
                final_desc,
                req.clearance_mask as i64,
                req.attendance_mask as i64,
                req.leave_clearance_mask as i64,
                req.shift_clearance_mask as i64,
                req.timesheet_clearance_mask as i64,
                req.payroll_clearance_mask as i64,
                ts,
                req.role_id,
            ],
        )
        .map_err(|e| format!("storage error: {e}"))?;
    }

    // Cascade: update all employees assigned to this role
    conn.execute(
        "UPDATE employees SET
                clearance_mask = ?1, attendance_mask = ?2,
                leave_clearance_mask = ?3, shift_clearance_mask = ?4,
                timesheet_clearance_mask = ?5, payroll_clearance_mask = ?6,
                updated_at = ?7 WHERE role_id = ?8",
        params![
            req.clearance_mask as i64,
            req.attendance_mask as i64,
            req.leave_clearance_mask as i64,
            req.shift_clearance_mask as i64,
            req.timesheet_clearance_mask as i64,
            req.payroll_clearance_mask as i64,
            ts,
            req.role_id,
        ],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    audit_append(
        &conn,
        Some(actor.employee_id),
        "rbac",
        "role.update",
        None,
        Some(&sha256_hex(&req.role_id.to_string())),
    )?;

    // Re-read to return clean state
    conn.query_row(
        "SELECT id, name, description, is_system, clearance_mask, attendance_mask,
                leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask,
                payroll_clearance_mask, created_at, updated_at
         FROM roles WHERE id = ?1",
        [&req.role_id],
        |r| {
            Ok(RoleDto {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                is_system: r.get::<_, i64>(3)? != 0,
                clearance_mask: r.get::<_, i64>(4)? as u32,
                attendance_mask: r.get::<_, i64>(5)? as u32,
                leave_clearance_mask: r.get::<_, i64>(6)? as u32,
                shift_clearance_mask: r.get::<_, i64>(7)? as u32,
                timesheet_clearance_mask: r.get::<_, i64>(8)? as u32,
                payroll_clearance_mask: r.get::<_, i64>(9)? as u32,
                created_at: r.get(10)?,
                updated_at: r.get(11)?,
            })
        },
    )
    .map_err(|e| format!("storage error: {e}"))
}

#[tauri::command]
pub fn delete_role(
    role_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // Check system status
    let is_system: i64 = conn
        .query_row(
            "SELECT is_system FROM roles WHERE id = ?1",
            [role_id],
            |r| r.get(0),
        )
        .map_err(|_| "Role not found".to_string())?;

    if is_system != 0 {
        return Err("Blocked (workflow): system roles cannot be deleted".to_string());
    }

    conn.execute("DELETE FROM roles WHERE id = ?1", [role_id])
        .map_err(|e| format!("storage error: {e}"))?;

    audit_append(
        &conn,
        Some(actor.employee_id),
        "rbac",
        "role.delete",
        Some(&sha256_hex(&role_id.to_string())),
        None,
    )?;

    Ok(())
}

#[tauri::command]
pub fn assign_role(
    req: AssignRoleReq,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // Read role masks
    let role = conn
        .query_row(
            "SELECT clearance_mask, attendance_mask, leave_clearance_mask,
                    shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask
             FROM roles WHERE id = ?1",
            [req.role_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            },
        )
        .map_err(|_| "Role not found".to_string())?;

    let ts = now();
    conn.execute(
        "UPDATE employees SET role_id = ?1, clearance_mask = ?2, attendance_mask = ?3,
                leave_clearance_mask = ?4, shift_clearance_mask = ?5,
                timesheet_clearance_mask = ?6, payroll_clearance_mask = ?7,
                updated_at = ?8 WHERE id = ?9",
        params![
            req.role_id, role.0, role.1, role.2, role.3, role.4, role.5, ts, req.employee_id
        ],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    audit_append(
        &conn,
        Some(actor.employee_id),
        "rbac",
        "role.assign",
        None,
        Some(&sha256_hex(&format!("{}:{}", req.employee_id, req.role_id))),
    )?;

    Ok(())
}

#[tauri::command]
pub fn unassign_role(
    employee_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let ts = now();
    conn.execute(
        "UPDATE employees SET role_id = NULL, clearance_mask = 0, attendance_mask = 0,
                leave_clearance_mask = 0, shift_clearance_mask = 0,
                timesheet_clearance_mask = 0, payroll_clearance_mask = 0,
                updated_at = ?1 WHERE id = ?2",
        params![ts, employee_id],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    audit_append(
        &conn,
        Some(actor.employee_id),
        "rbac",
        "role.unassign",
        Some(&sha256_hex(&employee_id.to_string())),
        None,
    )?;

    Ok(())
}

#[tauri::command]
pub fn get_employees_with_roles(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<EmployeeRoleDto>, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare(
            "SELECT e.id, e.employee_code, e.full_name, e.role_id, r.name,
                    e.clearance_mask, e.attendance_mask, e.leave_clearance_mask,
                    e.shift_clearance_mask, e.timesheet_clearance_mask, e.payroll_clearance_mask
             FROM employees e
             LEFT JOIN roles r ON e.role_id = r.id
             WHERE e.status = 'active'
             ORDER BY e.employee_code",
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let rows = stmt
        .query_map([], |r| {
            Ok(EmployeeRoleDto {
                employee_id: r.get(0)?,
                employee_code: r.get(1)?,
                full_name: r.get(2)?,
                role_id: r.get(3)?,
                role_name: r.get(4)?,
                clearance_mask: r.get::<_, i64>(5)? as u32,
                attendance_mask: r.get::<_, i64>(6)? as u32,
                leave_clearance_mask: r.get::<_, i64>(7)? as u32,
                shift_clearance_mask: r.get::<_, i64>(8)? as u32,
                timesheet_clearance_mask: r.get::<_, i64>(9)? as u32,
                payroll_clearance_mask: r.get::<_, i64>(10)? as u32,
            })
        })
        .map_err(|e| format!("storage error: {e}"))?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("storage error: {e}"))
}
