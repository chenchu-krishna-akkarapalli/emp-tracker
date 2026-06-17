//! Local storage core: SQLite (WAL) + field-level AEAD encryption for PII +
//! the append-only, hash-chained audit ledger (AEGIS G7).
//!
//! Encryption: ChaCha20-Poly1305 per PLAYBOOK_HR_DOCUMENT_MANAGEMENT's algorithm
//! choice. The vault key is generated once per workstation; wrapping it with
//! Windows DPAPI is the P1 hardening step.

use chacha20poly1305::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    ChaCha20Poly1305, Key, Nonce,
};
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tauri::Manager;

static APP_DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

pub struct Db {
    pub conn: Mutex<Connection>,
    cipher: ChaCha20Poly1305,
    /// sha256(vault key), first 16 hex chars — device identity, not key material.
    workstation_tag: String,
}

pub fn init(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir: PathBuf = app.path().app_data_dir()?;
    fs::create_dir_all(&data_dir)?;

    let key = load_or_create_key(data_dir.join("vault.key"))?;
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));

    let conn = Connection::open(data_dir.join("hrms.db"))?;
    conn.execute_batch(
        r#"
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;
        "#,
    )?;
    migrate(&conn)?;
    seed_if_empty(&conn)?;
    let _ = APP_DATA_DIR.set(data_dir.clone());
    verify_audit_chain(&conn).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

    // Stable, non-secret workstation identity: sha256(vault key), first 16 hex
    // chars. Attached to hub sync envelopes (`x-workstation-id`) and punch
    // signatures — the key itself never leaves this module.
    let workstation_tag = hex::encode(Sha256::digest(&key))[..16].to_string();

    app.manage(Db {
        conn: Mutex::new(conn),
        cipher,
        workstation_tag,
    });
    Ok(())
}

/// Returns true if `column` already exists in `table`.
/// Used to guard `ALTER TABLE … ADD COLUMN` statements that SQLite does not
/// support with `IF NOT EXISTS`.
fn column_exists(conn: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let exists = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .any(|r| r.map(|n| n.to_lowercase() == column.to_lowercase()).unwrap_or(false));
    Ok(exists)
}

