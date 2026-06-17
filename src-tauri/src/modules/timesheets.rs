//! Module `timesheets` — Timesheets & Billable Hours tracking engine.
use crate::auth::{enforce_timesheets, TimesheetClearance, SessionState};
use crate::middleware::{aegis, FieldKind, RequestCtx};
use crate::storage::{audit_append, Db};
use rusqlite::{Connection, Params};
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;
use chrono::{NaiveDate, Duration, Datelike};
use uuid::Uuid;

#[derive(Serialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct TaskDto {
    pub id: i64,
    pub name: String,
    pub is_billable: bool,
}

#[derive(Serialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct ProjectDto {
    pub id: i64,
    pub name: String,
    pub customer_name: String,
    pub tasks: Vec<TaskDto>,
}

#[derive(Serialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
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

#[derive(Deserialize, TS, Clone)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct SubmitTimesheetEntry {
    pub task_id: i64,
    pub date_string: String,
    pub hours: f64,
    pub notes: Option<String>,
}

#[derive(Serialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct ProjectAggregateDto {
    pub project_id: i64,
    pub project_name: String,
    pub customer_name: String,
    pub total_hours: f64,
    pub total_cost: f64,
    pub is_billable: bool,
}

// Helper: Parse date and compute Monday/Sunday of its week
fn get_week_range(date_str: &str) -> Result<(String, String), String> {
    let date = NaiveDate::parse_from_str(date_str, "%Y-%m-%d")
        .map_err(|_| "Invalid date format (expected YYYY-MM-DD)".to_string())?;
    let day = date.weekday().num_days_from_monday();
    let monday = date - Duration::days(day as i64);
    let sunday = monday + Duration::days(6);
    Ok((monday.format("%Y-%m-%d").to_string(), sunday.format("%Y-%m-%d").to_string()))
}

// ── IPC Command Handlers ─────────────────────────────────────────────────────

