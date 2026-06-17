//! Module `core-hr` — Core HR & Employee Database (ESS).
//! Implements PLAYBOOK_CORE_HR Tasks 1–3: native struct + bitmask parity,
//! IPC sanitation middleware, encrypted storage + immutable audit.
//! Pipeline per the routing card: TSX → IPC firewall gates → Rust → SQLite + ledger.

use crate::auth::{enforce_rbac, AttendanceClearance, EssAccess, Session, SessionState};
use crate::firewall;
use crate::middleware::{aegis, FieldKind, RequestCtx};
use crate::storage::{audit_append, sha256_hex, Db};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;

#[derive(Serialize, Clone, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct UiComponentDto {
    pub id: i64,
    pub parent_component_id: Option<i64>,
    pub name: String,
    pub slug: String,
    pub frontend_url: String,
    pub component_path: String,
    pub display_order: i32,
    pub actions: Vec<String>,
}

#[derive(Serialize, Clone, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct UiModuleDto {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub icon: String,
    pub display_order: i32,
    pub components: Vec<UiComponentDto>,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct SessionDto {
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub clearance: u32,
    pub attendance_clearance: u32,
    pub leave_clearance: u32,
    pub shift_clearance: u32,
    pub timesheet_clearance: u32,
    pub payroll_clearance: u32,
    pub role_id: Option<i64>,
    pub department_id: Option<i64>,
    pub branch_id: Option<i64>,
    pub permissions: Vec<String>,
    pub navigation_tree: Vec<UiModuleDto>,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct ProfileDto {
    pub employee_code: String,
    pub full_name: String,
    pub email: String,
    pub department: Option<String>,
    pub designation: Option<String>,
    pub phone: Option<String>,
    pub personal_address: Option<String>,
    /// Never the raw value — masked to the last 4 characters in the core.
    pub bank_token_masked: Option<String>,
    pub clearance: u32,
    pub leave_clearance: u32,
    pub shift_clearance: u32,
    pub timesheet_clearance: u32,
    pub updated_at: String,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct PeopleOverviewDto {
    pub profile: ProfileDto,
    pub active_people: u32,
    pub department_count: u32,
    pub accessible_people: u32,
    pub writable_fields: u32,
    pub can_write_personal: bool,
    pub can_write_financial: bool,
    pub manager_review: bool,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)] // AEGIS G2: unknown fields are a block, not a shrug
#[ts(export, export_to = "../../src/types/")]
pub struct ProfileUpdate {
    pub phone: Option<String>,
    pub personal_address: Option<String>,
    pub bank_token: Option<String>,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct PasswordChangeRequest {
    pub employee_code: String,
    pub new_password: String,
}

pub fn get_role_permissions(conn: &rusqlite::Connection, role_id: i64) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT c.slug || ':' || p.action 
         FROM role_permissions rp
         JOIN permissions p ON rp.permission_id = p.id
         JOIN ui_components c ON p.component_id = c.id
         WHERE rp.role_id = ?1"
    )?;
    let rows = stmt.query_map([role_id], |r| r.get::<_, String>(0))?;
    let mut perms = Vec::new();
    for r in rows {
        perms.push(r?);
    }
    Ok(perms)
}

