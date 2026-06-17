//! Module `core-hr` over HTTP — the hub re-host of the desktop ESS commands
//! (`src-tauri/src/modules/core_hr.rs`): bearer login, profile read, and the
//! self-service update interceptor. Pipeline per the routing card:
//! web TSX → nginx edge → AEGIS gates (G2/G3 in `gates`, G1/G5/G7 in
//! `security`) → Postgres + hash-chained ledger.

use crate::gates;
use crate::security::{self, FieldVault};
use crate::AppState;
use axum::{
    extract::{Json, State},
    http::{HeaderMap, StatusCode},
};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use sqlx::Row;

const SESSION_TTL_HOURS: i64 = 8;
type ApiError = (StatusCode, String);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)] // AEGIS G2: unknown fields are a block, not a shrug
pub struct LoginRequest {
    employee_code: String,
    password: String,
    os: String,
    cpu: String,
    ram: String,
    ip_address: String,
    latitude: Option<f64>,
    longitude: Option<f64>,
}

#[derive(Serialize, Clone)]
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

#[derive(Serialize, Clone)]
pub struct UiModuleDto {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub icon: String,
    pub display_order: i32,
    pub components: Vec<UiComponentDto>,
}

#[derive(Serialize)]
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

#[derive(Serialize)]
pub struct LoginResponse {
    token: String,
    session: SessionDto,
}

#[derive(Serialize)]
pub struct ProfileDto {
    employee_code: String,
    full_name: String,
    email: String,
    department: Option<String>,
    designation: Option<String>,
    phone: Option<String>,
    personal_address: Option<String>,
    /// Never the raw value — masked to the last 4 characters in the hub core.
    bank_token_masked: Option<String>,
    clearance: u32,
    leave_clearance: u32,
    shift_clearance: u32,
    timesheet_clearance: u32,
    updated_at: String,
}

#[derive(Serialize)]
pub struct PeopleOverviewDto {
    profile: ProfileDto,
    active_people: u32,
    department_count: u32,
    accessible_people: u32,
    writable_fields: u32,
    can_write_personal: bool,
    can_write_financial: bool,
    manager_review: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileUpdate {
    phone: Option<String>,
    personal_address: Option<String>,
    bank_token: Option<String>,
}

/// POST /api/v1/auth/login — employee-code + password sign-in.
/// Argon2 password verification runs server-side; the plaintext password is
/// consumed here and never stored in any session, DTO, or log entry.
pub async fn get_role_permissions(db: &sqlx::PgPool, role_id: i64) -> Result<Vec<String>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT c.slug || ':' || p.action AS perm
         FROM role_permissions rp
         JOIN permissions p ON rp.permission_id = p.id
         JOIN ui_components c ON p.component_id = c.id
         WHERE rp.role_id = $1"
    )
    .bind(role_id)
    .fetch_all(db)
    .await?;

    let perms = rows.into_iter().map(|r| r.get::<String, _>("perm")).collect();
    Ok(perms)
}