#[tauri::command]
pub fn get_projects(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<ProjectDto>, String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::LOG_HOURS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // Load projects that the worker is allocated to
    let mut stmt = conn
        .prepare(
            "SELECT p.id, p.name, p.customer_name \
             FROM projects p \
             JOIN project_allocations pa ON p.id = pa.project_id \
             WHERE pa.employee_id = ?1 \
             ORDER BY p.name",
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let mut rows = stmt
        .query([actor.employee_id])
        .map_err(|e| format!("storage error: {e}"))?;

    let mut projects = Vec::new();
    while let Some(row) = rows.next().map_err(|e| format!("storage error: {e}"))? {
        let p_id: i64 = row.get(0).map_err(|e| e.to_string())?;
        let p_name: String = row.get(1).map_err(|e| e.to_string())?;
        let cust_name: String = row.get(2).map_err(|e| e.to_string())?;

        // Load tasks for this project
        let mut t_stmt = conn
            .prepare(
                "SELECT id, name, is_billable FROM project_tasks \
                 WHERE project_id = ?1 \
                 ORDER BY name",
            )
            .map_err(|e| format!("storage error: {e}"))?;

        let mut t_rows = t_stmt
            .query([p_id])
            .map_err(|e| format!("storage error: {e}"))?;

        let mut tasks = Vec::new();
        while let Some(t_row) = t_rows.next().map_err(|e| format!("storage error: {e}"))? {
            tasks.push(TaskDto {
                id: t_row.get(0).map_err(|e| e.to_string())?,
                name: t_row.get(1).map_err(|e| e.to_string())?,
                is_billable: t_row.get::<_, i64>(2).map_err(|e| e.to_string())? == 1,
            });
        }

        projects.push(ProjectDto {
            id: p_id,
            name: p_name,
            customer_name: cust_name,
            tasks,
        });
    }

    Ok(projects)
}

#[tauri::command]
pub fn get_timesheet_entries(
    start_date: String,
    end_date: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<TimesheetEntryDto>, String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::LOG_HOURS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // AEGIS validation gates
    let mut ctx = RequestCtx::new("get_timesheet_entries")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("start_date", start_date, 10, FieldKind::FreeText)
        .field("end_date", end_date, 10, FieldKind::FreeText);
    aegis().inspect(&mut ctx)?;

    let start_date = ctx.take("start_date");
    let end_date = ctx.take("end_date");

    let mut stmt = conn
        .prepare(
            "SELECT t.id, t.employee_id, t.task_id, p.id, p.name, pt.name, t.date_string, t.hours, t.notes, t.status \
             FROM timesheet_entries t \
             JOIN project_tasks pt ON t.task_id = pt.id \
             JOIN projects p ON pt.project_id = p.id \
             WHERE t.employee_id = ?1 AND t.date_string BETWEEN ?2 AND ?3 \
             ORDER BY t.date_string ASC, p.name ASC, pt.name ASC",
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let mut rows = stmt
        .query(rusqlite::params![actor.employee_id, start_date, end_date])
        .map_err(|e| format!("storage error: {e}"))?;

    let mut list = Vec::new();
    while let Some(row) = rows.next().map_err(|e| format!("storage error: {e}"))? {
        list.push(TimesheetEntryDto {
            id: row.get(0).map_err(|e| e.to_string())?,
            employee_id: row.get(1).map_err(|e| e.to_string())?,
            task_id: row.get(2).map_err(|e| e.to_string())?,
            project_id: row.get(3).map_err(|e| e.to_string())?,
            project_name: row.get(4).map_err(|e| e.to_string())?,
            task_name: row.get(5).map_err(|e| e.to_string())?,
            date_string: row.get(6).map_err(|e| e.to_string())?,
            hours: row.get(7).map_err(|e| e.to_string())?,
            notes: row.get(8).map_err(|e| e.to_string())?,
            status: row.get(9).map_err(|e| e.to_string())?,
        });
    }

    Ok(list)
}

#[tauri::command]
pub fn submit_timesheet_entry(
    req: SubmitTimesheetEntry,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<String, String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::LOG_HOURS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // AEGIS validation gates
    let mut ctx = RequestCtx::new("submit_timesheet_entry")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("task_id", req.task_id.to_string(), 50, FieldKind::FreeText)
        .field("date_string", req.date_string.clone(), 10, FieldKind::FreeText);
    
    if let Some(ref note) = req.notes {
        ctx = ctx.field("notes", note.clone(), 200, FieldKind::FreeText);
    }
    aegis().inspect(&mut ctx)?;

    let task_id = ctx.take("task_id").parse::<i64>().map_err(|_| "Invalid task_id format".to_string())?;
    let date_string = ctx.take("date_string");
    let notes = if req.notes.is_some() { Some(ctx.take("notes")) } else { None };

    if req.hours <= 0.0 || req.hours > 24.0 {
        return Err("Blocked: Hours must be between 0.1 and 24.0".to_string());
    }

    // 1. Project Allocation check
    let allocated: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM project_allocations pa \
             JOIN project_tasks pt ON pa.project_id = pt.project_id \
             WHERE pa.employee_id = ?1 AND pt.id = ?2",
            rusqlite::params![actor.employee_id, task_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("storage error: {e}"))?;

    if allocated == 0 {
        return Err("Access denied: Employee is not allocated to this project task".to_string());
    }

    // 2. Week Lock / Immutability check
    let (mon, sun) = get_week_range(&date_string)?;
    let locked_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM timesheet_entries \
             WHERE employee_id = ?1 AND date_string BETWEEN ?2 AND ?3 AND status != 'draft'",
            rusqlite::params![actor.employee_id, mon, sun],
            |r| r.get(0),
        )
        .unwrap_or(0);

    if locked_count > 0 {
        return Err("Blocked: Timesheet week is submitted or approved/locked".to_string());
    }

    // 3. Daily Hours Cap check (total <= 24.0 on that date)
    let sum_others: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(hours), 0.0) FROM timesheet_entries \
             WHERE employee_id = ?1 AND date_string = ?2 AND task_id != ?3",
            rusqlite::params![actor.employee_id, date_string, task_id],
            |r| r.get(0),
        )
        .unwrap_or(0.0);

    if sum_others + req.hours > 24.0 {
        return Err(format!(
            "Blocked: Cannot log more than 24 hours on a single date. Already logged: {sum_others}h"
        ));
    }

    // Upsert entry
    let now = chrono::Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO timesheet_entries (employee_id, task_id, date_string, hours, notes, status, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, 'draft', ?6, ?6) \
         ON CONFLICT(employee_id, task_id, date_string) DO UPDATE SET \
            hours = excluded.hours, \
            notes = excluded.notes, \
            updated_at = excluded.updated_at",
        rusqlite::params![actor.employee_id, task_id, date_string, req.hours, notes, now],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    audit_append(&conn, Some(actor.employee_id), "timesheets", "entry.submit", None, Some(&task_id.to_string()))?;

    Ok("Timesheet entry committed successfully".to_string())
}