pub fn get_navigation_tree(conn: &rusqlite::Connection, role_id: i64) -> rusqlite::Result<Vec<UiModuleDto>> {
    let mut stmt = conn.prepare("SELECT id, name, slug, icon, display_order FROM ui_modules ORDER BY display_order ASC")?;
    let mut modules = stmt.query_map([], |r| {
        Ok(UiModuleDto {
            id: r.get(0)?,
            name: r.get(1)?,
            slug: r.get(2)?,
            icon: r.get(3)?,
            display_order: r.get(4)?,
            components: Vec::new(),
        })
    })?.collect::<Result<Vec<UiModuleDto>, _>>()?;

    let mut stmt = conn.prepare(
        "SELECT c.module_id, c.id, c.parent_component_id, c.name, c.slug, c.frontend_url, c.component_path, c.display_order, p.action
         FROM role_permissions rp
         JOIN permissions p ON rp.permission_id = p.id
         JOIN ui_components c ON p.component_id = c.id
         WHERE rp.role_id = ?1
         ORDER BY c.display_order ASC"
    )?;

    struct ComponentRow {
        module_id: i64,
        id: i64,
        parent_component_id: Option<i64>,
        name: String,
        slug: String,
        frontend_url: String,
        component_path: String,
        display_order: i32,
        action: String,
    }

    let rows = stmt.query_map([role_id], |r| {
        Ok(ComponentRow {
            module_id: r.get(0)?,
            id: r.get(1)?,
            parent_component_id: r.get(2)?,
            name: r.get(3)?,
            slug: r.get(4)?,
            frontend_url: r.get(5)?,
            component_path: r.get(6)?,
            display_order: r.get(7)?,
            action: r.get(8)?,
        })
    })?.collect::<Result<Vec<ComponentRow>, _>>()?;

    use std::collections::HashMap;
    let mut comp_map: HashMap<i64, (i64, UiComponentDto)> = HashMap::new();

    for row in rows {
        if let Some((_, comp)) = comp_map.get_mut(&row.id) {
            comp.actions.push(row.action);
        } else {
            comp_map.insert(row.id, (
                row.module_id,
                UiComponentDto {
                    id: row.id,
                    parent_component_id: row.parent_component_id,
                    name: row.name,
                    slug: row.slug,
                    frontend_url: row.frontend_url,
                    component_path: row.component_path,
                    display_order: row.display_order,
                    actions: vec![row.action],
                }
            ));
        }
    }

    for (module_id, comp) in comp_map.into_values() {
        if let Some(m) = modules.iter_mut().find(|m| m.id == module_id) {
            m.components.push(comp);
        }
    }

    for m in &mut modules {
        m.components.sort_by_key(|c| c.display_order);
    }

    modules.retain(|m| !m.components.is_empty());

    Ok(modules)
}

fn to_session_dto(s: &Session, conn: &rusqlite::Connection) -> Result<SessionDto, String> {
    let navigation_tree = if let Some(role_id) = s.role_id {
        get_navigation_tree(conn, role_id).map_err(|e| format!("failed to load navigation tree: {e}"))?
    } else {
        Vec::new()
    };

    Ok(SessionDto {
        employee_id: s.employee_id,
        employee_code: s.employee_code.clone(),
        full_name: s.full_name.clone(),
        clearance: s.clearance.bits(),
        attendance_clearance: s.attendance.bits(),
        leave_clearance: s.leave_clearance.bits(),
        shift_clearance: s.shift_clearance.bits(),
        timesheet_clearance: s.timesheet_clearance.bits(),
        payroll_clearance: s.payroll_clearance.bits(),
        role_id: s.role_id,
        department_id: s.department_id,
        branch_id: s.branch_id,
        permissions: s.permissions.clone(),
        navigation_tree,
    })
}