pub async fn get_navigation_tree(db: &sqlx::PgPool, role_id: i64) -> Result<Vec<UiModuleDto>, sqlx::Error> {
    let modules_rows = sqlx::query(
        "SELECT id, name, slug, icon, display_order FROM ui_modules ORDER BY display_order ASC"
    )
    .fetch_all(db)
    .await?;

    let mut modules: Vec<UiModuleDto> = modules_rows.into_iter().map(|r| {
        UiModuleDto {
            id: r.get::<i64, _>("id"),
            name: r.get::<String, _>("name"),
            slug: r.get::<String, _>("slug"),
            icon: r.get::<String, _>("icon"),
            display_order: r.get::<i32, _>("display_order"),
            components: Vec::new(),
        }
    }).collect();

    let comp_rows = sqlx::query(
        "SELECT c.module_id, c.id, c.parent_component_id, c.name, c.slug, c.frontend_url, c.component_path, c.display_order, p.action
         FROM role_permissions rp
         JOIN permissions p ON rp.permission_id = p.id
         JOIN ui_components c ON p.component_id = c.id
         WHERE rp.role_id = $1
         ORDER BY c.display_order ASC"
    )
    .bind(role_id)
    .fetch_all(db)
    .await?;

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

    let comp_rows_parsed: Vec<ComponentRow> = comp_rows.into_iter().map(|r| {
        ComponentRow {
            module_id: r.get::<i64, _>("module_id"),
            id: r.get::<i64, _>("id"),
            parent_component_id: r.get::<Option<i64>, _>("parent_component_id"),
            name: r.get::<String, _>("name"),
            slug: r.get::<String, _>("slug"),
            frontend_url: r.get::<String, _>("frontend_url"),
            component_path: r.get::<String, _>("component_path"),
            display_order: r.get::<i32, _>("display_order"),
            action: r.get::<String, _>("action"),
        }
    }).collect();

    use std::collections::HashMap;
    let mut comp_map: HashMap<i64, (i64, UiComponentDto)> = HashMap::new();

    for row in comp_rows_parsed {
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

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, ApiError> {
    gates::check_len("employee_code", &req.employee_code, 100)
        .map_err(blocked)?;
    gates::validate_email_or_code("employee_code", &req.employee_code).map_err(blocked)?;

    // G1 check: enforce velocity lock
    security::check_velocity_lock(&req.employee_code)?;

    let row = sqlx::query(
        "SELECT id, employee_code, full_name, branch_id, department_id, role_id, password_hash, \
                clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, \
                timesheet_clearance_mask, payroll_clearance_mask \
         FROM employees \
         WHERE (employee_code = $1 OR LOWER(email) = LOWER($2)) AND status = 'active'"
    )
    .bind(&req.employee_code)
    .bind(&req.employee_code)
    .fetch_optional(&state.db)
    .await
    .map_err(internal)?;

    let row = match row {
        Some(r) => r,
        None => {
            let _ = security::record_login_failure(&req.employee_code);
            return Err((
                StatusCode::UNAUTHORIZED,
                "Access denied: invalid credentials".to_string(),
            ));
        }
    };

    let employee_id = row.get::<i64, _>("id");
    let employee_code = row.get::<String, _>("employee_code");
    let full_name = row.get::<String, _>("full_name");
    let branch_id = row.get::<Option<i64>, _>("branch_id");
    let department_id = row.get::<Option<i64>, _>("department_id");
    let role_id = row.get::<Option<i64>, _>("role_id");
    let password_hash = row.get::<Option<String>, _>("password_hash");
    let clearance_mask = row.get::<i64, _>("clearance_mask");
    let attendance_mask = row.get::<i64, _>("attendance_mask");
    let leave_clearance_mask = row.get::<i64, _>("leave_clearance_mask");
    let shift_clearance_mask = row.get::<i64, _>("shift_clearance_mask");
    let timesheet_clearance_mask = row.get::<i64, _>("timesheet_clearance_mask");
    let payroll_clearance_mask = row.get::<i64, _>("payroll_clearance_mask");

    // Argon2 credential check
    match &password_hash {
        Some(hash) => {
            if !verify_password_hub(&req.password, hash) {
                let _ = security::record_login_failure(&req.employee_code);
                return Err((
                    StatusCode::UNAUTHORIZED,
                    "Access denied: invalid credentials".to_string(),
                ));
            }
        }
        None => {
            return Err((
                StatusCode::UNAUTHORIZED,
                "Access denied: password not set — contact HR admin".to_string(),
            ));
        }
    }

    // Reset attempts on successful login
    let _ = security::record_login_success(&req.employee_code);

    // G1-lite workstation binding; the web surface defaults to "web".
    let workstation = headers
        .get("x-workstation-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty() && v.len() <= 128)
        .unwrap_or("web")
        .to_string();

    let token = Uuid::new_v4().to_string();
    let token_hash = security::sha256_hex(&token);
    let expires_at = Utc::now() + Duration::hours(SESSION_TTL_HOURS);

    let mut tx = state.db.begin().await.map_err(internal)?;
    sqlx::query(
        "INSERT INTO sessions (employee_id, workstation_fingerprint, token_hash, expires_at, revoked) \
         VALUES ($1, $2, $3, $4, false)",
    )
    .bind(employee_id)
    .bind(&workstation)
    .bind(&token_hash)
    .bind(expires_at)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    // Log the device details
    sqlx::query(
        "INSERT INTO login_device_logs (employee_id, session_id, os, cpu, ram, ip_address, latitude, longitude, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, now())"
    )
    .bind(employee_id)
    .bind(&token_hash)
    .bind(&req.os)
    .bind(&req.cpu)
    .bind(&req.ram)
    .bind(&req.ip_address)
    .bind(req.latitude)
    .bind(req.longitude)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    security::audit_append(&mut tx, Some(employee_id), "core_hr", "auth.login", None, None)
        .await
        .map_err(internal)?; // G7
    tx.commit().await.map_err(internal)?;

    let permissions = if let Some(r_id) = role_id {
        get_role_permissions(&state.db, r_id).await.map_err(internal)?
    } else {
        Vec::new()
    };

    let navigation_tree = if let Some(r_id) = role_id {
        get_navigation_tree(&state.db, r_id).await.map_err(internal)?
    } else {
        Vec::new()
    };

    Ok(Json(LoginResponse {
        token,
        session: SessionDto {
            employee_id,
            employee_code,
            full_name,
            clearance: clearance_mask as u32,
            attendance_clearance: attendance_mask as u32,
            leave_clearance: leave_clearance_mask as u32,
            shift_clearance: shift_clearance_mask as u32,
            timesheet_clearance: timesheet_clearance_mask as u32,
            payroll_clearance: payroll_clearance_mask as u32,
            role_id,
            department_id,
            branch_id,
            permissions,
            navigation_tree,
        },
    }))
}


/// GET /api/v1/profile — the session's own profile, PII decrypted in the core,
/// banking token masked before it ever touches the wire.
pub async fn get_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ProfileDto>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?; // G1
    security::require_clearance(&actor, security::READ_PROFILE, "READ_PROFILE")?; // G5
    let profile = load_profile(&state.db, &state.vault, actor.employee_id).await?;
    Ok(Json(profile))
}

/// GET /api/v1/people/overview — group-level People contract used by the
/// shared frontend to anchor the current profile in real headcount and access
/// scope data instead of static mock values.
pub async fn get_people_overview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<PeopleOverviewDto>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?; // G1
    security::require_clearance(&actor, security::READ_PROFILE, "READ_PROFILE")?; // G5

    let profile = load_profile(&state.db, &state.vault, actor.employee_id).await?;
    let active_people = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM employees WHERE status = 'active'",
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)? as u32;
    let department_count = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(DISTINCT department) FROM employees
         WHERE status = 'active' AND department IS NOT NULL AND btrim(department) <> ''",
    )
    .fetch_one(&state.db)
    .await
    .map_err(internal)? as u32;

    let can_write_personal = actor.clearance & security::WRITE_PERSONAL != 0;
    let can_write_financial = actor.clearance & security::WRITE_FINANCIAL != 0;
    let manager_review = actor.clearance & security::MANAGER_REVIEW != 0;
    let writable_fields =
        (if can_write_personal { 2 } else { 0 }) + (if can_write_financial { 1 } else { 0 });

    Ok(Json(PeopleOverviewDto {
        profile,
        active_people,
        department_count,
        accessible_people: if manager_review { active_people } else { 1 },
        writable_fields,
        can_write_personal,
        can_write_financial,
        manager_review,
    }))
}