#[tauri::command]
pub fn submit_week(
    start_date: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<String, String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::LOG_HOURS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let (mon, sun) = get_week_range(&start_date)?;

    let updated = conn.execute(
        "UPDATE timesheet_entries SET status = 'submitted', updated_at = ?1 \
         WHERE employee_id = ?2 AND date_string BETWEEN ?3 AND ?4 AND status = 'draft'",
        rusqlite::params![chrono::Utc::now().to_rfc3339(), actor.employee_id, mon, sun],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    if updated == 0 {
        return Err("No draft entries found in the specified week".to_string());
    }

    audit_append(&conn, Some(actor.employee_id), "timesheets", "week.submit", None, Some(&mon))?;

    Ok(format!("Submitted {updated} entries for approval"))
}

#[tauri::command]
pub fn approve_week(
    employee_id: i64,
    start_date: String,
    approve: bool,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<String, String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::APPROVE_TIMESHEET)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let (mon, sun) = get_week_range(&start_date)?;
    let next_status = if approve { "approved" } else { "rejected" };

    let updated = conn.execute(
        "UPDATE timesheet_entries SET status = ?1, updated_at = ?2 \
         WHERE employee_id = ?3 AND date_string BETWEEN ?4 AND ?5 AND status = 'submitted'",
        rusqlite::params![next_status, chrono::Utc::now().to_rfc3339(), employee_id, mon, sun],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    if updated == 0 {
        return Err("No submitted entries found for this employee in the specified week".to_string());
    }

    audit_append(&conn, Some(actor.employee_id), "timesheets", &format!("week.{}", next_status), Some(&employee_id.to_string()), Some(&mon))?;

    Ok(format!("Successfully {next_status} {updated} timesheet entries"))
}

#[tauri::command]
pub fn get_billing_report(
    start_date: String,
    end_date: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<ProjectAggregateDto>, String> {
    let _actor = enforce_timesheets(&session, TimesheetClearance::EXPORT_FINANCIALS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let mut stmt = conn
        .prepare(
            "SELECT p.id, p.name, p.customer_name, pt.is_billable, SUM(t.hours), SUM(t.hours * pt.billing_rate) \
             FROM timesheet_entries t \
             JOIN project_tasks pt ON t.task_id = pt.id \
             JOIN projects p ON pt.project_id = p.id \
             WHERE t.date_string BETWEEN ?1 AND ?2 AND t.status = 'approved' \
             GROUP BY p.id, pt.is_billable \
             ORDER BY p.name ASC",
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let mut rows = stmt
        .query(rusqlite::params![start_date, end_date])
        .map_err(|e| format!("storage error: {e}"))?;

    let mut aggregates = Vec::new();
    while let Some(row) = rows.next().map_err(|e| format!("storage error: {e}"))? {
        aggregates.push(ProjectAggregateDto {
            project_id: row.get(0).map_err(|e| e.to_string())?,
            project_name: row.get(1).map_err(|e| e.to_string())?,
            customer_name: row.get(2).map_err(|e| e.to_string())?,
            is_billable: row.get::<_, i64>(3).map_err(|e| e.to_string())? == 1,
            total_hours: row.get(4).map_err(|e| e.to_string())?,
            total_cost: row.get(5).map_err(|e| e.to_string())?,
        });
    }

    Ok(aggregates)
}

// ── Project / Task / Checklist administration ─────────────────────────────────
// Manager surface (TimesheetClearance::MANAGE_PROJECTS). `get_projects` above is
// the *worker* view (only allocated projects); `get_managed_projects` is the
// admin view (every project + every task + allocation count). All mutations are
// ACID (data + audit in one transaction) per AEGIS G7.

fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

#[derive(Serialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct ManagedTaskDto {
    pub id: i64,
    pub project_id: i64,
    pub name: String,
    pub is_billable: bool,
    pub billing_rate: f64,
    pub checklist_total: i64,
    pub checklist_done: i64,
}

#[derive(Serialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct ManagedProjectDto {
    pub id: i64,
    pub name: String,
    pub customer_name: String,
    pub allocation_count: i64,
    pub tasks: Vec<ManagedTaskDto>,
}

#[derive(Serialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct AllocationMemberDto {
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub allocated: bool,
}

#[derive(Serialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct ChecklistItemDto {
    pub id: i64,
    pub task_id: i64,
    pub label: String,
    pub is_done: bool,
    pub position: i64,
}