/// Local authentication with Argon2 password verification.
/// The credential factor runs entirely inside the Rust core — the plaintext
/// password is consumed here and never stored in SessionState, any DTO, or logs.
#[tauri::command]
pub fn login_local(
    code: String,
    password: String,
    os: String,
    cpu: String,
    ram: String,
    ip_address: String,
    latitude: Option<f64>,
    longitude: Option<f64>,
    app: tauri::AppHandle,
    db: State<Db>,
    session: State<SessionState>,
    sync_handle: State<crate::modules::attendance::AttendanceSyncHandle>,
) -> Result<SessionDto, String> {
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // AEGIS pipeline (G1..G6)
    let mut ctx = RequestCtx::new("login_local")
        .with_db(&conn)
        .field(
            "code",
            code,
            100, // Email can be up to 100 characters
            FieldKind::EmailOrCode,
        );
    aegis().inspect(&mut ctx)?;
    let code = ctx.take("code");

    let row_res = conn
        .query_row(
            "SELECT id, employee_code, full_name, branch_id, department_id, role_id, password_hash,
                    clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask
             FROM employees
             WHERE (employee_code = ?1 OR LOWER(email) = LOWER(?2)) AND status = 'active'",
            [&code, &code],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                    r.get::<_, Option<i64>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, i64>(8)?,
                    r.get::<_, i64>(9)?,
                    r.get::<_, i64>(10)?,
                    r.get::<_, i64>(11)?,
                    r.get::<_, i64>(12)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("storage error: {e}"))?;

    let row = match row_res {
        Some(r) => r,
        None => {
            let _ = crate::middleware::identity::record_login_failure(&code, &conn);
            return Err("Access denied: invalid credentials".to_string());
        }
    };

    // Argon2 credential check — password_hash is NULL for legacy/unconverted
    // accounts; those are blocked until an admin sets a password.
    match &row.6 {
        Some(hash) => {
            if !crate::storage::verify_password(&password, hash) {
                let _ = crate::middleware::identity::record_login_failure(&code, &conn);
                return Err("Access denied: invalid credentials".to_string());
            }
        }
        None => {
            return Err("Access denied: password not set — contact HR admin".to_string());
        }
    }

    // Generate local_sessions entry bound to this workstation
    let session_id = crate::middleware::identity::create_session(
        row.0,
        &row.1,
        &db.workstation_tag(),
        &conn,
    )?;

    // Log the device details — id is AUTOINCREMENT, excluded from INSERT
    let now_str = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO login_device_logs (employee_id, session_id, os, cpu, ram, ip_address, latitude, longitude, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![
            row.0,
            session_id,
            os,
            cpu,
            ram,
            ip_address,
            latitude,
            longitude,
            now_str
        ]
    ).map_err(|e| format!("Failed to log device details: {e}"))?;

    let permissions = if let Some(role_id) = row.5 {
        get_role_permissions(&conn, role_id).map_err(|e| format!("failed to load permissions: {e}"))?
    } else {
        Vec::new()
    };

    let new_session = Session {
        session_id,
        employee_id: row.0,
        employee_code: row.1,
        full_name: row.2,
        branch_id: row.3,
        department_id: row.4,
        role_id: row.5,
        permissions,
        clearance: EssAccess::from_bits_truncate(row.7 as u32),
        attendance: AttendanceClearance::from_bits_truncate(row.8 as u32),
        leave_clearance: crate::auth::LeaveClearance::from_bits_truncate(row.9 as u32),
        shift_clearance: crate::auth::ShiftClearance::from_bits_truncate(row.10 as u32),
        timesheet_clearance: crate::auth::TimesheetClearance::from_bits_truncate(row.11 as u32),
        payroll_clearance: crate::auth::PayrollClearance::from_bits_truncate(row.12 as u32),
    };
    
    audit_append(
        &conn,
        Some(new_session.employee_id),
        "core_hr",
        "auth.login",
        None,
        None,
    )?;

    let dto = to_session_dto(&new_session, &conn)?;
    let relay_employee_id = new_session.employee_id.clone();
    let relay_workstation = db.workstation_tag();
    // Managers (ADJUST_TIMELOGS) also relay the org-wide monitor firehose.
    let relay_is_manager =
        new_session.attendance.contains(AttendanceClearance::ADJUST_TIMELOGS);
    *session.0.lock().map_err(|_| "session lock poisoned")? = Some(new_session);

    // Start the cross-surface sync relays for this session: the core subscribes to
    // the hub's attendance stream(s) and re-emits punches from other surfaces.
    crate::modules::attendance::restart_sync_listeners(
        &app,
        &sync_handle,
        relay_employee_id,
        relay_workstation,
        relay_is_manager,
    );

    Ok(dto)
}

#[tauri::command]
pub fn logout(
    db: State<Db>,
    session: State<SessionState>,
    sync_handle: State<crate::modules::attendance::AttendanceSyncHandle>,
) -> Result<(), String> {
    crate::modules::attendance::stop_sync_listeners(&sync_handle);
    let mut guard = session.0.lock().map_err(|_| "session lock poisoned")?;
    if let Some(s) = guard.take() {
        let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

        // AEGIS pipeline
        let mut ctx = RequestCtx::new("logout")
            .with_db(&conn)
            .with_session(s.clone())
            .with_workstation(db.workstation_tag());
        aegis().inspect(&mut ctx)?;

        // Revoke session in database
        let _ = conn.execute("DELETE FROM local_sessions WHERE session_id = ?1", [&s.session_id]);

        audit_append(&conn, Some(s.employee_id), "core_hr", "auth.logout", None, None)?;
    }
    Ok(())
}