/// PUT /api/v1/profile — the central self-service interceptor (PLAYBOOK_CORE_HR
/// Task 2). Identity constraint: a session may only mutate its own row
/// (anti-IDOR); financial fields additionally require WRITE_FINANCIAL.
pub async fn put_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(update): Json<ProfileUpdate>,
) -> Result<Json<ProfileDto>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?; // G1
    security::require_clearance(&actor, security::WRITE_PERSONAL, "WRITE_PERSONAL")?; // G5
    if update.bank_token.is_some() {
        // Financial mutation needs the elevated bit on top of WRITE_PERSONAL.
        security::require_clearance(&actor, security::WRITE_FINANCIAL, "WRITE_FINANCIAL")?;
    }

    // Run every gate BEFORE the first write — a blocked field must not leave a
    // half-applied update behind.
    let phone_clean = match &update.phone {
        Some(phone) => {
            gates::check_len("phone", phone, gates::MAX_PHONE_FIELD).map_err(blocked)?;
            let clean = gates::sanitize_text("phone", phone).map_err(blocked)?;
            if !clean
                .chars()
                .all(|c| c.is_ascii_digit() || " +-()".contains(c))
            {
                return Err(blocked(
                    "Blocked (G3): field 'phone' has invalid characters".to_string(),
                ));
            }
            Some(clean)
        }
        None => None,
    };
    let address_enc = match &update.personal_address {
        Some(address) => {
            gates::check_len("personal_address", address, gates::MAX_TEXT_FIELD)
                .map_err(blocked)?;
            let clean = gates::sanitize_text("personal_address", address).map_err(blocked)?;
            Some(state.vault.encrypt_field(&clean).map_err(internal)?) // PII never stored in the clear
        }
        None => None,
    };
    let bank_enc = match &update.bank_token {
        Some(bank) => {
            gates::check_len("bank_token", bank, gates::MAX_BANK_TOKEN_FIELD).map_err(blocked)?;
            let clean = gates::sanitize_text("bank_token", bank).map_err(blocked)?;
            if !clean.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err(blocked(
                    "Blocked (G3): field 'bank_token' must be alphanumeric".to_string(),
                ));
            }
            Some(state.vault.encrypt_field(&clean).map_err(internal)?)
        }
        None => None,
    };

    let before = load_profile(&state.db, &state.vault, actor.employee_id).await?;
    let before_hash =
        security::sha256_hex(&serde_json::to_string(&before).map_err(internal)?);

    let mut tx = state.db.begin().await.map_err(internal)?;
    if let Some(clean) = &phone_clean {
        sqlx::query("UPDATE employees SET phone = $1, updated_at = now() WHERE id = $2")
            .bind(clean)
            .bind(actor.employee_id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
    }
    if let Some(enc) = &address_enc {
        sqlx::query(
            "UPDATE employees SET personal_address_enc = $1, updated_at = now() WHERE id = $2",
        )
        .bind(enc)
        .bind(actor.employee_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    }
    if let Some(enc) = &bank_enc {
        sqlx::query("UPDATE employees SET bank_token_enc = $1, updated_at = now() WHERE id = $2")
            .bind(enc)
            .bind(actor.employee_id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
    }

    let after = load_profile(&mut *tx, &state.vault, actor.employee_id).await?;
    let after_hash = security::sha256_hex(&serde_json::to_string(&after).map_err(internal)?);
    security::audit_append(
        &mut tx,
        Some(actor.employee_id),
        "core_hr",
        "profile.self_service_update",
        Some(&before_hash),
        Some(&after_hash),
    )
    .await
    .map_err(internal)?; // G7
    tx.commit().await.map_err(internal)?;

    Ok(Json(after))
}

async fn load_profile<'e, E>(
    exec: E,
    vault: &FieldVault,
    employee_id: i64,
) -> Result<ProfileDto, ApiError>
where
    E: sqlx::PgExecutor<'e>,
{
    let row = sqlx::query_as::<
        _,
        (
            String,
            String,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            i64,
            i64,
            i64,
            i64,
            DateTime<Utc>,
        ),
    >(
        "SELECT employee_code, full_name, email, department, designation, phone, \
                 personal_address_enc, bank_token_enc, clearance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, updated_at \
          FROM employees WHERE id = $1",
    )
    .bind(employee_id)
    .fetch_one(exec)
    .await
    .map_err(internal)?;

    let personal_address = match row.6 {
        Some(enc) => Some(vault.decrypt_field(&enc).map_err(internal)?),
        None => None,
    };
    // The raw banking token never leaves the hub — mask in the core.
    let bank_token_masked = match row.7 {
        Some(enc) => {
            let raw = vault.decrypt_field(&enc).map_err(internal)?;
            let last4: String = raw
                .chars()
                .rev()
                .take(4)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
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
        updated_at: row.12.to_rfc3339(),
    })
}

fn verify_password_hub(password: &str, hash: &str) -> bool {
    use argon2::{Argon2, PasswordHash, PasswordVerifier};
    let parsed = match PasswordHash::new(hash) {
        Ok(h) => h,
        Err(_) => return false,
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

// ── Department Management (Core HR · MANAGER_REVIEW) ──────────────────────────
// Hub re-host of src-tauri/src/modules/core_hr.rs department CRUD. Runtime sqlx
// (no .sqlx cache dependency). Every mutation is ACID + audited.

#[derive(Serialize)]
pub struct BranchDto {
    pub id: i64,
    pub name: String,
}

#[derive(Serialize)]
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DepartmentInput {
    pub name: String,
    pub branch_id: i64,
    pub parent_id: Option<i64>,
    pub department_head_id: Option<i64>,
    pub budget_limit: f64,
}

pub async fn get_branches(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<BranchDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?; // G5

    let rows = sqlx::query_as::<_, (i64, String)>("SELECT id, name FROM branches ORDER BY name")
        .fetch_all(&state.db)
        .await
        .map_err(internal)?;
    Ok(Json(rows.into_iter().map(|(id, name)| BranchDto { id, name }).collect()))
}

pub async fn get_departments(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<DepartmentDto>>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?; // G5

    let rows = sqlx::query_as::<_, (i64, i64, String, Option<i64>, Option<String>, String, Option<i64>, Option<String>, f64, i64, DateTime<Utc>)>(
        "SELECT d.id, d.branch_id, b.name, d.parent_id, p.name, d.name, \
                d.department_head_id, h.full_name, d.budget_limit, \
                (SELECT COUNT(*) FROM employees e WHERE e.department_id = d.id AND e.status = 'active'), \
                d.created_at \
         FROM departments d \
         JOIN branches b ON d.branch_id = b.id \
         LEFT JOIN departments p ON d.parent_id = p.id \
         LEFT JOIN employees h ON d.department_head_id = h.id \
         ORDER BY b.name, d.name",
    )
    .fetch_all(&state.db)
    .await
    .map_err(internal)?;

    let list = rows
        .into_iter()
        .map(|r| DepartmentDto {
            id: r.0,
            branch_id: r.1,
            branch_name: r.2,
            parent_id: r.3,
            parent_name: r.4,
            name: r.5,
            department_head_id: r.6,
            head_name: r.7,
            budget_limit: r.8,
            member_count: r.9,
            created_at: r.10.to_rfc3339(),
        })
        .collect();
    Ok(Json(list))
}

pub async fn create_department(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<DepartmentInput>,
) -> Result<Json<i64>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?; // G5

    let name = gates::sanitize_text("name", &req.name).map_err(blocked)?;
    if name.trim().is_empty() {
        return Err(blocked("Department name is required".to_string()));
    }
    if req.budget_limit < 0.0 {
        return Err(blocked("Budget limit cannot be negative".to_string()));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    let id = sqlx::query_scalar::<_, i64>(
        "INSERT INTO departments (branch_id, parent_id, name, department_head_id, budget_limit, created_at) \
         VALUES ($1, $2, $3, $4, $5, now()) RETURNING id",
    )
    .bind(req.branch_id)
    .bind(req.parent_id)
    .bind(name.trim())
    .bind(req.department_head_id)
    .bind(req.budget_limit)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;
    security::audit_append(&mut tx, Some(actor.employee_id), "core_hr", "department.create", None, Some(&id.to_string()))
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json(id))
}

pub async fn update_department(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
    Json(req): Json<DepartmentInput>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?; // G5

    let name = gates::sanitize_text("name", &req.name).map_err(blocked)?;
    if name.trim().is_empty() {
        return Err(blocked("Department name is required".to_string()));
    }
    if req.parent_id == Some(id) {
        return Err(blocked("A department cannot be its own parent".to_string()));
    }
    if req.budget_limit < 0.0 {
        return Err(blocked("Budget limit cannot be negative".to_string()));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    let rows = sqlx::query(
        "UPDATE departments SET branch_id = $1, parent_id = $2, name = $3, department_head_id = $4, budget_limit = $5 WHERE id = $6",
    )
    .bind(req.branch_id)
    .bind(req.parent_id)
    .bind(name.trim())
    .bind(req.department_head_id)
    .bind(req.budget_limit)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?
    .rows_affected();
    if rows == 0 {
        return Err((StatusCode::NOT_FOUND, "Department not found".to_string()));
    }
    security::audit_append(&mut tx, Some(actor.employee_id), "core_hr", "department.update", None, Some(&id.to_string()))
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json("Department updated".to_string()))
}

pub async fn delete_department(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::extract::Path(id): axum::extract::Path<i64>,
) -> Result<Json<String>, ApiError> {
    let actor = security::authenticate(&state.db, &headers).await?;
    security::require_clearance(&actor, security::MANAGER_REVIEW, "MANAGER_REVIEW")?; // G5

    let members = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM employees WHERE department_id = $1 AND status = 'active'",
    )
    .bind(id)
    .fetch_one(&state.db)
    .await
    .map_err(internal)?;
    if members > 0 {
        return Err(blocked(format!("Cannot delete: {members} active employee(s) still assigned to this department")));
    }

    let mut tx = state.db.begin().await.map_err(internal)?;
    let rows = sqlx::query("DELETE FROM departments WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?
        .rows_affected();
    if rows == 0 {
        return Err((StatusCode::NOT_FOUND, "Department not found".to_string()));
    }
    security::audit_append(&mut tx, Some(actor.employee_id), "core_hr", "department.delete", Some(&id.to_string()), None)
        .await
        .map_err(internal)?;
    tx.commit().await.map_err(internal)?;
    Ok(Json("Department deleted".to_string()))
}

/// Gate blocks surface as 422 with the uniform "Blocked (G2/G3): …" strings.
fn blocked(msg: String) -> ApiError {
    (StatusCode::UNPROCESSABLE_ENTITY, msg)
}

fn internal<E: std::fmt::Display>(e: E) -> ApiError {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        format!("storage error: {e}"),
    )
}
