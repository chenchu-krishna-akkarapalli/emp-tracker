//! G1 Identity & Session gate.
//! Enforces session validity, workstation binding, and login velocity limits.

use rusqlite::{Connection, OptionalExtension};
use chrono::{DateTime, Utc};
use uuid::Uuid;
use crate::auth::{Session, EssAccess, AttendanceClearance};
use crate::middleware::{RequestCtx, Verdict, Gate};

/// Checks if an employee code is currently locked out due to failed logins.
pub fn check_velocity_lock(code: &str, conn: &Connection) -> Result<(), String> {
    let row: Option<(i32, Option<String>)> = conn
        .query_row(
            "SELECT attempts, locked_until FROM login_attempts WHERE employee_code = ?1",
            [code],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| format!("Database error: {e}"))?;

    if let Some((attempts, Some(locked_until_str))) = row {
        if let Ok(locked_until) = DateTime::parse_from_rfc3339(&locked_until_str) {
            let locked_until = locked_until.with_timezone(&Utc);
            if Utc::now() < locked_until {
                let remaining = locked_until.signed_duration_since(Utc::now()).num_seconds();
                return Err(format!(
                    "Blocked (G1): Account locked out. Try again in {remaining} seconds (attempts: {attempts})"
                ));
            }
        }
    }
    Ok(())
}

/// Records a failed login attempt and calculates backoff/lockout duration.
pub fn record_login_failure(code: &str, conn: &Connection) -> Result<(), String> {
    let row: Option<i32> = conn
        .query_row(
            "SELECT attempts FROM login_attempts WHERE employee_code = ?1",
            [code],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Database error: {e}"))?;

    let attempts = row.unwrap_or(0) + 1;
    let lock_seconds = if attempts >= 10 {
        900 // 15 minutes hard lockout
    } else if attempts >= 3 {
        // Exponential backoff: 2^(attempts-3) * 5 seconds (5s, 10s, 20s, etc.)
        5 * (2_i64.pow((attempts - 3) as u32))
    } else {
        0
    };

    let locked_until = if lock_seconds > 0 {
        Some((Utc::now() + chrono::Duration::seconds(lock_seconds)).to_rfc3339())
    } else {
        None
    };

    conn.execute(
        "INSERT INTO login_attempts (employee_code, attempts, locked_until)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(employee_code) DO UPDATE SET attempts = ?2, locked_until = ?3",
        rusqlite::params![code, attempts, locked_until],
    )
    .map_err(|e| format!("Database error: {e}"))?;

    if lock_seconds > 0 {
        Err(format!(
            "Blocked (G1): Excess login attempts. Locked for {lock_seconds} seconds."
        ))
    } else {
        Ok(())
    }
}

/// Resets the login attempts counter on successful login.
pub fn record_login_success(code: &str, conn: &Connection) -> Result<(), String> {
    conn.execute(
        "DELETE FROM login_attempts WHERE employee_code = ?1",
        [code],
    )
    .map_err(|e| format!("Database error: {e}"))?;
    Ok(())
}

/// Generates a new workstation-bound session.
pub fn create_session(
    employee_id: i64,
    employee_code: &str,
    workstation_tag: &str,
    conn: &Connection,
) -> Result<String, String> {
    // Revoke previous sessions for this worker on this workstation
    conn.execute(
        "DELETE FROM local_sessions WHERE employee_id = ?1 AND workstation_tag = ?2",
        rusqlite::params![employee_id, workstation_tag],
    )
    .map_err(|e| format!("Database error: {e}"))?;

    let session_id = Uuid::new_v4().to_string();
    let created_at = Utc::now().to_rfc3339();
    let expires_at = (Utc::now() + chrono::Duration::hours(8)).to_rfc3339();

    conn.execute(
        "INSERT INTO local_sessions (session_id, employee_id, workstation_tag, created_at, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![session_id, employee_id, workstation_tag, created_at, expires_at],
    )
    .map_err(|e| format!("Database error: {e}"))?;

    // Reset login attempts
    record_login_success(employee_code, conn)?;

    Ok(session_id)
}

/// Validates an active session token and matches its workstation binding.
pub fn validate_session(
    session_id: &str,
    workstation_tag: &str,
    conn: &Connection,
) -> Result<Session, String> {
    let row: Option<(i64, String, String, String, String, Option<i64>, Option<i64>, Option<i64>, i64, i64, i64, i64, i64, i64)> = conn
        .query_row(
            "SELECT s.employee_id, s.workstation_tag, s.expires_at, e.employee_code, e.full_name, e.role_id, e.department_id, e.branch_id,
                    e.clearance_mask, e.attendance_mask, e.leave_clearance_mask, e.shift_clearance_mask, e.timesheet_clearance_mask, e.payroll_clearance_mask
             FROM local_sessions s
             INNER JOIN employees e ON s.employee_id = e.id
             WHERE s.session_id = ?1 AND e.status = 'active'",
            [session_id],
            |r| Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
                r.get(11)?,
                r.get(12)?,
                r.get(13)?,
            )),
        )
        .optional()
        .map_err(|e| format!("Database error: {e}"))?;

    let (employee_id, bound_tag, expires_str, employee_code, full_name, role_id, department_id, branch_id, clearance_mask, attendance_mask, leave_clearance_mask, shift_clearance_mask, timesheet_clearance_mask, payroll_clearance_mask) = row
        .ok_or_else(|| "Blocked (G1): Invalid or revoked session".to_string())?;

    // Workstation binding check (prevent replay/hijack)
    if bound_tag != workstation_tag {
        return Err("Blocked (G1): Session workstation binding failure (hijack attempt detected)".to_string());
    }

    // Expiry check
    if let Ok(expires_at) = DateTime::parse_from_rfc3339(&expires_str) {
        if Utc::now() > expires_at.with_timezone(&Utc) {
            // Cleanup expired session
            let _ = conn.execute("DELETE FROM local_sessions WHERE session_id = ?1", [session_id]);
            return Err("Blocked (G1): Session expired".to_string());
        }
    } else {
        return Err("Blocked (G1): Malformed session expiry".to_string());
    }

    let permissions = if let Some(r_id) = role_id {
        crate::modules::core_hr::get_role_permissions(conn, r_id).unwrap_or_default()
    } else {
        Vec::new()
    };

    Ok(Session {
        session_id: session_id.to_string(),
        employee_id,
        employee_code,
        full_name,
        role_id,
        department_id,
        branch_id,
        permissions,
        clearance: EssAccess::from_bits_truncate(clearance_mask as u32),
        attendance: AttendanceClearance::from_bits_truncate(attendance_mask as u32),
        leave_clearance: crate::auth::LeaveClearance::from_bits_truncate(leave_clearance_mask as u32),
        shift_clearance: crate::auth::ShiftClearance::from_bits_truncate(shift_clearance_mask as u32),
        timesheet_clearance: crate::auth::TimesheetClearance::from_bits_truncate(timesheet_clearance_mask as u32),
        payroll_clearance: crate::auth::PayrollClearance::from_bits_truncate(payroll_clearance_mask as u32),
    })
}