#[tauri::command]
pub fn current_session(db: State<Db>, session: State<SessionState>) -> Result<Option<SessionDto>, String> {
    let mut guard = session.0.lock().map_err(|_| "session lock poisoned")?;
    if let Some(s) = guard.as_ref() {
        let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

        let mut ctx = RequestCtx::new("current_session")
            .with_db(&conn)
            .with_session(s.clone())
            .with_workstation(db.workstation_tag());

        if aegis().inspect(&mut ctx).is_err() {
            // Session revoked/invalidated -> clear local memory
            *guard = None;
            return Ok(None);
        }

        let dto = to_session_dto(s, &conn)?;
        return Ok(Some(dto));
    }
    Ok(None)
}


#[tauri::command]
pub fn get_my_profile(db: State<Db>, session: State<SessionState>) -> Result<ProfileDto, String> {
    let actor = enforce_rbac(&session, EssAccess::READ_PROFILE)?; // G5
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let mut ctx = RequestCtx::new("get_my_profile")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag());
    aegis().inspect(&mut ctx)?;

    load_profile(&db, &conn, actor.employee_id)
}

#[tauri::command]
pub fn get_people_overview(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<PeopleOverviewDto, String> {
    let actor = enforce_rbac(&session, EssAccess::READ_PROFILE)?; // G5
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let mut ctx = RequestCtx::new("get_people_overview")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag());
    aegis().inspect(&mut ctx)?;

    load_people_overview(&db, &conn, &actor)
}

/// PLAYBOOK_CORE_HR Task 2 — the central self-service interceptor.
/// Identity constraint: a session may only mutate its own row (anti-IDOR);
/// financial fields additionally require WRITE_FINANCIAL.
#[tauri::command]
pub fn apply_profile_self_service_update(
    update: ProfileUpdate,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<ProfileDto, String> {
    let actor = enforce_rbac(&session, EssAccess::WRITE_PERSONAL)?; // G5
    if update.bank_token.is_some() {
        // Financial mutation needs the elevated bit on top of WRITE_PERSONAL —
        // checked before any write so a mixed update is all-or-nothing.
        enforce_rbac(&session, EssAccess::WRITE_FINANCIAL)?;
    }

    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // AEGIS pipeline (G1..G6) over every provided field;
    // cleaned values are read back out of the ctx after the gates pass.
    let mut ctx = RequestCtx::new("apply_profile_self_service_update")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag());

    if let Some(phone) = &update.phone {
        ctx = ctx.field("phone", phone.clone(), 20, FieldKind::Phone);
    }
    if let Some(address) = &update.personal_address {
        ctx = ctx.field(
            "personal_address",
            address.clone(),
            firewall::MAX_TEXT_FIELD,
            FieldKind::FreeText,
        );
    }
    if let Some(bank) = &update.bank_token {
        ctx = ctx.field("bank_token", bank.clone(), 64, FieldKind::Alnum);
    }

    // Pass the employee_id field for target validation (G5 IDOR check)
    ctx = ctx.field("employee_id", actor.employee_id.to_string(), 64, FieldKind::Alnum);

    aegis().inspect(&mut ctx)?;

    let before = load_profile(&db, &conn, actor.employee_id)?;
    let before_hash = sha256_hex(&serde_json::to_string(&before).map_err(|e| e.to_string())?);

    if update.phone.is_some() {
        let clean = ctx.take("phone");
        conn.execute(
            "UPDATE employees SET phone = ?1, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![clean, now(), actor.employee_id],
        )
        .map_err(|e| format!("storage error: {e}"))?;
    }

    if update.personal_address.is_some() {
        let enc = db.encrypt_field(&ctx.take("personal_address"))?; // PII never stored in the clear
        conn.execute(
            "UPDATE employees SET personal_address_enc = ?1, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![enc, now(), actor.employee_id],
        )
        .map_err(|e| format!("storage error: {e}"))?;
    }

    if update.bank_token.is_some() {
        let enc = db.encrypt_field(&ctx.take("bank_token"))?;
        conn.execute(
            "UPDATE employees SET bank_token_enc = ?1, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![enc, now(), actor.employee_id],
        )
        .map_err(|e| format!("storage error: {e}"))?;
    }

    let after = load_profile(&db, &conn, actor.employee_id)?;
    let after_hash = sha256_hex(&serde_json::to_string(&after).map_err(|e| e.to_string())?);
    audit_append(
        &conn,
        Some(actor.employee_id),
        "core_hr",
        "profile.self_service_update",
        Some(&before_hash),
        Some(&after_hash),
    )?; // G7

    Ok(after)
}