/// Versioned schema migrations via `PRAGMA user_version`.
///
/// * v1 — base shape (employees + audit_ledger). `IF NOT EXISTS` keeps this a
///   no-op over the pre-versioning dev DB (which reports user_version 0 but
///   already has the v1 tables), so both paths converge here.
/// * v2 — attendance (PLAYBOOK_TIME_ATTENDANCE Task 3): employees.attendance_mask
///   + the offline punch_queue. Seeds need no change: DEFAULT 1 grants CAN_PUNCH.
pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;

    if version < 1 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS employees (
                id                   INTEGER PRIMARY KEY,
                employee_code        TEXT NOT NULL UNIQUE,
                full_name            TEXT NOT NULL,
                email                TEXT NOT NULL UNIQUE,
                department           TEXT,
                designation          TEXT,
                phone                TEXT,
                personal_address_enc TEXT,
                bank_token_enc       TEXT,
                clearance_mask       INTEGER NOT NULL DEFAULT 1,
                status               TEXT NOT NULL DEFAULT 'active',
                updated_at           TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS audit_ledger (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                actor_id    INTEGER,
                module      TEXT NOT NULL,
                action      TEXT NOT NULL,
                before_hash TEXT,
                after_hash  TEXT,
                prev_hash   TEXT,
                entry_hash  TEXT NOT NULL,
                created_at  TEXT NOT NULL
            );

            PRAGMA user_version = 1;
            "#,
        )?;
    }

    if version < 2 {
        conn.execute_batch(
            r#"
            ALTER TABLE employees ADD COLUMN attendance_mask INTEGER NOT NULL DEFAULT 1;

            CREATE TABLE IF NOT EXISTS punch_queue (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id INTEGER NOT NULL,
                event_type  TEXT NOT NULL CHECK(event_type IN ('in','out')),
                occurred_at TEXT NOT NULL,
                device_sig  TEXT NOT NULL,
                created_at  TEXT NOT NULL,
                synced_at   TEXT NULL
            );

            PRAGMA user_version = 2;
            "#,
        )?;
    }

    if version < 3 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS login_attempts (
                employee_code TEXT PRIMARY KEY,
                attempts      INTEGER NOT NULL DEFAULT 0,
                locked_until  TEXT NULL
            );

            CREATE TABLE IF NOT EXISTS local_sessions (
                session_id      TEXT PRIMARY KEY,
                employee_id     INTEGER NOT NULL,
                workstation_tag TEXT NOT NULL,
                created_at      TEXT NOT NULL,
                expires_at      TEXT NOT NULL,
                FOREIGN KEY(employee_id) REFERENCES employees(id)
            );

            PRAGMA user_version = 3;
            "#,
        )?;
    }

    if version < 4 {
        conn.execute_batch(
            r#"
            ALTER TABLE employees ADD COLUMN leave_clearance_mask INTEGER NOT NULL DEFAULT 3;

            CREATE TABLE IF NOT EXISTS leave_balances (
                employee_id          INTEGER NOT NULL,
                leave_type           TEXT NOT NULL CHECK(leave_type IN ('CasualLeave', 'SickLeave', 'EarnedLeave', 'LossOfPay')),
                balance              REAL NOT NULL DEFAULT 0.0,
                updated_at           TEXT NOT NULL,
                PRIMARY KEY(employee_id, leave_type),
                FOREIGN KEY(employee_id) REFERENCES employees(id)
            );

            CREATE TABLE IF NOT EXISTS leave_requests (
                id                   INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id          INTEGER NOT NULL,
                leave_type           TEXT NOT NULL CHECK(leave_type IN ('CasualLeave', 'SickLeave', 'EarnedLeave', 'LossOfPay')),
                start_date           TEXT NOT NULL,
                end_date             TEXT NOT NULL,
                days                 REAL NOT NULL,
                loss_of_pay_days     REAL NOT NULL DEFAULT 0.0,
                status               TEXT NOT NULL CHECK(status IN ('Draft', 'PendingManager', 'Approved', 'Rejected')),
                reason               TEXT NOT NULL,
                created_at           TEXT NOT NULL,
                updated_at           TEXT NOT NULL,
                FOREIGN KEY(employee_id) REFERENCES employees(id)
            );

            PRAGMA user_version = 4;
            "#,
        )?;
    }

    if version < 5 {
        conn.execute_batch(
            r#"
            ALTER TABLE employees ADD COLUMN shift_clearance_mask INTEGER NOT NULL DEFAULT 1;

            CREATE TABLE IF NOT EXISTS shift_templates (
                id         INTEGER PRIMARY KEY,
                name       TEXT NOT NULL UNIQUE,
                slot_mask  INTEGER NOT NULL,
                color      TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS rota_assignments (
                id                INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id       INTEGER NOT NULL REFERENCES employees(id),
                shift_id          INTEGER REFERENCES shift_templates(id) ON DELETE SET NULL,
                date_string       TEXT NOT NULL CHECK(length(date_string) = 10),
                slot_mask         INTEGER NOT NULL,
                override_conflict INTEGER NOT NULL DEFAULT 0,
                created_at        TEXT NOT NULL,
                updated_at        TEXT NOT NULL,
                UNIQUE(employee_id, date_string)
            );

            PRAGMA user_version = 5;
            "#,
        )?;
    }

    if version < 6 {
        conn.execute_batch(
            r#"
            ALTER TABLE employees ADD COLUMN timesheet_clearance_mask INTEGER NOT NULL DEFAULT 1;

            CREATE TABLE IF NOT EXISTS projects (
                id            INTEGER PRIMARY KEY,
                name          TEXT NOT NULL UNIQUE,
                customer_name TEXT NOT NULL,
                created_at    TEXT NOT NULL,
                updated_at    TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS project_tasks (
                id            INTEGER PRIMARY KEY,
                project_id    INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                name          TEXT NOT NULL,
                is_billable   INTEGER NOT NULL DEFAULT 1,
                billing_rate  REAL NOT NULL DEFAULT 0.0,
                created_at    TEXT NOT NULL,
                updated_at    TEXT NOT NULL,
                UNIQUE(project_id, name)
            );

            CREATE TABLE IF NOT EXISTS project_allocations (
                project_id  INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                employee_id INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                PRIMARY KEY(project_id, employee_id)
            );

            CREATE TABLE IF NOT EXISTS timesheet_entries (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id   INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                task_id       INTEGER NOT NULL REFERENCES project_tasks(id) ON DELETE CASCADE,
                date_string   TEXT NOT NULL CHECK(length(date_string) = 10),
                hours         REAL NOT NULL CHECK(hours > 0.0 AND hours <= 24.0),
                notes         TEXT,
                status        TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft', 'submitted', 'approved', 'rejected')),
                created_at    TEXT NOT NULL,
                updated_at    TEXT NOT NULL,
                UNIQUE(employee_id, task_id, date_string)
            );

            PRAGMA user_version = 6;
            "#,
        )?;
    }

    if version < 7 {
        conn.execute_batch(
            r#"
            ALTER TABLE employees ADD COLUMN payroll_clearance_mask INTEGER NOT NULL DEFAULT 1;

            CREATE TABLE IF NOT EXISTS salary_structures (
                id          INTEGER PRIMARY KEY,
                name        TEXT NOT NULL UNIQUE,
                basic_pct   REAL NOT NULL DEFAULT 0.40,
                hra_pct     REAL NOT NULL DEFAULT 0.20,
                special_pct REAL NOT NULL DEFAULT 0.30,
                pt_monthly  REAL NOT NULL DEFAULT 200.0,
                created_at  TEXT NOT NULL,
                updated_at  TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS employee_salaries (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id    INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                structure_id   INTEGER NOT NULL REFERENCES salary_structures(id),
                annual_ctc     REAL NOT NULL DEFAULT 0.0,
                effective_from TEXT NOT NULL,
                created_at     TEXT NOT NULL,
                updated_at     TEXT NOT NULL,
                UNIQUE(employee_id, effective_from)
            );

            CREATE TABLE IF NOT EXISTS payroll_periods (
                id                  INTEGER PRIMARY KEY AUTOINCREMENT,
                period_label        TEXT NOT NULL UNIQUE,
                start_date          TEXT NOT NULL,
                end_date            TEXT NOT NULL,
                process_mode        TEXT NOT NULL DEFAULT 'auto'
                    CHECK(process_mode IN ('auto','manual','hybrid')),
                status              TEXT NOT NULL DEFAULT 'draft'
                    CHECK(status IN ('draft','processing','review','approved','releasing','paid')),
                readiness_checked_at TEXT,
                auto_release_at     TEXT,
                created_at          TEXT NOT NULL,
                updated_at          TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS payroll_entries (
                id                INTEGER PRIMARY KEY AUTOINCREMENT,
                period_id         INTEGER NOT NULL REFERENCES payroll_periods(id) ON DELETE CASCADE,
                employee_id       INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                gross_salary      REAL NOT NULL DEFAULT 0.0,
                basic_pay         REAL NOT NULL DEFAULT 0.0,
                hra               REAL NOT NULL DEFAULT 0.0,
                special_allowance REAL NOT NULL DEFAULT 0.0,
                lop_days          REAL NOT NULL DEFAULT 0.0,
                lop_deduction     REAL NOT NULL DEFAULT 0.0,
                pf_employee       REAL NOT NULL DEFAULT 0.0,
                esi_employee      REAL NOT NULL DEFAULT 0.0,
                pt                REAL NOT NULL DEFAULT 0.0,
                tds               REAL NOT NULL DEFAULT 0.0,
                net_salary        REAL NOT NULL DEFAULT 0.0,
                prev_net_salary   REAL,
                variance_pct      REAL,
                anomaly_flags     TEXT NOT NULL DEFAULT '',
                readiness_score   INTEGER NOT NULL DEFAULT 0,
                status            TEXT NOT NULL DEFAULT 'draft'
                    CHECK(status IN ('draft','reviewed','approved','paid')),
                created_at        TEXT NOT NULL,
                updated_at        TEXT NOT NULL,
                UNIQUE(period_id, employee_id)
            );

            CREATE TABLE IF NOT EXISTS payroll_entry_adjustments (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                entry_id      INTEGER NOT NULL REFERENCES payroll_entries(id) ON DELETE CASCADE,
                adjusted_by   INTEGER NOT NULL REFERENCES employees(id),
                field_name    TEXT NOT NULL,
                old_value     REAL NOT NULL,
                new_value     REAL NOT NULL,
                justification TEXT NOT NULL,
                created_at    TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS payslip_releases (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                period_id   INTEGER NOT NULL REFERENCES payroll_periods(id) ON DELETE CASCADE,
                employee_id INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                released_by INTEGER NOT NULL REFERENCES employees(id),
                released_at TEXT,
                scheduled_at TEXT,
                status      TEXT NOT NULL DEFAULT 'pending'
                    CHECK(status IN ('pending','scheduled','released')),
                UNIQUE(period_id, employee_id)
            );

            CREATE TABLE IF NOT EXISTS tax_declarations (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id     INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                fiscal_year     TEXT NOT NULL,
                section_80c     REAL NOT NULL DEFAULT 0.0,
                section_80d     REAL NOT NULL DEFAULT 0.0,
                hra_exemption   REAL NOT NULL DEFAULT 0.0,
                declared_at     TEXT NOT NULL,
                updated_at      TEXT NOT NULL,
                UNIQUE(employee_id, fiscal_year)
            );

            CREATE TABLE IF NOT EXISTS notifications (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id   INTEGER REFERENCES employees(id) ON DELETE CASCADE,
                branch_id     INTEGER REFERENCES branches(id) ON DELETE CASCADE,
                department_id INTEGER REFERENCES departments(id) ON DELETE CASCADE,
                kind          TEXT NOT NULL CHECK(kind IN ('payslip_released','payroll_approved','tax_reminder','system','leave_applied','leave_approved','leave_rejected')),
                title         TEXT NOT NULL,
                body          TEXT NOT NULL,
                payload_json  TEXT,
                read_at       TEXT,
                created_at    TEXT NOT NULL
            );

            PRAGMA user_version = 7;
            "#,
        )?;
    }

    if version < 8 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS roles (
                id                      INTEGER PRIMARY KEY,
                name                    TEXT NOT NULL UNIQUE,
                description             TEXT NOT NULL DEFAULT '',
                is_system               INTEGER NOT NULL DEFAULT 0,
                clearance_mask          INTEGER NOT NULL DEFAULT 0,
                attendance_mask         INTEGER NOT NULL DEFAULT 0,
                leave_clearance_mask    INTEGER NOT NULL DEFAULT 0,
                shift_clearance_mask    INTEGER NOT NULL DEFAULT 0,
                timesheet_clearance_mask INTEGER NOT NULL DEFAULT 0,
                payroll_clearance_mask  INTEGER NOT NULL DEFAULT 0,
                created_at              TEXT NOT NULL,
                updated_at              TEXT NOT NULL
            );

            ALTER TABLE employees ADD COLUMN role_id INTEGER REFERENCES roles(id);

            PRAGMA user_version = 8;
            "#,
        )?;
    }

    if version < 9 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS metric_snapshots (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                metric_key      TEXT NOT NULL,
                period_stamp    TEXT NOT NULL,
                dimension_hash  TEXT NOT NULL,
                value           REAL NOT NULL,
                dimensions_json TEXT NOT NULL,
                created_at      TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_metric_snapshots_key_period ON metric_snapshots(metric_key, period_stamp);

            ALTER TABLE employees ADD COLUMN ai_budget_limit REAL NOT NULL DEFAULT 50.0;
            ALTER TABLE employees ADD COLUMN ai_model_tier TEXT NOT NULL DEFAULT 'standard';
            ALTER TABLE employees ADD COLUMN ai_float_enabled INTEGER NOT NULL DEFAULT 1;
            ALTER TABLE employees ADD COLUMN ai_float_opacity REAL NOT NULL DEFAULT 0.85;
            ALTER TABLE employees ADD COLUMN ai_tray_enabled INTEGER NOT NULL DEFAULT 1;
            ALTER TABLE employees ADD COLUMN ai_hover_details INTEGER NOT NULL DEFAULT 1;
            ALTER TABLE employees ADD COLUMN ai_alert_threshold REAL NOT NULL DEFAULT 5.0;
            ALTER TABLE employees ADD COLUMN ai_sound_enabled INTEGER NOT NULL DEFAULT 1;

            CREATE TABLE IF NOT EXISTS ai_usage_telemetry (
                id           INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id  INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                model_name   TEXT NOT NULL,
                token_input  INTEGER NOT NULL,
                token_output INTEGER NOT NULL,
                cost         REAL NOT NULL,
                context      TEXT NOT NULL,
                created_at   TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS ai_session_windows (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id     INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                session_start   TEXT NOT NULL,
                session_end     TEXT NOT NULL,
                budget_consumed REAL NOT NULL DEFAULT 0.0,
                is_active       INTEGER NOT NULL DEFAULT 1
            );

            PRAGMA user_version = 9;
            "#,
        )?;
    }

    if version < 10 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS provider_usage_archive (
                employee_id INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                provider    TEXT NOT NULL,
                snapshot    TEXT NOT NULL,
                source      TEXT NOT NULL,
                fetched_at  TEXT NOT NULL,
                PRIMARY KEY (employee_id, provider)
            );

            PRAGMA user_version = 10;
            "#,
        )?;
    }

    if version < 11 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS secure_documents (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id   INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                title         TEXT NOT NULL,
                document_type TEXT NOT NULL CHECK(document_type IN ('Policy', 'Contract', 'Tax_ID')),
                file_hash     TEXT NOT NULL,
                signature     TEXT,
                signed_at     TEXT,
                status        TEXT NOT NULL DEFAULT 'Draft' CHECK(status IN ('Draft', 'Signed', 'Locked')),
                created_at    TEXT NOT NULL,
                updated_at    TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS candidates (
                id               INTEGER PRIMARY KEY AUTOINCREMENT,
                name             TEXT NOT NULL,
                email            TEXT NOT NULL UNIQUE,
                onboarding_stage TEXT NOT NULL CHECK(onboarding_stage IN ('Sourced', 'PreOnboarding', 'Converted')),
                mapped_equipment TEXT NOT NULL DEFAULT '[]',
                created_at       TEXT NOT NULL,
                updated_at       TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS onboarding_tasks (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id     INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                task_name       TEXT NOT NULL,
                department_mask INTEGER NOT NULL,
                status          TEXT NOT NULL CHECK(status IN ('Blocked', 'Pending', 'Completed')),
                dependency_id   INTEGER REFERENCES onboarding_tasks(id) ON DELETE SET NULL,
                document_id     INTEGER REFERENCES secure_documents(id) ON DELETE SET NULL,
                created_at      TEXT NOT NULL,
                updated_at      TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS exit_requests (
                id                INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id       INTEGER NOT NULL UNIQUE REFERENCES employees(id) ON DELETE CASCADE,
                category          TEXT NOT NULL CHECK(category IN ('Resignation', 'Termination', 'Deceased')),
                reason            TEXT NOT NULL,
                last_working_day  TEXT NOT NULL,
                status            TEXT NOT NULL CHECK(status IN ('Draft', 'PendingClearance', 'Approved', 'Rejected')),
                created_at        TEXT NOT NULL,
                updated_at        TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS exit_clearances (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                exit_request_id INTEGER NOT NULL REFERENCES exit_requests(id) ON DELETE CASCADE,
                department      TEXT NOT NULL CHECK(department IN ('IT', 'Finance', 'HR', 'Operations')),
                signed_off_by   INTEGER REFERENCES employees(id) ON DELETE SET NULL,
                signed_off_at   TEXT,
                status          TEXT NOT NULL DEFAULT 'Pending' CHECK(status IN ('Pending', 'Completed')),
                UNIQUE(exit_request_id, department)
            );

            PRAGMA user_version = 11;
            "#,
        )?;
    }

    if version < 12 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS interns (
                id         INTEGER PRIMARY KEY,
                name       TEXT NOT NULL,
                email      TEXT NOT NULL UNIQUE,
                start_date TEXT NOT NULL,
                end_date   TEXT NOT NULL,
                status     TEXT NOT NULL DEFAULT 'Interning' CHECK(status IN ('Interning', 'Converted', 'Extended', 'Terminated')),
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS login_device_logs (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                session_id  TEXT NOT NULL,
                os          TEXT NOT NULL,
                cpu         TEXT NOT NULL,
                ram         TEXT NOT NULL,
                ip_address  TEXT NOT NULL,
                latitude    REAL,
                longitude   REAL,
                created_at  TEXT NOT NULL
            );

            PRAGMA user_version = 12;
            "#,
        )?;
    }

    if version < 13 {
        conn.execute_batch(
            r#"
            ALTER TABLE employees ADD COLUMN password_hash TEXT;
            PRAGMA user_version = 13;
            "#,
        )?;
    }

    if version < 14 {
        let demo_hash = hash_password("password");
        conn.execute(
            "UPDATE employees SET password_hash = ?1 \
             WHERE employee_code IN ('EMP-9000', 'EMP-0001') AND password_hash IS NULL",
            rusqlite::params![demo_hash],
        )?;
        conn.execute_batch("PRAGMA user_version = 14;")?;
    }

    if version < 15 {
        conn.execute_batch(
            r#"
            ALTER TABLE punch_queue ADD COLUMN device_fp    TEXT;
            ALTER TABLE punch_queue ADD COLUMN device_os    TEXT;
            ALTER TABLE punch_queue ADD COLUMN device_specs TEXT;
            ALTER TABLE punch_queue ADD COLUMN ip_address   TEXT;
            ALTER TABLE punch_queue ADD COLUMN latitude     REAL;
            ALTER TABLE punch_queue ADD COLUMN longitude    REAL;
            ALTER TABLE punch_queue ADD COLUMN chain_hash   TEXT;
            PRAGMA user_version = 15;
            "#,
        )?;
    }

    if version < 16 {
        conn.execute_batch(
            r#"
            ALTER TABLE punch_queue ADD COLUMN device_type TEXT;
            PRAGMA user_version = 16;
            "#,
        )?;
    }

    if version < 17 {
        let now = chrono::Utc::now().to_rfc3339();
        for (id, code, name, email, dept, title, clr, att, leave, shift, ts, pay, pass) in [
            (1000, "EMP-1000", "Krishna HR Admin",
             "Krishna.hr@gmail.com", "Human Resources", "HR Administrator", 15, 15, 15, 15, 15, 15, "KrishnaHRSecure2026!"),
            (2000, "EMP-2000", "Ravi Project Manager",
             "krishnanord@gmail.com", "Engineering", "Project Manager", 15, 5, 7, 7, 7, 1, "KrishnaNord2026!"),
            (3000, "EMP-3000", "Meera Team Lead",
             "krishnacancan143@gmail.com", "Engineering", "Team Lead", 7, 1, 3, 1, 1, 1, "KrishnaCanCan2026!"),
            (5000, "EMP-5000", "David Executive",
             "akkarapallichenchukrishna@gmail.com", "Human Resources", "Executive Director", 15, 1, 15, 1, 15, 15, "KrishnaSecure2026!"),
        ] {
            let pass_hash = hash_password(pass);
            conn.execute(
                "INSERT INTO employees (id, employee_code, full_name, email, department, designation, clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask, password_hash, status, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'active', ?14)
                 ON CONFLICT(employee_code) DO UPDATE SET
                     full_name = excluded.full_name,
                     email = excluded.email,
                     department = excluded.department,
                     designation = excluded.designation,
                     clearance_mask = excluded.clearance_mask,
                     attendance_mask = excluded.attendance_mask,
                     leave_clearance_mask = excluded.leave_clearance_mask,
                     shift_clearance_mask = excluded.shift_clearance_mask,
                     timesheet_clearance_mask = excluded.timesheet_clearance_mask,
                     payroll_clearance_mask = excluded.payroll_clearance_mask,
                     password_hash = excluded.password_hash,
                     status = 'active'",
                rusqlite::params![id, code, name, email, dept, title, clr, att, leave, shift, ts, pay, pass_hash, &now],
            )?;
        }

        let mut stmt = conn.prepare(
            "SELECT id FROM employees WHERE employee_code IN ('EMP-1000', 'EMP-2000', 'EMP-3000', 'EMP-5000')",
        )?;
        let ids = stmt
            .query_map([], |r| r.get::<_, i64>(0))?
            .collect::<Result<Vec<i64>, _>>()?;
        for id in ids {
            for lt in &["CasualLeave", "SickLeave", "EarnedLeave", "LossOfPay"] {
                let bal = if *lt == "CasualLeave" || *lt == "SickLeave" { 10.0 } else { 0.0 };
                conn.execute(
                    "INSERT OR IGNORE INTO leave_balances (employee_id, leave_type, balance, updated_at)
                     VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![id, lt, bal, now],
                )?;
            }
        }

        conn.execute(
            "UPDATE employees SET status = 'terminated' WHERE employee_code IN ('EMP-9000', 'EMP-0001')",
            [],
        )?;
        conn.execute_batch("PRAGMA user_version = 17;")?;
    }

    if version < 18 {
        // Create new tables — all idempotent via IF NOT EXISTS
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS organizations (
                id         INTEGER PRIMARY KEY,
                name       TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS branches (
                id              INTEGER PRIMARY KEY,
                organization_id INTEGER NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
                name            TEXT NOT NULL,
                timezone        TEXT NOT NULL DEFAULT 'UTC',
                location_data   TEXT,
                created_at      TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS departments (
                id         INTEGER PRIMARY KEY,
                branch_id  INTEGER NOT NULL REFERENCES branches(id) ON DELETE CASCADE,
                parent_id  INTEGER REFERENCES departments(id) ON DELETE SET NULL,
                name       TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS ui_modules (
                id            INTEGER PRIMARY KEY,
                name          TEXT NOT NULL,
                slug          TEXT UNIQUE NOT NULL,
                icon          TEXT NOT NULL,
                display_order INTEGER NOT NULL DEFAULT 0,
                created_at    TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS ui_components (
                id                  INTEGER PRIMARY KEY,
                module_id           INTEGER NOT NULL REFERENCES ui_modules(id) ON DELETE CASCADE,
                parent_component_id INTEGER REFERENCES ui_components(id) ON DELETE SET NULL,
                name                TEXT NOT NULL,
                slug                TEXT NOT NULL,
                frontend_url        TEXT NOT NULL,
                component_path      TEXT NOT NULL,
                display_order       INTEGER NOT NULL DEFAULT 0,
                created_at          TEXT NOT NULL,
                UNIQUE(module_id, slug)
            );

            CREATE TABLE IF NOT EXISTS permissions (
                id           INTEGER PRIMARY KEY,
                component_id INTEGER NOT NULL REFERENCES ui_components(id) ON DELETE CASCADE,
                action       TEXT NOT NULL,
                created_at   TEXT NOT NULL,
                UNIQUE(component_id, action)
            );

            CREATE TABLE IF NOT EXISTS role_permissions (
                role_id       INTEGER NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
                permission_id INTEGER NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
                PRIMARY KEY (role_id, permission_id)
            );
            "#,
        )?;

        // ALTER TABLE guards — SQLite has no ADD COLUMN IF NOT EXISTS, so we
        // probe PRAGMA table_info before each statement to stay idempotent.
        if !column_exists(conn, "roles", "department_id")? {
            conn.execute_batch(
                "ALTER TABLE roles ADD COLUMN department_id INTEGER REFERENCES departments(id) ON DELETE CASCADE;",
            )?;
        }
        if !column_exists(conn, "roles", "rank_level")? {
            conn.execute_batch(
                "ALTER TABLE roles ADD COLUMN rank_level INTEGER NOT NULL DEFAULT 1;",
            )?;
        }
        if !column_exists(conn, "employees", "branch_id")? {
            conn.execute_batch(
                "ALTER TABLE employees ADD COLUMN branch_id INTEGER REFERENCES branches(id) ON DELETE SET NULL;",
            )?;
        }
        if !column_exists(conn, "employees", "department_id")? {
            conn.execute_batch(
                "ALTER TABLE employees ADD COLUMN department_id INTEGER REFERENCES departments(id) ON DELETE SET NULL;",
            )?;
        }

        let now = chrono::Utc::now().to_rfc3339();

        // Seed organizations, branches, and departments
        conn.execute(
            "INSERT OR IGNORE INTO organizations (id, name, created_at) VALUES (1, 'Enterprise Corp', ?1)",
            [&now],
        )?;

        conn.execute(
            "INSERT OR IGNORE INTO branches (id, organization_id, name, timezone, created_at) \
             VALUES (1, 1, 'HQ Branch', 'UTC', ?1)",
            [&now],
        )?;

        conn.execute(
            "INSERT OR IGNORE INTO departments (id, branch_id, parent_id, name, created_at) \
             VALUES (10, 1, NULL, 'Human Resources', ?1)",
            [&now],
        )?;

        conn.execute(
            "INSERT OR IGNORE INTO departments (id, branch_id, parent_id, name, created_at) \
             VALUES (20, 1, NULL, 'Engineering', ?1)",
            [&now],
        )?;

        // Ensure roles exist and are updated
        conn.execute(
            "INSERT OR IGNORE INTO roles (id, name, description, is_system, clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask, created_at, updated_at) \
             VALUES (101, 'HR Administrator', 'Built-in HR administrator role with full access across all modules.', 1, 15, 15, 15, 15, 15, 15, ?1, ?1)",
            [&now],
        )?;

        conn.execute(
            "INSERT OR IGNORE INTO roles (id, name, description, is_system, rank_level, created_at, updated_at) \
             VALUES (102, 'Project Manager', 'Project Manager role template', 0, 2, ?1, ?1)",
            [&now],
        )?;

        conn.execute(
            "INSERT OR IGNORE INTO roles (id, name, description, is_system, rank_level, created_at, updated_at) \
             VALUES (103, 'Team Lead', 'Team Lead role template', 0, 1, ?1, ?1)",
            [&now],
        )?;

        conn.execute(
            "INSERT OR IGNORE INTO roles (id, name, description, is_system, rank_level, clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask, created_at, updated_at) \
             VALUES (105, 'Executive Director', 'Executive Director role template', 0, 4, 15, 1, 15, 1, 15, 15, ?1, ?1)",
            [&now],
        )?;

        // Bind roles to departments
        conn.execute("UPDATE roles SET department_id = 10, rank_level = 3 WHERE id = 101", [])?;
        conn.execute("UPDATE roles SET department_id = 20, rank_level = 2 WHERE id = 102", [])?;
        conn.execute("UPDATE roles SET department_id = 20, rank_level = 1 WHERE id = 103", [])?;
        conn.execute("UPDATE roles SET department_id = 10, rank_level = 4 WHERE id = 105", [])?;

        // Map seeded employees to hierarchy
        conn.execute("UPDATE employees SET branch_id = 1, department_id = 10, role_id = 101 WHERE employee_code = 'EMP-1000'", [])?;
        conn.execute("UPDATE employees SET branch_id = 1, department_id = 20, role_id = 102 WHERE employee_code = 'EMP-2000'", [])?;
        conn.execute("UPDATE employees SET branch_id = 1, department_id = 20, role_id = 103 WHERE employee_code = 'EMP-3000'", [])?;
        conn.execute("UPDATE employees SET branch_id = 1, department_id = 10, role_id = 105 WHERE employee_code = 'EMP-5000'", [])?;

        // Seed 7 UI Modules
        for (m_id, m_name, m_slug, m_icon, m_order) in [
            (1, "People Hub", "people", "FolderIcon", 1),
            (2, "Time & Attendance", "time", "ClockIcon", 2),
            (3, "Payroll Hub", "money", "BanknotesIcon", 3),
            (4, "Growth Hub", "growth", "ArrowTrendingUpIcon", 4),
            (5, "Pulse Hub", "pulse", "ChatBubbleLeftRightIcon", 5),
            (6, "Intelligence Hub", "intel", "CpuChipIcon", 6),
            (7, "Control Center", "control", "ShieldCheckIcon", 7),
        ] {
            conn.execute(
                "INSERT OR IGNORE INTO ui_modules (id, name, slug, icon, display_order, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![m_id, m_name, m_slug, m_icon, m_order, &now],
            )?;
        }

        // Seed all 25 Components
        let components_seed = [
            (11, 1, "My Profile", "profile", "/dashboard/profile", "core-hr/ProfileView", 1),
            (12, 1, "Recruitment", "recruitment", "/dashboard/recruitment", "recruitment/RecruitmentView", 2),
            (13, 1, "Onboarding", "onboarding", "/dashboard/onboarding", "onboarding/OnboardingView", 3),
            (14, 1, "Interns", "interns", "/dashboard/interns", "interns/InternsView", 4),
            (15, 1, "Exits", "exits", "/dashboard/exits", "exit-offboarding/ExitOffboardingView", 5),
            (16, 1, "Documents", "documents", "/dashboard/documents", "documents/DocumentsView", 6),
            (21, 2, "My Attendance", "attendance", "/dashboard/time/attendance", "attendance/TimeView", 1),
            (22, 2, "Live Monitor", "monitor", "/dashboard/time/monitor", "attendance/HRLiveMonitor", 2),
            (23, 2, "My Leave Requests", "leave", "/dashboard/time/leave", "leave/LeaveView", 3),
            (24, 2, "Leave Approvals", "leave-approvals", "/dashboard/time/leave-approvals", "leave/HRLeaveApprovals", 4),
            (25, 2, "Shift Scheduling", "shifts", "/dashboard/time/shifts", "shifts/RosterView", 5),
            (26, 2, "Timesheets", "timesheets", "/dashboard/time/timesheets", "timesheets/TimesheetsView", 6),
            (31, 3, "Payroll", "payroll", "/dashboard/payroll", "payroll/PayrollView", 1),
            (32, 3, "Salary Planner", "compensation", "/dashboard/compensation", "compensation/SalaryRevisionPlanner", 2),
            (33, 3, "Expense Claimer", "expense", "/dashboard/expense", "expense/TravelTripConsole", 3),
            (41, 4, "Goal Appraisals", "performance", "/dashboard/performance", "performance/NineBoxMatrixPlot", 1),
            (42, 4, "OKR Trees", "okr", "/dashboard/okr", "okr/OKRTreeExplorer", 2),
            (43, 4, "LMS Curriculum", "learning", "/dashboard/learning", "lms/CurriculumMatrix", 3),
            (51, 5, "eNPS Surveys", "engagement", "/dashboard/engagement", "engagement/PulseSurveyConsole", 1),
            (52, 5, "Grievance Ticket", "helpdesk", "/dashboard/helpdesk", "helpdesk/ConfidentialGrievanceTerminal", 2),
            (53, 5, "Messages Matrix", "collaboration", "/dashboard/collaboration", "collaboration/SanitizedMessagingMatrix", 3),
            (61, 6, "Cost HUD", "ai-monitoring", "/dashboard/ai-monitoring", "ai-monitoring/AiMonitoringView", 1),
            (71, 7, "RBAC Security", "rbac", "/dashboard/rbac", "rbac/RbacView", 1),
            (72, 7, "Automation Rules", "automation", "/dashboard/automation", "automation/AutomationView", 2),
            (73, 7, "Sync Telemetry", "online-sync", "/dashboard/online-sync", "online-sync/OnlineSyncView", 3),
            (34, 3, "Hike Sanction Gate", "hike-gates", "/dashboard/hike-gates", "compensation/HikeSanctionGate", 4),
            (35, 3, "Receipt Verification Vault", "receipt-vault", "/dashboard/receipt-vault", "expense/ReceiptVerificationVault", 5),
            (44, 4, "360 Feedback", "feedback-360", "/dashboard/performance/360", "performance/Anonymous360Feedback", 4),
            (45, 4, "KR Cascade", "kr-cascade", "/dashboard/okr/cascade", "okr/KRCheckinCascade", 5),
            (46, 4, "Assessment Ticker", "assessment-ticker", "/dashboard/learning/assessments", "lms/AssessmentTicker", 6),
            (54, 5, "Peer Recognition Feed", "recognition-feed", "/dashboard/engagement/feed", "engagement/PeerRecognitionFeed", 4),
            (55, 5, "Incident SLA Dashboard", "sla-dashboard", "/dashboard/helpdesk/sla", "helpdesk/IncidentSlaDashboard", 5),
            (56, 5, "Broadcast Monitor", "broadcast-monitor", "/dashboard/collaboration/broadcasts", "collaboration/BroadcastReadMonitor", 6),
            (57, 5, "Metric Variance Radar", "variance-radar", "/dashboard/analytics/variance", "analytics/MetricVarianceRadar", 7),
        ];

        for (c_id, m_id, c_name, c_slug, f_url, c_path, c_order) in &components_seed {
            conn.execute(
                "INSERT OR IGNORE INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order, created_at) \
                 VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7, ?8)",
                rusqlite::params![c_id, m_id, c_name, c_slug, f_url, c_path, c_order, &now],
            )?;
        }

        // Seed permissions
        let permissions_seed = [
            (111, 11, "READ"), (112, 11, "UPDATE"),
            (121, 12, "CREATE"), (122, 12, "READ"), (123, 12, "UPDATE"), (124, 12, "DELETE"),
            (131, 13, "CREATE"), (132, 13, "READ"), (133, 13, "UPDATE"), (134, 13, "DELETE"),
            (141, 14, "CREATE"), (142, 14, "READ"), (143, 14, "UPDATE"), (144, 14, "DELETE"),
            (151, 15, "CREATE"), (152, 15, "READ"), (153, 15, "UPDATE"), (154, 15, "DELETE"),
            (161, 16, "CREATE"), (162, 16, "READ"), (163, 16, "UPDATE"), (164, 16, "DELETE"),
            (211, 21, "CREATE"), (212, 21, "READ"),
            (221, 22, "READ"), (222, 22, "UPDATE"),
            (231, 23, "CREATE"), (232, 23, "READ"),
            (241, 24, "READ"), (242, 24, "APPROVE"),
            (251, 25, "CREATE"), (252, 25, "READ"), (253, 25, "UPDATE"),
            (261, 26, "CREATE"), (262, 26, "READ"), (263, 26, "UPDATE"),
            (311, 31, "CREATE"), (312, 31, "READ"), (313, 31, "UPDATE"),
            (321, 32, "CREATE"), (322, 32, "READ"), (323, 32, "UPDATE"), (324, 32, "APPROVE"),
            (331, 33, "CREATE"), (332, 33, "READ"), (333, 33, "UPDATE"), (334, 33, "APPROVE"),
            (411, 41, "CREATE"), (412, 41, "READ"), (413, 41, "UPDATE"),
            (421, 42, "CREATE"), (422, 42, "READ"), (423, 42, "UPDATE"),
            (431, 43, "CREATE"), (432, 43, "READ"), (433, 43, "EXECUTE"),
            (511, 51, "CREATE"), (512, 51, "READ"),
            (521, 52, "CREATE"), (522, 52, "READ"), (523, 52, "UPDATE"),
            (531, 53, "CREATE"), (532, 53, "READ"),
            (611, 61, "CREATE"), (612, 61, "READ"),
            (711, 71, "CREATE"), (712, 71, "READ"), (713, 71, "UPDATE"), (714, 71, "DELETE"),
            (721, 72, "CREATE"), (722, 72, "READ"), (723, 72, "UPDATE"), (724, 72, "DELETE"),
            (731, 73, "READ"), (732, 73, "EXECUTE"),
            (341, 34, "READ"), (342, 34, "APPROVE"),
            (351, 35, "READ"), (352, 35, "APPROVE"),
            (441, 44, "CREATE"), (442, 44, "READ"),
            (451, 45, "CREATE"), (452, 45, "READ"),
            (461, 46, "READ"), (462, 46, "EXECUTE"),
            (541, 54, "CREATE"), (542, 54, "READ"),
            (551, 55, "READ"), (552, 55, "UPDATE"),
            (561, 56, "CREATE"), (562, 56, "READ"),
            (571, 57, "READ"),
        ];

        for (p_id, c_id, p_act) in &permissions_seed {
            conn.execute(
                "INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![p_id, c_id, p_act, &now],
            )?;
        }

        // Grant all permissions to HR role (101) and Executive Director role (105)
        for (p_id, _, _) in &permissions_seed {
            conn.execute(
                "INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, ?1)",
                [p_id],
            )?;
            conn.execute(
                "INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (105, ?1)",
                [p_id],
            )?;
        }

        // Grant PM permissions (102)
        let pm_perms = [
            111, 112, 211, 212, 221, 231, 232, 241, 242, 252, 261, 262, 263,
            331, 332, 333, 334, 411, 412, 413, 421, 422, 423, 432, 433, 512,
            531, 532, 612,
            341, 342, 351, 352, 441, 442, 451, 452, 461, 462, 541, 542, 551, 552,
            561, 562, 571
        ];
        for p_id in &pm_perms {
            conn.execute(
                "INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, ?1)",
                [p_id],
            )?;
        }

        // Grant TL permissions (103)
        let tl_perms = [
            111, 112, 211, 212, 231, 232, 252, 261, 262, 421, 422, 432, 433,
            531, 532,
            441, 442, 451, 452, 461, 462, 541, 542, 561, 562
        ];
        for p_id in &tl_perms {
            conn.execute(
                "INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (103, ?1)",
                [p_id],
            )?;
        }

        conn.execute_batch("PRAGMA user_version = 18;")?;
    }

    if version < 19 {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS salary_revisions (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id    INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                old_salary_id  INTEGER REFERENCES employee_salaries(id) ON DELETE SET NULL,
                new_annual_ctc REAL NOT NULL,
                proposed_by    INTEGER NOT NULL REFERENCES employees(id),
                status         TEXT NOT NULL DEFAULT 'Draft' CHECK(status IN ('Draft', 'Pending', 'Sanctioned', 'Rejected')),
                justification  TEXT NOT NULL,
                sanctioned_at  TEXT,
                created_at     TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS hike_gates (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                revision_id INTEGER NOT NULL REFERENCES salary_revisions(id) ON DELETE CASCADE,
                manager_id  INTEGER NOT NULL REFERENCES employees(id),
                rank_level  INTEGER NOT NULL,
                approved    INTEGER NOT NULL DEFAULT 0,
                signature_hash TEXT,
                updated_at  TEXT NOT NULL,
                UNIQUE(revision_id, manager_id)
            );

            CREATE TABLE IF NOT EXISTS travel_trips (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                purpose     TEXT NOT NULL,
                destination TEXT NOT NULL,
                start_date  TEXT NOT NULL,
                end_date    TEXT NOT NULL,
                status      TEXT NOT NULL DEFAULT 'Draft' CHECK(status IN ('Draft', 'Approved', 'Closed')),
                created_at  TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS expense_claims (
                id                 INTEGER PRIMARY KEY AUTOINCREMENT,
                trip_id            INTEGER REFERENCES travel_trips(id) ON DELETE SET NULL,
                employee_id        INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                category           TEXT NOT NULL CHECK(category IN ('Travel', 'Lodging', 'Meals', 'Incidentals')),
                amount             REAL NOT NULL,
                currency           TEXT NOT NULL DEFAULT 'USD',
                receipt_file_hash  TEXT NOT NULL,
                compliance_status  TEXT NOT NULL DEFAULT 'Compliant' CHECK(compliance_status IN ('Compliant', 'ViolationFlagged')),
                justification      TEXT,
                reimbursed_at      TEXT,
                created_at         TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS performance_cycles (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                name       TEXT NOT NULL,
                start_date TEXT NOT NULL,
                end_date   TEXT NOT NULL,
                status     TEXT NOT NULL DEFAULT 'Active' CHECK(status IN ('Active', 'Closed')),
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS kra_records (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                cycle_id    INTEGER NOT NULL REFERENCES performance_cycles(id) ON DELETE CASCADE,
                title       TEXT NOT NULL,
                weight      REAL NOT NULL CHECK (weight > 0.0 AND weight <= 100.0),
                score       REAL,
                created_at  TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS peer_feedback (
                id                 INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id        INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                cycle_id           INTEGER NOT NULL REFERENCES performance_cycles(id) ON DELETE CASCADE,
                feedback_scrambled TEXT NOT NULL,
                rating             REAL NOT NULL,
                created_at         TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS okr_objectives (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id   INTEGER REFERENCES employees(id) ON DELETE CASCADE,
                department_id INTEGER REFERENCES departments(id) ON DELETE CASCADE,
                title         TEXT NOT NULL,
                target_year   INTEGER NOT NULL,
                target_quarter INTEGER NOT NULL CHECK (target_quarter BETWEEN 1 AND 4),
                progress      REAL NOT NULL DEFAULT 0.00 CHECK (progress BETWEEN 0.00 AND 100.00),
                created_at    TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS okr_key_results (
                id           INTEGER PRIMARY KEY AUTOINCREMENT,
                objective_id INTEGER NOT NULL REFERENCES okr_objectives(id) ON DELETE CASCADE,
                title        TEXT NOT NULL,
                start_value  REAL NOT NULL DEFAULT 0.00,
                target_value REAL NOT NULL,
                current_value REAL NOT NULL DEFAULT 0.00,
                weight       REAL NOT NULL DEFAULT 100.00,
                progress     REAL NOT NULL DEFAULT 0.00 CHECK (progress BETWEEN 0.00 AND 100.00),
                created_at   TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS okr_checkins (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                kr_id         INTEGER NOT NULL REFERENCES okr_key_results(id) ON DELETE CASCADE,
                checked_in_by INTEGER NOT NULL REFERENCES employees(id),
                value         REAL NOT NULL,
                notes         TEXT,
                created_at    TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS courses (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                title       TEXT NOT NULL,
                description TEXT,
                difficulty  TEXT NOT NULL DEFAULT 'Beginner' CHECK(difficulty IN ('Beginner', 'Intermediate', 'Advanced')),
                created_at  TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS course_lessons (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                course_id     INTEGER NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
                title         TEXT NOT NULL,
                content_url   TEXT NOT NULL,
                display_order INTEGER NOT NULL DEFAULT 0,
                created_at    TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS course_enrollments (
                id           INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id  INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                course_id    INTEGER NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
                progress     REAL NOT NULL DEFAULT 0.00 CHECK (progress BETWEEN 0.00 AND 100.00),
                status       TEXT NOT NULL DEFAULT 'Enrolled' CHECK(status IN ('Enrolled', 'InProgress', 'Completed')),
                completed_at TEXT,
                created_at   TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS surveys (
                id               INTEGER PRIMARY KEY AUTOINCREMENT,
                title            TEXT NOT NULL,
                active_until     TEXT NOT NULL,
                min_cohort_size  INTEGER NOT NULL DEFAULT 5,
                created_at       TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS survey_responses (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                survey_id     INTEGER NOT NULL REFERENCES surveys(id) ON DELETE CASCADE,
                response_data TEXT NOT NULL,
                created_at    TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS peer_recognitions (
                id           INTEGER PRIMARY KEY AUTOINCREMENT,
                sender_id    INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                recipient_id INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                badge_type   TEXT NOT NULL,
                message      TEXT NOT NULL,
                created_at   TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS helpdesk_tickets (
                id                INTEGER PRIMARY KEY AUTOINCREMENT,
                title             TEXT NOT NULL,
                category          TEXT NOT NULL,
                status            TEXT NOT NULL DEFAULT 'Open' CHECK(status IN ('Open', 'InProgress', 'Resolved', 'Closed')),
                sla_deadline      TEXT NOT NULL,
                is_anonymous      INTEGER NOT NULL DEFAULT 0,
                encrypted_payload TEXT NOT NULL,
                created_at        TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS helpdesk_threads (
                id                INTEGER PRIMARY KEY AUTOINCREMENT,
                ticket_id         INTEGER NOT NULL REFERENCES helpdesk_tickets(id) ON DELETE CASCADE,
                sender_id         INTEGER,
                message_encrypted TEXT NOT NULL,
                created_at        TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS channels (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                name          TEXT NOT NULL,
                department_id INTEGER REFERENCES departments(id) ON DELETE CASCADE,
                created_at    TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS channel_messages (
                id                INTEGER PRIMARY KEY AUTOINCREMENT,
                channel_id        INTEGER NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
                sender_id         INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                message_sanitized TEXT NOT NULL,
                created_at        TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS broadcasts (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                sender_id  INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                title      TEXT NOT NULL,
                content    TEXT NOT NULL,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS broadcast_reads (
                broadcast_id INTEGER NOT NULL REFERENCES broadcasts(id) ON DELETE CASCADE,
                employee_id  INTEGER NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
                read_at      TEXT NOT NULL,
                PRIMARY KEY (broadcast_id, employee_id)
            );
            "#,
        )?;
        conn.execute_batch("PRAGMA user_version = 19;")?;
    }

    if version < 20 {
        conn.execute_batch(
            r#"
            -- Hike Sanction Gate
            INSERT OR IGNORE INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order, created_at)
            VALUES (34, 3, NULL, 'Hike Sanction Gate', 'hike-gates', '/dashboard/hike-gates', 'compensation/HikeSanctionGate', 4, datetime('now'));

            -- Receipt Verification Vault
            INSERT OR IGNORE INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order, created_at)
            VALUES (35, 3, NULL, 'Receipt Verification Vault', 'receipt-vault', '/dashboard/receipt-vault', 'expense/ReceiptVerificationVault', 5, datetime('now'));

            -- 360 Feedback
            INSERT OR IGNORE INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order, created_at)
            VALUES (44, 4, NULL, '360 Feedback', 'feedback-360', '/dashboard/performance/360', 'performance/Anonymous360Feedback', 4, datetime('now'));

            -- KR Cascade
            INSERT OR IGNORE INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order, created_at)
            VALUES (45, 4, NULL, 'KR Cascade', 'kr-cascade', '/dashboard/okr/cascade', 'okr/KRCheckinCascade', 5, datetime('now'));

            -- Assessment Ticker
            INSERT OR IGNORE INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order, created_at)
            VALUES (46, 4, NULL, 'Assessment Ticker', 'assessment-ticker', '/dashboard/learning/assessments', 'lms/AssessmentTicker', 6, datetime('now'));

            -- Peer Recognition Feed
            INSERT OR IGNORE INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order, created_at)
            VALUES (54, 5, NULL, 'Peer Recognition Feed', 'recognition-feed', '/dashboard/engagement/feed', 'engagement/PeerRecognitionFeed', 4, datetime('now'));

            -- Incident SLA Dashboard
            INSERT OR IGNORE INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order, created_at)
            VALUES (55, 5, NULL, 'Incident SLA Dashboard', 'sla-dashboard', '/dashboard/helpdesk/sla', 'helpdesk/IncidentSlaDashboard', 5, datetime('now'));

            -- Broadcast Monitor
            INSERT OR IGNORE INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order, created_at)
            VALUES (56, 5, NULL, 'Broadcast Monitor', 'broadcast-monitor', '/dashboard/collaboration/broadcasts', 'collaboration/BroadcastReadMonitor', 6, datetime('now'));

            -- Metric Variance Radar
            INSERT OR IGNORE INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order, created_at)
            VALUES (57, 5, NULL, 'Metric Variance Radar', 'variance-radar', '/dashboard/analytics/variance', 'analytics/MetricVarianceRadar', 7, datetime('now'));

            -- Seed permissions
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (341, 34, 'READ', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (342, 34, 'APPROVE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (351, 35, 'READ', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (352, 35, 'APPROVE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (441, 44, 'CREATE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (442, 44, 'READ', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (451, 45, 'CREATE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (452, 45, 'READ', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (461, 46, 'READ', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (462, 46, 'EXECUTE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (541, 54, 'CREATE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (542, 54, 'READ', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (551, 55, 'READ', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (552, 55, 'UPDATE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (561, 56, 'CREATE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (562, 56, 'READ', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (571, 57, 'READ', datetime('now'));

            -- Grant all permissions to HR role (101)
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 341);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 342);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 351);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 352);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 441);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 442);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 451);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 452);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 461);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 462);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 541);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 542);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 551);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 552);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 561);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 562);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 571);

            -- Grant permissions to PM role (102)
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 341);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 342);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 351);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 352);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 441);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 442);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 451);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 452);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 461);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 462);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 541);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 542);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 551);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 552);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 561);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 562);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 571);

            -- Grant permissions to TL role (103)
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (103, 441);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (103, 442);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (103, 451);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (103, 452);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (103, 461);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (103, 462);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (103, 541);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (103, 542);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (103, 561);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (103, 562);
            "#,
        )?;
        conn.execute_batch("PRAGMA user_version = 20;")?;
    }

    if version < 21 {
        // Department management parity with the canonical RBAC ERD
        // (rbac_tree_architecture_design.md §3.3): the SQLite `departments`
        // table predates `department_head_id` + `budget_limit`. Add them so the
        // native Department Management surface matches the hub schema.
        // SQLite has no "ADD COLUMN IF NOT EXISTS"; the columns are absent on
        // every DB that reports user_version < 21, so a plain ADD is safe.
        let head_cols: i64 = conn.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('departments') WHERE name = 'department_head_id'",
            [],
            |r| r.get(0),
        )?;
        if head_cols == 0 {
            conn.execute_batch(
                r#"
                ALTER TABLE departments ADD COLUMN department_head_id INTEGER REFERENCES employees(id) ON DELETE SET NULL;
                ALTER TABLE departments ADD COLUMN budget_limit REAL NOT NULL DEFAULT 0.0;
                "#,
            )?;
        }

        // Task checklists — sub-items hung off a project task. Each item is a
        // tickable line so a task carries its own definition-of-done checklist.
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS task_checklist_items (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                task_id     INTEGER NOT NULL REFERENCES project_tasks(id) ON DELETE CASCADE,
                label       TEXT NOT NULL,
                is_done     INTEGER NOT NULL DEFAULT 0,
                position    INTEGER NOT NULL DEFAULT 0,
                created_at  TEXT NOT NULL,
                updated_at  TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_task_checklist_task ON task_checklist_items(task_id);
            PRAGMA user_version = 21;
            "#,
        )?;
    }

    if version < 22 {
        // Register the two new management surfaces in the backend-driven nav.
        // The frontend builds its rail/canvas entirely from `navigation_tree`
        // (App.tsx → component.component_path → COMPONENT_MAP), so a view only
        // appears once it has a ui_components row reachable via
        // permissions → role_permissions for the signed-in role. Without this,
        // the DepartmentsView/ProjectAdminView components (added to COMPONENT_MAP)
        // never render. component_path MUST match the COMPONENT_MAP key.
        conn.execute_batch(
            r#"
            -- Departments → People module (1)
            INSERT OR IGNORE INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order, created_at)
            VALUES (17, 1, NULL, 'Departments', 'departments', '/dashboard/departments', 'core-hr/DepartmentsView', 7, datetime('now'));

            -- Project Admin → Time module (2)
            INSERT OR IGNORE INTO ui_components (id, module_id, parent_component_id, name, slug, frontend_url, component_path, display_order, created_at)
            VALUES (27, 2, NULL, 'Project Admin', 'project-admin', '/dashboard/time/project-admin', 'timesheets/ProjectAdminView', 7, datetime('now'));

            -- Permissions (CRUD)
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (171, 17, 'READ', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (172, 17, 'CREATE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (173, 17, 'UPDATE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (174, 17, 'DELETE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (271, 27, 'READ', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (272, 27, 'CREATE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (273, 27, 'UPDATE', datetime('now'));
            INSERT OR IGNORE INTO permissions (id, component_id, action, created_at) VALUES (274, 27, 'DELETE', datetime('now'));

            -- Departments are admin-only (ESSAccess::MANAGER_REVIEW) → HR Admin (101) + Executive Dir (105)
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 171);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 172);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 173);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 174);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (105, 171);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (105, 172);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (105, 173);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (105, 174);

            -- Project Admin needs TimesheetClearance::MANAGE_PROJECTS → HR Admin (101) + PM (102) + Exec (105)
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 271);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 272);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 273);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (101, 274);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 271);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 272);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 273);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (102, 274);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (105, 271);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (105, 272);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (105, 273);
            INSERT OR IGNORE INTO role_permissions (role_id, permission_id) VALUES (105, 274);

            PRAGMA user_version = 22;
            "#,
        )?;
    }

    Ok(())
}