#[tauri::command]
pub fn get_managed_projects(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<ManagedProjectDto>, String> {
    enforce_timesheets(&session, TimesheetClearance::MANAGE_PROJECTS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let mut p_stmt = conn
        .prepare(
            "SELECT p.id, p.name, p.customer_name, \
                    (SELECT COUNT(*) FROM project_allocations pa WHERE pa.project_id = p.id) \
             FROM projects p ORDER BY p.name",
        )
        .map_err(|e| format!("storage error: {e}"))?;

    struct ProjRow { id: i64, name: String, customer: String, allocs: i64 }
    let proj_rows = p_stmt
        .query_map([], |r| {
            Ok(ProjRow { id: r.get(0)?, name: r.get(1)?, customer: r.get(2)?, allocs: r.get(3)? })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let mut projects = Vec::new();
    for p in proj_rows {
        let mut t_stmt = conn
            .prepare(
                "SELECT t.id, t.project_id, t.name, t.is_billable, t.billing_rate, \
                        (SELECT COUNT(*) FROM task_checklist_items c WHERE c.task_id = t.id), \
                        (SELECT COUNT(*) FROM task_checklist_items c WHERE c.task_id = t.id AND c.is_done = 1) \
                 FROM project_tasks t WHERE t.project_id = ?1 ORDER BY t.name",
            )
            .map_err(|e| format!("storage error: {e}"))?;
        let tasks = t_stmt
            .query_map([p.id], |r| {
                Ok(ManagedTaskDto {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    name: r.get(2)?,
                    is_billable: r.get::<_, i64>(3)? == 1,
                    billing_rate: r.get(4)?,
                    checklist_total: r.get(5)?,
                    checklist_done: r.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        projects.push(ManagedProjectDto {
            id: p.id,
            name: p.name,
            customer_name: p.customer,
            allocation_count: p.allocs,
            tasks,
        });
    }
    Ok(projects)
}

#[tauri::command]
pub fn create_project(
    name: String,
    customer_name: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::MANAGE_PROJECTS)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let mut ctx = RequestCtx::new("create_project")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("name", name, 255, FieldKind::FreeText)
        .field("customer_name", customer_name, 255, FieldKind::FreeText);
    aegis().inspect(&mut ctx)?;
    let name = ctx.take("name");
    let customer_name = ctx.take("customer_name");
    if name.trim().is_empty() || customer_name.trim().is_empty() {
        return Err("Project name and customer are required".to_string());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO projects (name, customer_name, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
        rusqlite::params![name.trim(), customer_name.trim(), now()],
    )
    .map_err(|e| format!("storage error: {e}"))?;
    let id = tx.last_insert_rowid();
    audit_append(&tx, Some(actor.employee_id), "timesheets", "project.create", None, Some(&id.to_string()))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub fn update_project(
    id: i64,
    name: String,
    customer_name: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::MANAGE_PROJECTS)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let mut ctx = RequestCtx::new("update_project")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("name", name, 255, FieldKind::FreeText)
        .field("customer_name", customer_name, 255, FieldKind::FreeText);
    aegis().inspect(&mut ctx)?;
    let name = ctx.take("name");
    let customer_name = ctx.take("customer_name");
    if name.trim().is_empty() || customer_name.trim().is_empty() {
        return Err("Project name and customer are required".to_string());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let rows = tx
        .execute(
            "UPDATE projects SET name = ?1, customer_name = ?2, updated_at = ?3 WHERE id = ?4",
            rusqlite::params![name.trim(), customer_name.trim(), now(), id],
        )
        .map_err(|e| format!("storage error: {e}"))?;
    if rows == 0 {
        return Err("Project not found".to_string());
    }
    audit_append(&tx, Some(actor.employee_id), "timesheets", "project.update", None, Some(&id.to_string()))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_project(id: i64, db: State<Db>, session: State<SessionState>) -> Result<(), String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::MANAGE_PROJECTS)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // Guard: do not delete a project that already has logged time — ON DELETE
    // CASCADE on tasks would erase the timesheet history with it.
    let logged: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM timesheet_entries t \
             JOIN project_tasks pt ON t.task_id = pt.id WHERE pt.project_id = ?1",
            [id],
            |r| r.get(0),
        )
        .map_err(|e| format!("storage error: {e}"))?;
    if logged > 0 {
        return Err(format!("Cannot delete: {logged} timesheet entries reference this project's tasks"));
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let rows = tx
        .execute("DELETE FROM projects WHERE id = ?1", [id])
        .map_err(|e| format!("storage error: {e}"))?;
    if rows == 0 {
        return Err("Project not found".to_string());
    }
    audit_append(&tx, Some(actor.employee_id), "timesheets", "project.delete", Some(&id.to_string()), None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn get_project_roster(
    project_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<AllocationMemberDto>, String> {
    enforce_timesheets(&session, TimesheetClearance::MANAGE_PROJECTS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT e.id, e.employee_code, e.full_name, \
                    EXISTS(SELECT 1 FROM project_allocations pa WHERE pa.project_id = ?1 AND pa.employee_id = e.id) \
             FROM employees e WHERE e.status = 'active' ORDER BY e.employee_code",
        )
        .map_err(|e| format!("storage error: {e}"))?;
    let rows = stmt
        .query_map([project_id], |r| {
            Ok(AllocationMemberDto {
                employee_id: r.get(0)?,
                employee_code: r.get(1)?,
                full_name: r.get(2)?,
                allocated: r.get::<_, i64>(3)? == 1,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut list = Vec::new();
    for r in rows {
        list.push(r.map_err(|e| e.to_string())?);
    }
    Ok(list)
}

#[tauri::command]
pub fn set_project_allocation(
    project_id: i64,
    employee_id: i64,
    allocate: bool,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::MANAGE_PROJECTS)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    if allocate {
        tx.execute(
            "INSERT OR IGNORE INTO project_allocations (project_id, employee_id) VALUES (?1, ?2)",
            rusqlite::params![project_id, employee_id],
        )
        .map_err(|e| format!("storage error: {e}"))?;
    } else {
        tx.execute(
            "DELETE FROM project_allocations WHERE project_id = ?1 AND employee_id = ?2",
            rusqlite::params![project_id, employee_id],
        )
        .map_err(|e| format!("storage error: {e}"))?;
    }
    let action = if allocate { "project.allocate" } else { "project.deallocate" };
    audit_append(
        &tx,
        Some(actor.employee_id),
        "timesheets",
        action,
        Some(&project_id.to_string()),
        Some(&employee_id.to_string()),
    )?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn create_task(
    project_id: i64,
    name: String,
    is_billable: bool,
    billing_rate: f64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::MANAGE_PROJECTS)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let mut ctx = RequestCtx::new("create_task")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("name", name, 255, FieldKind::FreeText);
    aegis().inspect(&mut ctx)?;
    let name = ctx.take("name");
    if name.trim().is_empty() {
        return Err("Task name is required".to_string());
    }
    if billing_rate < 0.0 {
        return Err("Billing rate cannot be negative".to_string());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO project_tasks (project_id, name, is_billable, billing_rate, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        rusqlite::params![project_id, name.trim(), is_billable as i64, billing_rate, now()],
    )
    .map_err(|e| format!("storage error: {e}"))?;
    let id = tx.last_insert_rowid();
    audit_append(&tx, Some(actor.employee_id), "timesheets", "task.create", None, Some(&id.to_string()))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub fn update_task(
    id: i64,
    name: String,
    is_billable: bool,
    billing_rate: f64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::MANAGE_PROJECTS)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let mut ctx = RequestCtx::new("update_task")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("name", name, 255, FieldKind::FreeText);
    aegis().inspect(&mut ctx)?;
    let name = ctx.take("name");
    if name.trim().is_empty() {
        return Err("Task name is required".to_string());
    }
    if billing_rate < 0.0 {
        return Err("Billing rate cannot be negative".to_string());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let rows = tx
        .execute(
            "UPDATE project_tasks SET name = ?1, is_billable = ?2, billing_rate = ?3, updated_at = ?4 WHERE id = ?5",
            rusqlite::params![name.trim(), is_billable as i64, billing_rate, now(), id],
        )
        .map_err(|e| format!("storage error: {e}"))?;
    if rows == 0 {
        return Err("Task not found".to_string());
    }
    audit_append(&tx, Some(actor.employee_id), "timesheets", "task.update", None, Some(&id.to_string()))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_task(id: i64, db: State<Db>, session: State<SessionState>) -> Result<(), String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::MANAGE_PROJECTS)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let logged: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM timesheet_entries WHERE task_id = ?1",
            [id],
            |r| r.get(0),
        )
        .map_err(|e| format!("storage error: {e}"))?;
    if logged > 0 {
        return Err(format!("Cannot delete: {logged} timesheet entries reference this task"));
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let rows = tx
        .execute("DELETE FROM project_tasks WHERE id = ?1", [id])
        .map_err(|e| format!("storage error: {e}"))?;
    if rows == 0 {
        return Err("Task not found".to_string());
    }
    audit_append(&tx, Some(actor.employee_id), "timesheets", "task.delete", Some(&id.to_string()), None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

// ── Task checklists ───────────────────────────────────────────────────────────

#[tauri::command]
pub fn get_task_checklist(
    task_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<ChecklistItemDto>, String> {
    // Readable by any worker who can log hours (they tick items as they work).
    enforce_timesheets(&session, TimesheetClearance::LOG_HOURS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT id, task_id, label, is_done, position FROM task_checklist_items \
             WHERE task_id = ?1 ORDER BY position, id",
        )
        .map_err(|e| format!("storage error: {e}"))?;
    let rows = stmt
        .query_map([task_id], |r| {
            Ok(ChecklistItemDto {
                id: r.get(0)?,
                task_id: r.get(1)?,
                label: r.get(2)?,
                is_done: r.get::<_, i64>(3)? == 1,
                position: r.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;
    let mut list = Vec::new();
    for r in rows {
        list.push(r.map_err(|e| e.to_string())?);
    }
    Ok(list)
}

#[tauri::command]
pub fn add_checklist_item(
    task_id: i64,
    label: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::MANAGE_PROJECTS)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let mut ctx = RequestCtx::new("add_checklist_item")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("label", label, 255, FieldKind::FreeText);
    aegis().inspect(&mut ctx)?;
    let label = ctx.take("label");
    if label.trim().is_empty() {
        return Err("Checklist item label is required".to_string());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let next_pos: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM task_checklist_items WHERE task_id = ?1",
            [task_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("storage error: {e}"))?;
    tx.execute(
        "INSERT INTO task_checklist_items (task_id, label, is_done, position, created_at, updated_at) \
         VALUES (?1, ?2, 0, ?3, ?4, ?4)",
        rusqlite::params![task_id, label.trim(), next_pos, now()],
    )
    .map_err(|e| format!("storage error: {e}"))?;
    let id = tx.last_insert_rowid();
    audit_append(&tx, Some(actor.employee_id), "timesheets", "checklist.add", Some(&task_id.to_string()), Some(&id.to_string()))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub fn toggle_checklist_item(
    id: i64,
    is_done: bool,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    // Any worker can tick items off as work progresses.
    let actor = enforce_timesheets(&session, TimesheetClearance::LOG_HOURS)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let rows = tx
        .execute(
            "UPDATE task_checklist_items SET is_done = ?1, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![is_done as i64, now(), id],
        )
        .map_err(|e| format!("storage error: {e}"))?;
    if rows == 0 {
        return Err("Checklist item not found".to_string());
    }
    let action = if is_done { "checklist.complete" } else { "checklist.reopen" };
    audit_append(&tx, Some(actor.employee_id), "timesheets", action, None, Some(&id.to_string()))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_checklist_item(id: i64, db: State<Db>, session: State<SessionState>) -> Result<(), String> {
    let actor = enforce_timesheets(&session, TimesheetClearance::MANAGE_PROJECTS)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let rows = tx
        .execute("DELETE FROM task_checklist_items WHERE id = ?1", [id])
        .map_err(|e| format!("storage error: {e}"))?;
    if rows == 0 {
        return Err("Checklist item not found".to_string());
    }
    audit_append(&tx, Some(actor.employee_id), "timesheets", "checklist.delete", Some(&id.to_string()), None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}