pub struct IdentityGate;

impl Gate for IdentityGate {
    fn name(&self) -> &'static str {
        "G1:identity"
    }

    fn inspect(&self, ctx: &mut RequestCtx<'_>) -> Verdict {
        // 1. If it's a login attempt, enforce velocity locking
        if ctx.command == "login_local" {
            if let Some(conn) = ctx.db_conn {
                if let Some(code_field) = ctx.fields.iter().find(|f| f.name == "code") {
                    if let Err(e) = check_velocity_lock(&code_field.value, conn) {
                        return Verdict::Block(e);
                    }
                }
            }
        }

        // 2. If session and workstation_tag are present, check binding integrity
        if let Some(session) = &ctx.session {
            if let Some(conn) = ctx.db_conn {
                if let Some(workstation_tag) = &ctx.workstation_tag {
                    let active_session: Result<String, _> = conn.query_row(
                        "SELECT session_id FROM local_sessions WHERE employee_id = ?1 AND workstation_tag = ?2",
                        rusqlite::params![session.employee_id, workstation_tag],
                        |r| r.get(0)
                    );
                    
                    if active_session.is_err() {
                        return Verdict::Block("Blocked (G1): Session workstation binding failure (hijack attempt detected)".to_string());
                    }
                }
            }
        }

        Verdict::Allow
    }
}