fn load_or_create_key(path: PathBuf) -> Result<[u8; 32], Box<dyn std::error::Error>> {
    if path.exists() {
        let bytes = fs::read(&path)?;
        let key: [u8; 32] = bytes
            .try_into()
            .map_err(|_| "vault.key is corrupted (expected 32 bytes)")?;
        return Ok(key);
    }
    let key = ChaCha20Poly1305::generate_key(&mut OsRng);
    fs::write(&path, key.as_slice())?;
    Ok(key.into())
}

fn seed_if_empty(conn: &Connection) -> rusqlite::Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM employees", [], |r| r.get(0))?;
    let now = chrono::Utc::now().to_rfc3339();
    if count == 0 {
        // HR Administrator — full authority everywhere.
        conn.execute(
            "INSERT INTO employees (id, employee_code, full_name, email, department, designation, clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask, password_hash, status, updated_at)
             VALUES (1000, 'EMP-1000', 'Krishna HR Admin',
                     'Krishna.hr@gmail.com', 'Human Resources', 'HR Administrator', 15, 15, 15, 15, 15, 15, ?1, 'active', ?2)",
            rusqlite::params![hash_password("KrishnaHRSecure2026!"), now],
        )?;
        // Project Manager — approvals for leave/timesheets, shift updates, live monitor.
        conn.execute(
            "INSERT INTO employees (id, employee_code, full_name, email, department, designation, clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask, password_hash, status, updated_at)
             VALUES (2000, 'EMP-2000', 'Ravi Project Manager',
                     'krishnanord@gmail.com', 'Engineering', 'Project Manager', 15, 5, 7, 7, 7, 1, ?1, 'active', ?2)",
            rusqlite::params![hash_password("KrishnaNord2026!"), now],
        )?;
        // Team Lead — submit leave, log hours, view rosters, basic reviews.
        conn.execute(
            "INSERT INTO employees (id, employee_code, full_name, email, department, designation, clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask, password_hash, status, updated_at)
             VALUES (3000, 'EMP-3000', 'Meera Team Lead',
                     'krishnacancan143@gmail.com', 'Engineering', 'Team Lead', 7, 1, 3, 1, 1, 1, ?1, 'active', ?2)",
            rusqlite::params![hash_password("KrishnaCanCan2026!"), now],
        )?;
        // Executive Director
        conn.execute(
            "INSERT INTO employees (id, employee_code, full_name, email, department, designation, clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask, password_hash, status, updated_at)
             VALUES (5000, 'EMP-5000', 'David Executive',
                     'akkarapallichenchukrishna@gmail.com', 'Human Resources', 'Executive Director', 15, 1, 15, 1, 15, 15, ?1, 'active', ?2)",
            rusqlite::params![hash_password("KrishnaSecure2026!"), now],
        )?;
    }

    let balance_count: i64 = conn.query_row("SELECT COUNT(*) FROM leave_balances", [], |r| r.get(0))?;
    if balance_count == 0 {
        let mut stmt = conn.prepare("SELECT id FROM employees")?;
        let emp_ids = stmt.query_map([], |r| r.get::<_, i64>(0))?
            .collect::<Result<Vec<i64>, _>>()?;
        for id in emp_ids {
            for lt in &["CasualLeave", "SickLeave", "EarnedLeave", "LossOfPay"] {
                let bal = if *lt == "CasualLeave" || *lt == "SickLeave" { 10.0 } else { 0.0 };
                conn.execute(
                    "INSERT INTO leave_balances (employee_id, leave_type, balance, updated_at)
                     VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
                    rusqlite::params![id, lt, bal, now],
                )?;
            }
        }
    }

    let template_count: i64 = conn.query_row("SELECT COUNT(*) FROM shift_templates", [], |r| r.get(0))?;
    if template_count == 0 {
        conn.execute(
            "INSERT INTO shift_templates (id, name, slot_mask, color, created_at, updated_at)
             VALUES (1, 'General', 130560, 'cyan', ?1, ?1)",
            [&now],
        )?;
        conn.execute(
            "INSERT INTO shift_templates (id, name, slot_mask, color, created_at, updated_at)
             VALUES (2, 'Night', 1073741824, 'violet', ?1, ?1)",
            [&now],
        )?;
        conn.execute(
            "INSERT INTO shift_templates (id, name, slot_mask, color, created_at, updated_at)
             VALUES (3, 'Evening', 4177920, 'amber', ?1, ?1)",
            [&now],
        )?;
    }

    let struct_count: i64 = conn.query_row("SELECT COUNT(*) FROM salary_structures", [], |r| r.get(0))?;
    if struct_count == 0 {
        conn.execute(
            "INSERT INTO salary_structures (id, name, basic_pct, hra_pct, special_pct, pt_monthly, created_at, updated_at)
             VALUES (1, 'Standard', 0.40, 0.20, 0.30, 200.0, ?1, ?1)",
            [&now],
        )?;
        // Assign 6,00,000 CTC to demo employees
        for emp_id in &[1000, 2000] {
            conn.execute(
                "INSERT OR IGNORE INTO employee_salaries (employee_id, structure_id, annual_ctc, effective_from, created_at, updated_at)
                 VALUES (?1, 1, 600000.0, '2026-01-01', ?2, ?2)",
                rusqlite::params![emp_id, now],
            )?;
        }
    }

    let project_count: i64 = conn.query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))?;
    if project_count == 0 {
        let project_id = 10;
        conn.execute(
            "INSERT INTO projects (id, name, customer_name, created_at, updated_at)
             VALUES (?1, 'HR System Implementation', 'Acme Corp', ?2, ?2)",
            rusqlite::params![project_id, &now],
        )?;

        // Tasks
        conn.execute(
            "INSERT INTO project_tasks (id, project_id, name, is_billable, billing_rate, created_at, updated_at)
             VALUES (101, ?1, 'Backend Development', 1, 150.0, ?2, ?2)",
            rusqlite::params![project_id, &now],
        )?;
        conn.execute(
            "INSERT INTO project_tasks (id, project_id, name, is_billable, billing_rate, created_at, updated_at)
             VALUES (102, ?1, 'Testing', 1, 100.0, ?2, ?2)",
            rusqlite::params![project_id, &now],
        )?;
        conn.execute(
            "INSERT INTO project_tasks (id, project_id, name, is_billable, billing_rate, created_at, updated_at)
             VALUES (103, ?1, 'Internal Meetings', 0, 0.0, ?2, ?2)",
            rusqlite::params![project_id, &now],
        )?;

        // Allocations
        conn.execute(
            "INSERT INTO project_allocations (project_id, employee_id) VALUES (?1, 1000)",
            rusqlite::params![project_id],
        )?;
        conn.execute(
            "INSERT INTO project_allocations (project_id, employee_id) VALUES (?1, 2000)",
            rusqlite::params![project_id],
        )?;
    }

    let role_count: i64 = conn.query_row("SELECT COUNT(*) FROM roles", [], |r| r.get(0))?;
    if role_count == 0 {
        conn.execute(
            "INSERT INTO roles (id, name, description, is_system, clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask, created_at, updated_at)
             VALUES (101, 'HR Administrator', 'Built-in HR administrator role with full access across all modules.', 1, 15, 15, 15, 15, 15, 15, ?1, ?1)",
            [&now],
        )?;
        // Assign the built-in HR role to the HR Administrator (EMP-1000).
        conn.execute(
            "UPDATE employees SET role_id = 101 WHERE id = 1000",
            [],
        )?;
    }

    let cand_count: i64 = conn.query_row("SELECT COUNT(*) FROM candidates", [], |r| r.get(0))?;
    if cand_count == 0 {
        conn.execute(
            "INSERT INTO candidates (id, name, email, onboarding_stage, mapped_equipment, created_at, updated_at) \
             VALUES (1001, 'Alice Vance', 'alice.vance@gmail.com', 'PreOnboarding', 'MacBook Pro, Monitor', ?1, ?1)",
            [&now],
        )?;
        conn.execute(
            "INSERT INTO candidates (id, name, email, onboarding_stage, mapped_equipment, created_at, updated_at) \
             VALUES (1002, 'Bob Smith', 'bob.smith@outlook.com', 'Sourced', 'None', ?1, ?1)",
            [&now],
        )?;
        conn.execute(
            "INSERT INTO candidates (id, name, email, onboarding_stage, mapped_equipment, created_at, updated_at) \
             VALUES (1003, 'Charlie Miller', 'charlie.m@yahoo.com', 'PreOnboarding', 'ThinkPad, Keyboard', ?1, ?1)",
            [&now],
        )?;
    }

    let doc_count: i64 = conn.query_row("SELECT COUNT(*) FROM secure_documents", [], |r| r.get(0))?;
    if doc_count == 0 {
        conn.execute(
            "INSERT INTO secure_documents (id, employee_id, title, document_type, file_hash, signature, signed_at, status, created_at, updated_at) \
             VALUES (10001, 1000, 'Employment Offer Contract', 'Contract', 'hash-offer-12345', NULL, NULL, 'Draft', ?1, ?1)",
            [&now],
        )?;
        conn.execute(
            "INSERT INTO secure_documents (id, employee_id, title, document_type, file_hash, signature, signed_at, status, created_at, updated_at) \
             VALUES (10002, 1000, 'NDA & IP Assignment Agreement', 'Policy', 'hash-nda-54321', NULL, NULL, 'Draft', ?1, ?1)",
            [&now],
        )?;
    }

    let intern_count: i64 = conn.query_row("SELECT COUNT(*) FROM interns", [], |r| r.get(0))?;
    if intern_count == 0 {
        conn.execute(
            "INSERT INTO interns (id, name, email, start_date, end_date, status, created_at, updated_at) \
             VALUES (10001, 'David Miller', 'david.miller@gmail.com', '2026-06-01', '2026-09-01', 'Interning', ?1, ?1)",
            [&now],
        )?;
        conn.execute(
            "INSERT INTO interns (id, name, email, start_date, end_date, status, created_at, updated_at) \
             VALUES (10002, 'Eve Harris', 'eve.harris@gmail.com', '2026-05-15', '2026-08-15', 'Interning', ?1, ?1)",
            [&now],
        )?;
    }
    let course_count: i64 = conn.query_row("SELECT COUNT(*) FROM courses", [], |r| r.get(0))?;
    if course_count == 0 {
        conn.execute(
            "INSERT INTO courses (id, title, description, difficulty, created_at) \
             VALUES (1, 'Tauri Native Core Integration', 'Learn memory-safe system calls, native IPC bridge configuration, and secure SQLite encryptions.', 'Advanced', ?1)",
            [&now],
        )?;
        conn.execute(
            "INSERT INTO courses (id, title, description, difficulty, created_at) \
             VALUES (2, 'Enterprise Identity & Role Bitmasks', 'Design bitwise clearance permissions and client-side sidebar layout assemblies.', 'Intermediate', ?1)",
            [&now],
        )?;

        // Lessons
        conn.execute(
            "INSERT INTO course_lessons (id, course_id, title, content_url, display_order, created_at) \
             VALUES (1, 1, '1. Tauri v2 IPC Architecture & Middleware gates', 'lesson-1', 1, ?1)",
            [&now],
        )?;
        conn.execute(
            "INSERT INTO course_lessons (id, course_id, title, content_url, display_order, created_at) \
             VALUES (2, 1, '2. Cryptographic ledger and append-only SQLite storage', 'lesson-2', 2, ?1)",
            [&now],
        )?;
        conn.execute(
            "INSERT INTO course_lessons (id, course_id, title, content_url, display_order, created_at) \
             VALUES (3, 1, '3. Enforcing separated duties and role permission flows', 'lesson-3', 3, ?1)",
            [&now],
        )?;
        conn.execute(
            "INSERT INTO course_lessons (id, course_id, title, content_url, display_order, created_at) \
             VALUES (4, 1, '4. Final Exam: Secure HRMS compilation challenges', 'lesson-4', 4, ?1)",
            [&now],
        )?;
    }

    let survey_count: i64 = conn.query_row("SELECT COUNT(*) FROM surveys", [], |r| r.get(0))?;
    if survey_count == 0 {
        let dur = chrono::Duration::days(30);
        let future_time = (chrono::Utc::now() + dur).to_rfc3339();
        conn.execute(
            "INSERT INTO surveys (id, title, active_until, min_cohort_size, created_at) \
             VALUES (1, 'Quarterly Workplace NPS Survey', ?1, 5, ?2)",
            [future_time, now.clone()],
        )?;
    }

    let channel_count: i64 = conn.query_row("SELECT COUNT(*) FROM channels", [], |r| r.get(0))?;
    if channel_count == 0 {
        conn.execute(
            "INSERT INTO channels (id, name, department_id, created_at) \
             VALUES (1, '#general-sync', NULL, ?1)",
            [&now],
        )?;
        conn.execute(
            "INSERT INTO channels (id, name, department_id, created_at) \
             VALUES (2, '#tauri-core-dev', 20, ?1)",
            [&now],
        )?;
        conn.execute(
            "INSERT INTO channels (id, name, department_id, created_at) \
             VALUES (3, '#hr-policy-announcements', 10, ?1)",
            [&now],
        )?;
    }

    Ok(())
}

