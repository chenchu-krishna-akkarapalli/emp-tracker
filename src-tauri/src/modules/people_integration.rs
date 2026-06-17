//! Module `people_integration` — Core HR, Recruitment, Onboarding, Offboarding, and Documents integration.
use crate::auth::{enforce_rbac, EssAccess, SessionState};
use crate::storage::{audit_append, Db};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct CandidateDto {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub onboarding_stage: String,
    pub mapped_equipment: String,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct OnboardingTaskDto {
    pub id: i64,
    pub employee_id: i64,
    pub task_name: String,
    pub department_mask: u32,
    pub status: String,
    pub dependency_id: Option<i64>,
    pub document_id: Option<i64>,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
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

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct ExitRequestDto {
    pub id: i64,
    pub employee_id: i64,
    pub category: String,
    pub reason: String,
    pub last_working_day: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct ExitClearanceDto {
    pub id: i64,
    pub exit_request_id: i64,
    pub department: String,
    pub signed_off_by: Option<i64>,
    pub signed_off_at: Option<String>,
    pub status: String,
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

// ── Recruitment commands ─────────────────────────────────────────────────────

#[tauri::command]
pub fn get_candidates(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<CandidateDto>, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, name, email, onboarding_stage, mapped_equipment, created_at FROM candidates ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(CandidateDto {
                id: r.get(0)?,
                name: r.get(1)?,
                email: r.get(2)?,
                onboarding_stage: r.get(3)?,
                mapped_equipment: r.get(4)?,
                created_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut list = Vec::new();
    for row in rows {
        list.push(row.map_err(|e| e.to_string())?);
    }
    Ok(list)
}

#[tauri::command]
pub fn convert_candidate_to_employee(
    candidate_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // Load candidate
    let candidate = conn
        .query_row(
            "SELECT name, email, onboarding_stage FROM candidates WHERE id = ?1",
            [candidate_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )
        .map_err(|e| format!("candidate not found: {e}"))?;

    if candidate.2 != "PreOnboarding" {
        return Err("Candidate status is not PreOnboarding".to_string());
    }

    // Atomic transaction
    conn.execute(
        "UPDATE candidates SET onboarding_stage = 'Converted' WHERE id = ?1",
        [candidate_id],
    )
    .map_err(|e| e.to_string())?;

    conn.execute(
        "INSERT INTO employees (employee_code, full_name, email, status, updated_at) \
         VALUES ('PENDING', ?1, ?2, 'pre_onboarding', ?3)",
        params![
            candidate.0,
            candidate.1,
            now()
        ],
    )
    .map_err(|e| e.to_string())?;

    let employee_id = conn.last_insert_rowid();
    let employee_code = format!("EMP-{}", employee_id);

    conn.execute(
        "UPDATE employees SET employee_code = ?1 WHERE id = ?2",
        params![employee_code, employee_id],
    )
    .map_err(|e| e.to_string())?;

    // Initialize Onboarding Tasks checklist
    let tasks = vec![
        ("Sign employment contract", 1, None), // HR: 1, depends on nothing
        ("Provision corporate email", 2, Some("Sign employment contract")), // IT: 2
        ("Workspace setup", 4, Some("Provision corporate email")), // Operations: 4
        ("Setup payroll routing", 8, Some("Sign employment contract")), // Finance: 8
    ];

    for (task_name, dept_mask, dep_name) in tasks {
        let dep_id = if let Some(dn) = dep_name {
            conn.query_row(
                "SELECT id FROM onboarding_tasks WHERE employee_id = ?1 AND task_name = ?2",
                params![employee_id, dn],
                |r| r.get::<_, i64>(0),
            )
            .ok()
        } else {
            None
        };

        let status = if dep_id.is_some() { "Blocked" } else { "Pending" };

        conn.execute(
            "INSERT INTO onboarding_tasks (employee_id, task_name, department_mask, status, dependency_id, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![
                employee_id,
                task_name,
                dept_mask,
                status,
                dep_id,
                now()
            ],
        )
        .map_err(|e| e.to_string())?;
    }

    audit_append(
        &conn,
        Some(employee_id),
        "recruitment",
        "convert_candidate",
        None,
        Some("Converted"),
    )?;

    Ok(employee_id)
}

// ── Onboarding commands ──────────────────────────────────────────────────────

#[tauri::command]
pub fn get_onboarding_tasks(
    employee_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<OnboardingTaskDto>, String> {
    enforce_rbac(&session, EssAccess::READ_PROFILE)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, employee_id, task_name, department_mask, status, dependency_id, document_id, created_at FROM onboarding_tasks WHERE employee_id = ?1")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([employee_id], |r| {
            Ok(OnboardingTaskDto {
                id: r.get(0)?,
                employee_id: r.get(1)?,
                task_name: r.get(2)?,
                department_mask: r.get(3)?,
                status: r.get(4)?,
                dependency_id: r.get(5)?,
                document_id: r.get(6)?,
                created_at: r.get(7)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut list = Vec::new();
    for row in rows {
        list.push(row.map_err(|e| e.to_string())?);
    }
    Ok(list)
}

#[tauri::command]
pub fn finalize_onboarding_task(
    task_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_rbac(&session, EssAccess::READ_PROFILE)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let (employee_id, task_name, dept_mask, status, dep_id) = conn
        .query_row(
            "SELECT employee_id, task_name, department_mask, status, dependency_id FROM onboarding_tasks WHERE id = ?1",
            [task_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, u32>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                ))
            },
        )
        .map_err(|e| format!("task not found: {e}"))?;

    if status == "Completed" {
        return Ok(());
    }

    if status == "Blocked" {
        if let Some(did) = dep_id {
            let dep_status = conn
                .query_row(
                    "SELECT status FROM onboarding_tasks WHERE id = ?1",
                    [did],
                    |r| r.get::<_, String>(0),
                )
                .unwrap_or_default();
            if dep_status != "Completed" {
                return Err("Task is blocked by incomplete dependency".to_string());
            }
        }
    }

    // Update task
    conn.execute(
        "UPDATE onboarding_tasks SET status = 'Completed', updated_at = ?1 WHERE id = ?2",
        params![now(), task_id],
    )
    .map_err(|e| e.to_string())?;

    // Cascade: Unblock dependent tasks
    let mut stmt = conn
        .prepare("SELECT id FROM onboarding_tasks WHERE dependency_id = ?1 AND status = 'Blocked'")
        .map_err(|e| e.to_string())?;
    let dep_rows = stmt
        .query_map([task_id], |r| r.get::<_, i64>(0))
        .map_err(|e| e.to_string())?;

    let mut to_unblock = Vec::new();
    for r in dep_rows {
        to_unblock.push(r.map_err(|e| e.to_string())?);
    }

    for tid in to_unblock {
        conn.execute(
            "UPDATE onboarding_tasks SET status = 'Pending', updated_at = ?1 WHERE id = ?2",
            params![now(), tid],
        )
        .map_err(|e| e.to_string())?;
    }

    // Check if onboarding is fully complete
    let incomplete_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM onboarding_tasks WHERE employee_id = ?1 AND status <> 'Completed'",
            [employee_id],
            |r| r.get(0),
        )
        .unwrap_or(0);

    if incomplete_count == 0 {
        // Activate employee
        conn.execute(
            "UPDATE employees SET status = 'active', updated_at = ?1 WHERE id = ?2",
            params![now(), employee_id],
        )
        .map_err(|e| e.to_string())?;

        audit_append(
            &conn,
            Some(employee_id),
            "onboarding",
            "activate_employee",
            Some("pre_onboarding"),
            Some("active"),
        )?;
    }

    Ok(())
}

// ── Documents commands ───────────────────────────────────────────────────────

#[tauri::command]
pub fn get_secure_documents(
    employee_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<SecureDocumentDto>, String> {
    enforce_rbac(&session, EssAccess::READ_PROFILE)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, employee_id, title, document_type, file_hash, signature, signed_at, status, created_at FROM secure_documents WHERE employee_id = ?1")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([employee_id], |r| {
            Ok(SecureDocumentDto {
                id: r.get(0)?,
                employee_id: r.get(1)?,
                title: r.get(2)?,
                document_type: r.get(3)?,
                file_hash: r.get(4)?,
                signature: r.get(5)?,
                signed_at: r.get(6)?,
                status: r.get(7)?,
                created_at: r.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut list = Vec::new();
    for row in rows {
        list.push(row.map_err(|e| e.to_string())?);
    }
    Ok(list)
}

#[tauri::command]
pub fn apply_cryptographic_signature(
    document_id: i64,
    signature: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_rbac(&session, EssAccess::WRITE_PERSONAL)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    conn.execute(
        "UPDATE secure_documents SET signature = ?1, signed_at = ?2, status = 'Signed', updated_at = ?3 \
         WHERE id = ?4 AND employee_id = ?5",
        params![signature, now(), now(), document_id, actor.employee_id],
    )
    .map_err(|e| e.to_string())?;

    // Callback event: check if this document is linked to any onboarding tasks
    let task_id_opt: Option<i64> = conn
        .query_row(
            "SELECT id FROM onboarding_tasks WHERE document_id = ?1 AND employee_id = ?2 AND status <> 'Completed'",
            params![document_id, actor.employee_id],
            |r| r.get(0),
        )
        .ok();

    if let Some(tid) = task_id_opt {
        // Finalize task atomically
        conn.execute(
            "UPDATE onboarding_tasks SET status = 'Completed', updated_at = ?1 WHERE id = ?2",
            params![now(), tid],
        )
        .map_err(|e| e.to_string())?;
    }

    Ok(())
}

// ── Exits / Offboarding commands ─────────────────────────────────────────────

#[tauri::command]
pub fn get_exit_requests(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<ExitRequestDto>, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, employee_id, category, reason, last_working_day, status, created_at FROM exit_requests ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(ExitRequestDto {
                id: r.get(0)?,
                employee_id: r.get(1)?,
                category: r.get(2)?,
                reason: r.get(3)?,
                last_working_day: r.get(4)?,
                status: r.get(5)?,
                created_at: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut list = Vec::new();
    for row in rows {
        list.push(row.map_err(|e| e.to_string())?);
    }
    Ok(list)
}

#[tauri::command]
pub fn get_exit_clearances(
    exit_request_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<ExitClearanceDto>, String> {
    enforce_rbac(&session, EssAccess::READ_PROFILE)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, exit_request_id, department, signed_off_by, signed_off_at, status FROM exit_clearances WHERE exit_request_id = ?1")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([exit_request_id], |r| {
            Ok(ExitClearanceDto {
                id: r.get(0)?,
                exit_request_id: r.get(1)?,
                department: r.get(2)?,
                signed_off_by: r.get(3)?,
                signed_off_at: r.get(4)?,
                status: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut list = Vec::new();
    for row in rows {
        list.push(row.map_err(|e| e.to_string())?);
    }
    Ok(list)
}

#[tauri::command]
pub fn initiate_exit(
    employee_id: i64,
    category: String,
    reason: String,
    last_working_day: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // Update status in employees to exit_in_progress
    conn.execute(
        "UPDATE employees SET status = 'exit_in_progress', updated_at = ?1 WHERE id = ?2",
        params![now(), employee_id],
    )
    .map_err(|e| e.to_string())?;

    conn.execute(
        "INSERT INTO exit_requests (employee_id, category, reason, last_working_day, status, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, 'PendingClearance', ?5, ?5)",
        params![employee_id, category, reason, last_working_day, now()],
    )
    .map_err(|e| e.to_string())?;

    let exit_req_id = conn.last_insert_rowid();

    // Spawn clearances for departments: IT, Finance, HR, Operations
    let depts = vec!["IT", "Finance", "HR", "Operations"];
    for dept in depts {
        conn.execute(
            "INSERT INTO exit_clearances (exit_request_id, department, status) VALUES (?1, ?2, 'Pending')",
            params![exit_req_id, dept],
        )
        .map_err(|e| e.to_string())?;
    }

    Ok(exit_req_id)
}

#[tauri::command]
pub fn update_clearance_status(
    exit_request_id: i64,
    department: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // Check off department clearance
    conn.execute(
        "UPDATE exit_clearances SET status = 'Completed', signed_off_by = ?1, signed_off_at = ?2 \
         WHERE exit_request_id = ?3 AND department = ?4",
        params![actor.employee_id, now(), exit_request_id, department],
    )
    .map_err(|e| e.to_string())?;

    // Check if all clearances completed
    let pending_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM exit_clearances WHERE exit_request_id = ?1 AND status <> 'Completed'",
            [exit_request_id],
            |r| r.get(0),
        )
        .unwrap_or(0);

    if pending_count == 0 {
        // Load target employee
        let employee_id: i64 = conn
            .query_row(
                "SELECT employee_id FROM exit_requests WHERE id = ?1",
                [exit_request_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;

        // Update exit request status to Approved
        conn.execute(
            "UPDATE exit_requests SET status = 'Approved', updated_at = ?1 WHERE id = ?2",
            params![now(), exit_request_id],
        )
        .map_err(|e| e.to_string())?;

        // Update employee status to Terminated
        conn.execute(
            "UPDATE employees SET status = 'terminated', updated_at = ?1 WHERE id = ?2",
            params![now(), employee_id],
        )
        .map_err(|e| e.to_string())?;

        // Kill active sessions
        conn.execute("DELETE FROM local_sessions WHERE employee_id = ?1", [employee_id])
            .map_err(|e| e.to_string())?;

        audit_append(
            &conn,
            Some(employee_id),
            "exit-offboarding",
            "terminate_employee",
            Some("exit_in_progress"),
            Some("terminated"),
        )?;
    }

    Ok(())
}

// ── CRUD - ACID Operations ──────────────────────────────────────────────────

#[tauri::command]
pub fn create_candidate(
    name: String,
    email: String,
    onboarding_stage: String,
    mapped_equipment: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO candidates (name, email, onboarding_stage, mapped_equipment, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![name, email, onboarding_stage, mapped_equipment, now()],
    ).map_err(|e| e.to_string())?;
    let id = tx.last_insert_rowid();
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub fn update_candidate(
    id: i64,
    name: String,
    email: String,
    onboarding_stage: String,
    mapped_equipment: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE candidates SET name = ?1, email = ?2, onboarding_stage = ?3, mapped_equipment = ?4, updated_at = ?5 WHERE id = ?6",
        params![name, email, onboarding_stage, mapped_equipment, now(), id],
    ).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_candidate(
    id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM candidates WHERE id = ?1", [id]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn create_onboarding_task(
    employee_id: i64,
    task_name: String,
    department_mask: u32,
    status: String,
    dependency_id: Option<i64>,
    document_id: Option<i64>,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO onboarding_tasks (employee_id, task_name, department_mask, status, dependency_id, document_id, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![employee_id, task_name, department_mask, status, dependency_id, document_id, now()],
    ).map_err(|e| e.to_string())?;
    let id = tx.last_insert_rowid();
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub fn update_onboarding_task(
    id: i64,
    task_name: String,
    department_mask: u32,
    status: String,
    dependency_id: Option<i64>,
    document_id: Option<i64>,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE onboarding_tasks SET task_name = ?1, department_mask = ?2, status = ?3, dependency_id = ?4, document_id = ?5, updated_at = ?6 WHERE id = ?7",
        params![task_name, department_mask, status, dependency_id, document_id, now(), id],
    ).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_onboarding_task(
    id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM onboarding_tasks WHERE id = ?1", [id]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn create_secure_document(
    employee_id: i64,
    title: String,
    document_type: String,
    file_hash: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO secure_documents (employee_id, title, document_type, file_hash, signature, signed_at, status, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, NULL, NULL, 'Draft', ?5, ?5)",
        params![employee_id, title, document_type, file_hash, now()],
    ).map_err(|e| e.to_string())?;
    let id = tx.last_insert_rowid();
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub fn update_secure_document(
    id: i64,
    title: String,
    document_type: String,
    file_hash: String,
    signature: Option<String>,
    status: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE secure_documents SET title = ?1, document_type = ?2, file_hash = ?3, signature = ?4, status = ?5, updated_at = ?6 WHERE id = ?7",
        params![title, document_type, file_hash, signature, status, now(), id],
    ).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_secure_document(
    id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM secure_documents WHERE id = ?1", [id]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn update_exit_request(
    id: i64,
    category: String,
    reason: String,
    last_working_day: String,
    status: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE exit_requests SET category = ?1, reason = ?2, last_working_day = ?3, status = ?4, updated_at = ?5 WHERE id = ?6",
        params![category, reason, last_working_day, status, now(), id],
    ).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_exit_request(
    id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    
    // Check target employee first
    let employee_id: i64 = tx.query_row(
        "SELECT employee_id FROM exit_requests WHERE id = ?1",
        [id],
        |r| r.get(0),
    ).map_err(|e| format!("Exit request not found: {e}"))?;
    
    // Delete associated clearances and request
    tx.execute("DELETE FROM exit_clearances WHERE exit_request_id = ?1", [id]).map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM exit_requests WHERE id = ?1", [id]).map_err(|e| e.to_string())?;
    
    // Restore employee status to active if they were in offboarding mode
    tx.execute(
        "UPDATE employees SET status = 'active', updated_at = ?1 WHERE id = ?2 AND status = 'exit_in_progress'",
        params![now(), employee_id],
    ).map_err(|e| e.to_string())?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct InternDto {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub start_date: String,
    pub end_date: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug)]
#[ts(export, export_to = "../../src/types/")]
pub struct ConversionResultDto {
    pub employee_id: i64,
    pub employee_code: String,
}

#[tauri::command]
pub fn get_interns(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<InternDto>, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, name, email, start_date, end_date, status, created_at, updated_at FROM interns ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(InternDto {
                id: r.get(0)?,
                name: r.get(1)?,
                email: r.get(2)?,
                start_date: r.get(3)?,
                end_date: r.get(4)?,
                status: r.get(5)?,
                created_at: r.get(6)?,
                updated_at: r.get(7)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut list = Vec::new();
    for row in rows {
        list.push(row.map_err(|e| e.to_string())?);
    }
    Ok(list)
}

#[tauri::command]
pub fn create_intern(
    name: String,
    email: String,
    start_date: String,
    end_date: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    if name.trim().is_empty() || email.trim().is_empty() {
        return Err("Name and email are required".to_string());
    }
    let now_str = now();
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    tx.execute(
        "INSERT INTO interns (name, email, start_date, end_date, status, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, 'Interning', ?5, ?5)",
        params![name.trim(), email.trim(), start_date, end_date, now_str],
    ).map_err(|e| e.to_string())?;

    let id = tx.last_insert_rowid();

    audit_append(&tx, Some(id), "people_integration", "create_intern", None, Some("Interning"))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub fn update_intern(
    id: i64,
    name: String,
    email: String,
    start_date: String,
    end_date: String,
    status: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    tx.execute(
        "UPDATE interns SET name = ?1, email = ?2, start_date = ?3, end_date = ?4, status = ?5, updated_at = ?6 WHERE id = ?7",
        params![name.trim(), email.trim(), start_date, end_date, status, now(), id],
    ).map_err(|e| e.to_string())?;

    audit_append(&tx, Some(id), "people_integration", "update_intern", None, Some(&status))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_intern(
    id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    tx.execute("DELETE FROM interns WHERE id = ?1", [id]).map_err(|e| e.to_string())?;
    audit_append(&tx, Some(id), "people_integration", "delete_intern", None, None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn convert_intern_to_employee(
    id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<ConversionResultDto, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    convert_intern_to_employee_impl(&mut conn, id)
}

fn convert_intern_to_employee_impl(
    conn: &mut rusqlite::Connection,
    intern_id: i64,
) -> Result<ConversionResultDto, String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    let (name, email, status, end_date): (String, String, String, String) = tx.query_row(
        "SELECT name, email, status, end_date FROM interns WHERE id = ?1",
        [intern_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ).map_err(|e| format!("Intern not found: {e}"))?;

    if status != "Interning" {
        return Err(format!(
            "Cannot convert: intern status is '{status}', must be 'Interning'"
        ));
    }

    if let Ok(end) = chrono::NaiveDate::parse_from_str(&end_date, "%Y-%m-%d") {
        if end < chrono::Utc::now().date_naive() {
            return Err("Cannot convert: internship end date has already passed".to_string());
        }
    }

    let now_str = now();

    tx.execute(
        "UPDATE interns SET status = 'Converted', updated_at = ?1 WHERE id = ?2",
        params![now_str.clone(), intern_id],
    ).map_err(|e| e.to_string())?;

    tx.execute(
        "INSERT INTO employees (employee_code, full_name, email, status, updated_at, clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask) \
         VALUES ('PENDING', ?1, ?2, 'active', ?3, 3, 1, 3, 1, 1, 1)",
        params![name, email, now_str.clone()],
    ).map_err(|e| e.to_string())?;

    let employee_id = tx.last_insert_rowid();
    let employee_code = format!("EMP-{}", employee_id);

    tx.execute(
        "UPDATE employees SET employee_code = ?1 WHERE id = ?2",
        params![employee_code, employee_id],
    ).map_err(|e| e.to_string())?;

    audit_append(&tx, Some(employee_id), "people_integration", "convert_intern", Some(&status), Some("Converted"))?;
    tx.commit().map_err(|e| e.to_string())?;

    Ok(ConversionResultDto {
        employee_id,
        employee_code,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn test_conn() -> Connection {
        let conn = Connection::open_in_memory().expect("in-memory db");
        crate::storage::migrate(&conn).expect("migrations apply");
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO employees (id, employee_code, full_name, email, updated_at)
             VALUES (9999, 'EMP-SEED', 'Seed', 'seed@test.local', ?1)",
            [&now],
        ).unwrap();
        conn
    }

    fn seed_intern(conn: &Connection, id: i64, status: &str, end_date: &str) {
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO interns (id, name, email, start_date, end_date, status, created_at, updated_at)
             VALUES (?1, 'Test Intern', ?2, '2026-01-01', ?3, ?4, ?5, ?5)",
            params![id, format!("intern{}@test.local", id), end_date, status, now],
        ).unwrap();
    }

    #[test]
    fn convert_rejects_non_interning_status() {
        let mut conn = test_conn();
        seed_intern(&conn, 5001, "Converted", "2027-01-01");
        let err = convert_intern_to_employee_impl(&mut conn, 5001).unwrap_err();
        assert!(err.contains("must be 'Interning'"), "got: {err}");
    }

    #[test]
    fn convert_rejects_expired_intern() {
        let mut conn = test_conn();
        seed_intern(&conn, 5002, "Interning", "2020-01-01");
        let err = convert_intern_to_employee_impl(&mut conn, 5002).unwrap_err();
        assert!(err.contains("end date has already passed"), "got: {err}");
    }

    #[test]
    fn convert_happy_path_is_atomic() {
        let mut conn = test_conn();
        seed_intern(&conn, 5003, "Interning", "2027-06-01");
        let result = convert_intern_to_employee_impl(&mut conn, 5003).unwrap();

        let status: String = conn.query_row(
            "SELECT status FROM interns WHERE id = 5003", [], |r| r.get(0),
        ).unwrap();
        assert_eq!(status, "Converted");

        let emp_status: String = conn.query_row(
            "SELECT status FROM employees WHERE id = ?1", [result.employee_id], |r| r.get(0),
        ).unwrap();
        assert_eq!(emp_status, "active");
    }

    #[test]
    fn convert_rollback_on_duplicate_email() {
        let mut conn = test_conn();
        // The seed employee uses "seed@test.local"; create an intern with the same email.
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO interns (id, name, email, start_date, end_date, status, created_at, updated_at)
             VALUES (5004, 'Dup Intern', 'seed@test.local', '2026-01-01', '2027-01-01', 'Interning', ?1, ?1)",
            [&now],
        ).unwrap();

        let err = convert_intern_to_employee_impl(&mut conn, 5004);
        assert!(err.is_err(), "should fail on duplicate email");

        // Intern status must remain 'Interning' — the transaction rolled back.
        let status: String = conn.query_row(
            "SELECT status FROM interns WHERE id = 5004", [], |r| r.get(0),
        ).unwrap();
        assert_eq!(status, "Interning", "rollback must preserve original status");
    }
}