/// Set or reset the Argon2 password for any employee. Requires MANAGER_REVIEW clearance.
/// The plaintext credential is consumed here and never stored in logs or DTOs.
#[tauri::command]
pub fn set_employee_password(
    req: PasswordChangeRequest,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let mut ctx = RequestCtx::new("set_employee_password")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("employee_code", req.employee_code, firewall::MAX_CODE_FIELD, FieldKind::Code)
        .field("new_password", req.new_password, 128, FieldKind::FreeText);
    aegis().inspect(&mut ctx)?;

    let code = ctx.take("employee_code");
    let password = ctx.take("new_password");

    if password.len() < 8 {
        return Err("Password must be at least 8 characters".to_string());
    }

    let hash = crate::storage::hash_password(&password);
    let rows = conn.execute(
        "UPDATE employees SET password_hash = ?1, updated_at = ?2 WHERE employee_code = ?3",
        rusqlite::params![hash, now(), code],
    ).map_err(|e| format!("storage error: {e}"))?;

    if rows == 0 {
        return Err("Employee not found".to_string());
    }

    audit_append(&conn, Some(actor.employee_id), "core_hr", "auth.password_set", None, None)?;
    Ok(())
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// Returns the hub REST base URL for the current platform (desktop → localhost,
/// Android → 10.0.2.2), honoring `EMPLOYEE_TRACKER_HUB_URL`. The frontend uses
/// this for online-first routing: when the hub is reachable, the webview talks to
/// it directly (same AEGIS gates re-hosted server-side) so content stays in sync
/// across desktop/web/android; the native core remains the offline fallback.
#[tauri::command]
pub fn get_hub_base_url() -> String {
    format!("{}/api", crate::modules::attendance::hub_base_url().trim_end_matches('/'))
}

fn load_people_overview(
    db: &Db,
    conn: &rusqlite::Connection,
    actor: &Session,
) -> Result<PeopleOverviewDto, String> {
    let profile = load_profile(db, conn, actor.employee_id)?;
    let active_people = conn
        .query_row(
            "SELECT COUNT(*) FROM employees WHERE status = 'active'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(|e| format!("storage error: {e}"))? as u32;
    let department_count = conn
        .query_row(
            "SELECT COUNT(DISTINCT department) FROM employees
             WHERE status = 'active' AND department IS NOT NULL AND TRIM(department) <> ''",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(|e| format!("storage error: {e}"))? as u32;

    let can_write_personal = actor.clearance.contains(EssAccess::WRITE_PERSONAL);
    let can_write_financial = actor.clearance.contains(EssAccess::WRITE_FINANCIAL);
    let manager_review = actor.clearance.contains(EssAccess::MANAGER_REVIEW);
    let writable_fields =
        (if can_write_personal { 2 } else { 0 }) + (if can_write_financial { 1 } else { 0 });

    Ok(PeopleOverviewDto {
        profile,
        active_people,
        department_count,
        accessible_people: if manager_review { active_people } else { 1 },
        writable_fields,
        can_write_personal,
        can_write_financial,
        manager_review,
    })
}

/// Send a test credential email through the sync hub's SMTP stack.
/// Only HR superusers (clearance 0b1000 = MANAGER_REVIEW) can trigger this.
/// The hub must be running with SMTP_USERNAME + SMTP_PASSWORD set.
#[tauri::command]
pub async fn send_test_email(
    recipient: String,
    session: tauri::State<'_, crate::auth::SessionState>,
) -> Result<String, String> {
    use crate::auth::{EssAccess, enforce_rbac};
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?;

    // The hub base URL is the same as the sync endpoint.
    let hub_url = std::env::var("VITE_API_BASE_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:8089/api".to_string());

    let body = serde_json::json!({ "recipient": recipient });

    let client = reqwest::Client::new();
    let res = client
        .post(format!("{hub_url}/v1/admin/test-email"))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Hub unreachable: {e}"))?;

    if res.status().is_success() {
        Ok(format!("Test email dispatched to {recipient} ✓"))
    } else {
        let text = res.text().await.unwrap_or_default();
        Err(format!("Hub rejected test-email: {text}"))
    }
}

// ── Department Management (Core HR) ───────────────────────────────────────────
// CRUD over the org→branch→department tree. Admin-only (MANAGER_REVIEW), every
// mutation is ACID (data + audit in one transaction) per the AEGIS G7 ledger.

#[derive(Serialize, Clone, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct BranchDto {
    pub id: i64,
    pub name: String,
}

#[derive(Serialize, Clone, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct DepartmentDto {
    pub id: i64,
    pub branch_id: i64,
    pub branch_name: String,
    pub parent_id: Option<i64>,
    pub parent_name: Option<String>,
    pub name: String,
    pub department_head_id: Option<i64>,
    pub head_name: Option<String>,
    pub budget_limit: f64,
    pub member_count: i64,
    pub created_at: String,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct DepartmentInput {
    pub name: String,
    pub branch_id: i64,
    pub parent_id: Option<i64>,
    pub department_head_id: Option<i64>,
    pub budget_limit: f64,
}

#[tauri::command]
pub fn get_branches(db: State<Db>, session: State<SessionState>) -> Result<Vec<BranchDto>, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?; // G5
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
    let mut stmt = conn
        .prepare("SELECT id, name FROM branches ORDER BY name")
        .map_err(|e| format!("storage error: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok(BranchDto { id: r.get(0)?, name: r.get(1)? }))
        .map_err(|e| e.to_string())?;
    let mut list = Vec::new();
    for r in rows {
        list.push(r.map_err(|e| e.to_string())?);
    }
    Ok(list)
}

#[tauri::command]
pub fn get_departments(db: State<Db>, session: State<SessionState>) -> Result<Vec<DepartmentDto>, String> {
    enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?; // G5
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT d.id, d.branch_id, b.name, d.parent_id, p.name, d.name,
                    d.department_head_id, h.full_name, d.budget_limit,
                    (SELECT COUNT(*) FROM employees e WHERE e.department_id = d.id AND e.status = 'active'),
                    d.created_at
             FROM departments d
             JOIN branches b ON d.branch_id = b.id
             LEFT JOIN departments p ON d.parent_id = p.id
             LEFT JOIN employees h ON d.department_head_id = h.id
             ORDER BY b.name, d.name",
        )
        .map_err(|e| format!("storage error: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(DepartmentDto {
                id: r.get(0)?,
                branch_id: r.get(1)?,
                branch_name: r.get(2)?,
                parent_id: r.get(3)?,
                parent_name: r.get(4)?,
                name: r.get(5)?,
                department_head_id: r.get(6)?,
                head_name: r.get(7)?,
                budget_limit: r.get(8)?,
                member_count: r.get(9)?,
                created_at: r.get(10)?,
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
pub fn create_department(
    input: DepartmentInput,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let actor = enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?; // G5
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let mut ctx = RequestCtx::new("create_department")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("name", input.name.clone(), 255, FieldKind::FreeText);
    aegis().inspect(&mut ctx)?;
    let name = ctx.take("name");
    if name.trim().is_empty() {
        return Err("Department name is required".to_string());
    }
    if input.budget_limit < 0.0 {
        return Err("Budget limit cannot be negative".to_string());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO departments (branch_id, parent_id, name, department_head_id, budget_limit, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![input.branch_id, input.parent_id, name.trim(), input.department_head_id, input.budget_limit, now()],
    )
    .map_err(|e| format!("storage error: {e}"))?;
    let id = tx.last_insert_rowid();
    audit_append(&tx, Some(actor.employee_id), "core_hr", "department.create", None, Some(&id.to_string()))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub fn update_department(
    id: i64,
    input: DepartmentInput,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?; // G5
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let mut ctx = RequestCtx::new("update_department")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("name", input.name.clone(), 255, FieldKind::FreeText);
    aegis().inspect(&mut ctx)?;
    let name = ctx.take("name");
    if name.trim().is_empty() {
        return Err("Department name is required".to_string());
    }
    // Anti-cycle: a department cannot be its own parent.
    if input.parent_id == Some(id) {
        return Err("A department cannot be its own parent".to_string());
    }
    if input.budget_limit < 0.0 {
        return Err("Budget limit cannot be negative".to_string());
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let rows = tx
        .execute(
            "UPDATE departments SET branch_id = ?1, parent_id = ?2, name = ?3, department_head_id = ?4, budget_limit = ?5 WHERE id = ?6",
            rusqlite::params![input.branch_id, input.parent_id, name.trim(), input.department_head_id, input.budget_limit, id],
        )
        .map_err(|e| format!("storage error: {e}"))?;
    if rows == 0 {
        return Err("Department not found".to_string());
    }
    audit_append(&tx, Some(actor.employee_id), "core_hr", "department.update", None, Some(&id.to_string()))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn delete_department(id: i64, db: State<Db>, session: State<SessionState>) -> Result<(), String> {
    let actor = enforce_rbac(&session, EssAccess::MANAGER_REVIEW)?; // G5
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // Guard: refuse to delete a department that still has active members —
    // ON DELETE SET NULL would silently orphan them.
    let members: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM employees WHERE department_id = ?1 AND status = 'active'",
            [id],
            |r| r.get(0),
        )
        .map_err(|e| format!("storage error: {e}"))?;
    if members > 0 {
        return Err(format!("Cannot delete: {members} active employee(s) still assigned to this department"));
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let rows = tx
        .execute("DELETE FROM departments WHERE id = ?1", [id])
        .map_err(|e| format!("storage error: {e}"))?;
    if rows == 0 {
        return Err("Department not found".to_string());
    }
    audit_append(&tx, Some(actor.employee_id), "core_hr", "department.delete", Some(&id.to_string()), None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

fn load_profile(db: &Db, conn: &rusqlite::Connection, employee_id: i64) -> Result<ProfileDto, String> {
    let row = conn
        .query_row(
            "SELECT employee_code, full_name, email, department, designation, phone,
                    personal_address_enc, bank_token_enc, clearance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, updated_at
             FROM employees WHERE id = ?1",
            [employee_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    r.get::<_, i64>(8)?,
                    r.get::<_, i64>(9)?,
                    r.get::<_, i64>(10)?,
                    r.get::<_, i64>(11)?,
                    r.get::<_, String>(12)?,
                ))
            },
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let personal_address = match row.6 {
        Some(enc) => Some(db.decrypt_field(&enc)?),
        None => None,
    };
    // The raw banking token never crosses the IPC bridge — mask in the core.
    let bank_token_masked = match row.7 {
        Some(enc) => {
            let raw = db.decrypt_field(&enc)?;
            let last4: String = raw.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
            Some(format!("•••• {last4}"))
        }
        None => None,
    };

    Ok(ProfileDto {
        employee_code: row.0,
        full_name: row.1,
        email: row.2,
        department: row.3,
        designation: row.4,
        phone: row.5,
        personal_address,
        bank_token_masked,
        clearance: row.8 as u32,
        leave_clearance: row.9 as u32,
        shift_clearance: row.10 as u32,
        timesheet_clearance: row.11 as u32,
        updated_at: row.12,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn migrated_conn() -> rusqlite::Connection {
        let conn = rusqlite::Connection::open_in_memory().expect("in-memory db");
        crate::storage::migrate(&conn).expect("migrations apply");
        conn
    }

    fn nav_slugs(conn: &rusqlite::Connection, role_id: i64) -> Vec<String> {
        get_navigation_tree(conn, role_id)
            .expect("nav tree")
            .into_iter()
            .flat_map(|m| m.components.into_iter().map(|c| c.slug))
            .collect()
    }

    /// The backend-driven nav must surface the two new management surfaces once
    /// migration v22 seeds their ui_components + role grants — this is what makes
    /// them render after login (App.tsx maps component_path → COMPONENT_MAP).
    #[test]
    fn nav_tree_includes_new_management_components_for_hr_admin() {
        let conn = migrated_conn();
        let slugs = nav_slugs(&conn, 101); // HR Administrator
        assert!(slugs.contains(&"departments".to_string()), "HR nav missing departments: {slugs:?}");
        assert!(slugs.contains(&"project-admin".to_string()), "HR nav missing project-admin: {slugs:?}");
    }

    /// The Project Manager (MANAGE_PROJECTS) gets Project Admin but NOT the
    /// HR-only Departments surface — proves role partitioning, not a blanket grant.
    #[test]
    fn project_manager_gets_project_admin_but_not_departments() {
        let conn = migrated_conn();
        let slugs = nav_slugs(&conn, 102); // Project Manager
        assert!(slugs.contains(&"project-admin".to_string()), "PM nav missing project-admin: {slugs:?}");
        assert!(!slugs.contains(&"departments".to_string()), "PM should not see departments: {slugs:?}");

        // component_path must match the COMPONENT_MAP keys exactly, or the view
        // silently falls back to the spec card.
        let paths: Vec<String> = get_navigation_tree(&conn, 102)
            .unwrap()
            .into_iter()
            .flat_map(|m| m.components.into_iter().map(|c| c.component_path))
            .collect();
        assert!(paths.contains(&"timesheets/ProjectAdminView".to_string()), "missing path: {paths:?}");
    }

    fn count(conn: &rusqlite::Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).expect("count query")
    }

    /// Cross-surface UI-content parity: the desktop SQLite seed MUST match the hub
    /// Postgres canonical RBAC shape (deploy/postgres/init/13_* + 16_*), so Desktop,
    /// Web, and Android all render the same modules with the same role visibility.
    /// Canonical (measured live from Postgres 2026-06-15): 36 components, 100
    /// permissions, grants HR(101)=100 · PM(102)=50 · TL(103)=25.
    #[test]
    fn rbac_nav_content_matches_hub_canonical_shape() {
        let conn = migrated_conn();
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM ui_components"), 36, "component count drift vs hub");
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM permissions"), 100, "permission count drift vs hub");
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM role_permissions WHERE role_id = 101"), 100, "HR(101) grant drift vs hub");
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM role_permissions WHERE role_id = 102"), 50, "PM(102) grant drift vs hub");
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM role_permissions WHERE role_id = 103"), 25, "TL(103) grant drift vs hub");
    }

    /// Every seeded component_path must exist in the frontend COMPONENT_MAP, or the
    /// view silently degrades to the spec card on all surfaces. The frontend map is
    /// the union of these 36 paths (kept in sync with src/modules/registry.tsx).
    #[test]
    fn every_component_path_is_known() {
        const KNOWN: &[&str] = &[
            "core-hr/ProfileView", "recruitment/RecruitmentView", "onboarding/OnboardingView",
            "interns/InternsView", "exit-offboarding/ExitOffboardingView", "documents/DocumentsView",
            "core-hr/DepartmentsView", "attendance/TimeView", "attendance/HRLiveMonitor",
            "leave/LeaveView", "leave/HRLeaveApprovals", "shifts/RosterView", "timesheets/TimesheetsView",
            "timesheets/ProjectAdminView", "payroll/PayrollView", "compensation/SalaryRevisionPlanner",
            "expense/TravelTripConsole", "compensation/HikeSanctionGate", "expense/ReceiptVerificationVault",
            "performance/NineBoxMatrixPlot", "okr/OKRTreeExplorer", "lms/CurriculumMatrix",
            "performance/Anonymous360Feedback", "okr/KRCheckinCascade", "lms/AssessmentTicker",
            "engagement/PulseSurveyConsole", "helpdesk/ConfidentialGrievanceTerminal",
            "collaboration/SanitizedMessagingMatrix", "engagement/PeerRecognitionFeed",
            "helpdesk/IncidentSlaDashboard", "collaboration/BroadcastReadMonitor",
            "analytics/MetricVarianceRadar", "ai-monitoring/AiMonitoringView", "rbac/RbacView",
            "automation/AutomationView", "online-sync/OnlineSyncView",
        ];
        let conn = migrated_conn();
        let mut stmt = conn.prepare("SELECT component_path FROM ui_components").unwrap();
        let paths: Vec<String> = stmt.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        for p in &paths {
            assert!(KNOWN.contains(&p.as_str()), "component_path {p} not in COMPONENT_MAP union");
        }
        assert_eq!(paths.len(), KNOWN.len(), "component_path set size drift");
    }
}