// ── Argon2 password hashing ──────────────────────────────────────────────────

pub(crate) fn hash_password(password: &str) -> String {
    use argon2::password_hash::{rand_core::OsRng, SaltString};
    use argon2::{Argon2, PasswordHasher};
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .expect("seed password hash")
        .to_string()
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    use argon2::{Argon2, PasswordHash, PasswordVerifier};
    let parsed = match PasswordHash::new(hash) {
        Ok(h) => h,
        Err(_) => return false,
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

// ── field-level PII crypto ────────────────────────────────────────────────────

impl Db {
    /// Stable workstation tag derived from the vault key (sha256, first 16 hex
    /// chars). Safe to share — reused as the `x-workstation-id` sync header and
    /// as the device-binding component of punch signatures. The raw key is
    /// deliberately NOT exposed by any accessor.
    pub fn workstation_tag(&self) -> String {
        self.workstation_tag.clone()
    }

    pub fn encrypt_field(&self, plaintext: &str) -> Result<String, String> {
        let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
        let ct = self
            .cipher
            .encrypt(&nonce, plaintext.as_bytes())
            .map_err(|_| "security fault: field encryption failed".to_string())?;
        Ok(format!("{}:{}", hex::encode(nonce), hex::encode(ct)))
    }

    pub fn decrypt_field(&self, stored: &str) -> Result<String, String> {
        let (nonce_hex, ct_hex) = stored
            .split_once(':')
            .ok_or_else(|| "security fault: malformed ciphertext".to_string())?;
        let nonce_bytes =
            hex::decode(nonce_hex).map_err(|_| "security fault: malformed nonce".to_string())?;
        let ct =
            hex::decode(ct_hex).map_err(|_| "security fault: malformed ciphertext".to_string())?;
        let pt = self
            .cipher
            .decrypt(Nonce::from_slice(&nonce_bytes), ct.as_ref())
            .map_err(|_| "security fault: field decryption failed (tamper?)".to_string())?;
        String::from_utf8(pt).map_err(|_| "security fault: decrypted field not UTF-8".to_string())
    }
}

// ── append-only audit ledger (AEGIS G7) ──────────────────────────────────────

pub fn sha256_hex(data: &str) -> String {
    hex::encode(Sha256::digest(data.as_bytes()))
}

/// Appends one entry to the hash chain. Never updated, never deleted —
/// chain verification at boot is the P3 hardening step.
pub fn audit_append(
    conn: &Connection,
    actor_id: Option<i64>,
    module: &str,
    action: &str,
    before_hash: Option<&str>,
    after_hash: Option<&str>,
) -> Result<(), String> {
    let prev_hash: Option<String> = conn
        .query_row(
            "SELECT entry_hash FROM audit_ledger ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .ok();
    let created_at = chrono::Utc::now().to_rfc3339();
    let entry_hash = sha256_hex(&format!(
        "{}|{}|{}|{}|{}|{}",
        prev_hash.as_deref().unwrap_or("genesis"),
        actor_id.map(|id| id.to_string()).as_ref().map(|s| s.as_str()).unwrap_or(""),
        module,
        action,
        before_hash.unwrap_or(""),
        after_hash.unwrap_or("")
    ));
    conn.execute(
        "INSERT INTO audit_ledger (actor_id, module, action, before_hash, after_hash, prev_hash, entry_hash, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            actor_id,
            module,
            action,
            before_hash,
            after_hash,
            prev_hash,
            entry_hash,
            created_at
        ],
    )
    .map_err(|e| format!("security fault: audit append failed: {e}"))?;
    Ok(())
}

/// Verifies the cryptographic integrity of the entire audit chain.
pub fn verify_audit_chain(conn: &Connection) -> Result<(), String> {
    let mut stmt = conn
        .prepare("SELECT actor_id, module, action, before_hash, after_hash, prev_hash, entry_hash FROM audit_ledger ORDER BY id ASC")
        .map_err(|e| format!("Database error preparing chain check: {e}"))?;
        
    let mut expected_prev_hash: Option<String> = None;
    
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, Option<i64>>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, String>(6)?,
        ))
    }).map_err(|e| format!("Database error querying chain: {e}"))?;

    for (idx, row_res) in rows.enumerate() {
        let (actor_id, module, action, before_hash, after_hash, prev_hash, entry_hash) = row_res
            .map_err(|e| format!("Database error reading row: {e}"))?;
            
        if prev_hash != expected_prev_hash {
            return Err(format!(
                "Security breach: Audit chain link broken at index {idx}. Expected prev_hash: {:?}, found: {:?}",
                expected_prev_hash, prev_hash
            ));
        }
        
        let actor_id_str = actor_id.map(|id| id.to_string());
        let calculated = sha256_hex(&format!(
            "{}|{}|{}|{}|{}|{}",
            prev_hash.as_deref().unwrap_or("genesis"),
            actor_id_str.as_deref().unwrap_or(""),
            module,
            action,
            before_hash.as_deref().unwrap_or(""),
            after_hash.as_deref().unwrap_or("")
        ));
        
        if calculated != entry_hash {
            return Err(format!(
                "Security breach: Audit chain entry hash mismatch at index {idx}. Calculated: {}, stored: {}",
                calculated, entry_hash
            ));
        }
        
        expected_prev_hash = Some(entry_hash);
    }
    
    Ok(())
}

pub fn app_data_dir() -> PathBuf {
    APP_DATA_DIR.get().cloned().unwrap_or_else(|| {
        std::env::current_dir().unwrap()
    })
}
