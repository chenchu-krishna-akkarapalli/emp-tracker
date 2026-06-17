//! Module `leave` — Leave Management & Accrual Engine.
use crate::auth::{enforce_leave, enforce_rbac, LeaveClearance, SessionState, EssAccess};
use crate::middleware::{aegis, FieldKind, RequestCtx};
use crate::storage::{audit_append, sha256_hex, Db};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;
use chrono::{NaiveDate, Datelike};
use uuid::Uuid;

#[derive(Serialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct LeaveBalanceDto {
    pub leave_type: String,
    pub balance: f64,
    pub pending_balance: f64,
}

#[derive(Serialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct LeaveRequestDto {
    pub id: i64,
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub leave_type: String,
    pub start_date: String,
    pub end_date: String,
    pub days: f64,
    pub loss_of_pay_days: f64,
    pub status: String,
    pub reason: String,
    pub created_at: String,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct SubmitLeaveRequest {
    pub leave_type: String,
    pub start_date: String,
    pub end_date: String,
    pub reason: String,
}

#[derive(Serialize, TS)]
#[ts(export, export_to = "../../src/types/")]
pub struct TeamAbsenceDto {
    pub date: String,
    pub count: u32,
}

// ── regional policy and blackout rules ───────────────────────────────────────

const HOLIDAYS: &[&str] = &["2026-01-01", "2026-07-04", "2026-11-26", "2026-12-25"];
const BLACKOUT_DATES: &[&str] = &["2026-06-30", "2026-12-24", "2026-12-25", "2026-12-26", "2026-12-31"];

fn is_holiday(date_str: &str) -> bool {
    HOLIDAYS.contains(&date_str)
}

fn is_blackout(date_str: &str) -> bool {
    BLACKOUT_DATES.contains(&date_str)
}

/// Helper: calculates the actual leave days excluding weekends and holidays.
/// Also intercepts blackout dates, returning Err if blackout overlap and not overridden.
fn evaluate_leave_days(
    start_str: &str,
    end_str: &str,
    has_override: bool,
) -> Result<f64, String> {
    let start = NaiveDate::parse_from_str(start_str, "%Y-%m-%d")
        .map_err(|_| "Invalid start date format (use YYYY-MM-DD)".to_string())?;
    let end = NaiveDate::parse_from_str(end_str, "%Y-%m-%d")
        .map_err(|_| "Invalid end date format (use YYYY-MM-DD)".to_string())?;

    if start > end {
        return Err("Start date must be before or equal to end date".to_string());
    }

    let mut working_days = 0.0;
    let mut curr = start;
    while curr <= end {
        let curr_str = curr.format("%Y-%m-%d").to_string();
        
        // Intercept Blackout Dates (Task 3)
        if is_blackout(&curr_str) && !has_override {
            return Err(format!(
                "Blocked (policy): Request overlaps with corporate blackout date '{curr_str}'. Requires ADMIN_OVERRIDE."
            ));
        }

        let is_weekend = curr.weekday().number_from_monday() > 5;
        if !is_weekend && !is_holiday(&curr_str) {
            working_days += 1.0;
        }
        curr = curr.succ_opt().ok_or_else(|| "date calculation overflow".to_string())?;
    }

    Ok(working_days)
}

fn count_completed_shifts(conn: &Connection, employee_id: i64) -> Result<u32, String> {
    // A completed shift is an 'in' punch followed by an 'out' punch (chronologically)
    let mut stmt = conn
        .prepare(
            "SELECT event_type FROM punch_queue WHERE employee_id = ?1 ORDER BY occurred_at ASC"
        )
        .map_err(|e| format!("storage error: {e}"))?;
    
    let mut rows = stmt
        .query_map([employee_id], |r| r.get::<_, String>(0))
        .map_err(|e| format!("storage error: {e}"))?;

    let mut completed_shifts = 0;
    let mut inside = false;

    while let Some(row_res) = rows.next() {
        let event_type = row_res.map_err(|e| format!("storage error: {e}"))?;
        match event_type.as_str() {
            "in" => {
                inside = true;
            }
            "out" => {
                if inside {
                    completed_shifts += 1;
                    inside = false;
                }
            }
            _ => {}
        }
    }

    Ok(completed_shifts)
}

// ── dynamic accruals (Task 1) ────────────────────────────────────────────────

fn calculate_accrued_earned_leave(conn: &Connection, employee_id: i64) -> Result<f64, String> {
    let completed_shifts = count_completed_shifts(conn, employee_id)?;
    // Accrual rate: 0.05 days per completed shift
    let accrued = completed_shifts as f64 * 0.05;
    // Earned Leave carries a cap of 30.0 days carry-forward limit
    let capped = accrued.min(30.0);
    Ok(capped)
}

// ── balance helper ───────────────────────────────────────────────────────────

fn get_available_balances_internal(
    conn: &Connection,
    employee_id: i64,
) -> Result<Vec<LeaveBalanceDto>, String> {
    let earned_accrued = calculate_accrued_earned_leave(conn, employee_id)?;

    let leave_types = &["CasualLeave", "SickLeave", "EarnedLeave", "LossOfPay"];
    let mut dtos = Vec::new();

    for lt in leave_types {
        let base_bal: f64 = if *lt == "EarnedLeave" {
            earned_accrued
        } else if *lt == "CasualLeave" || *lt == "SickLeave" {
            10.0 // Default static allocation
        } else {
            0.0 // LossOfPay
        };

        // Query approved deductions
        let approved_deductions: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(days), 0.0) FROM leave_requests
                 WHERE employee_id = ?1 AND leave_type = ?2 AND status = 'Approved'",
                rusqlite::params![employee_id, *lt],
                |r| r.get(0),
            )
            .unwrap_or(0.0);

        // Query pending reservations
        let pending_reservation: f64 = conn
            .query_row(
                "SELECT COALESCE(SUM(days), 0.0) FROM leave_requests
                 WHERE employee_id = ?1 AND leave_type = ?2 AND status = 'PendingManager'",
                rusqlite::params![employee_id, *lt],
                |r| r.get(0),
            )
            .unwrap_or(0.0);

        let balance = if *lt == "LossOfPay" {
            // For LossOfPay, balance tracks accumulated unpaid days taken
            approved_deductions
        } else {
            (base_bal - approved_deductions).max(0.0)
        };

        dtos.push(LeaveBalanceDto {
            leave_type: lt.to_string(),
            balance,
            pending_balance: pending_reservation,
        });
    }

    Ok(dtos)
}

// ── IPC Command Handlers ─────────────────────────────────────────────────────

#[tauri::command]
pub fn get_leave_balances(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<LeaveBalanceDto>, String> {
    let actor = enforce_leave(&session, LeaveClearance::VIEW_BALANCES)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;
    get_available_balances_internal(&conn, actor.employee_id)
}

#[tauri::command]
pub fn submit_leave_request(
    req: SubmitLeaveRequest,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<String, String> {
    let actor = enforce_leave(&session, LeaveClearance::SUBMIT_REQUEST)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // AEGIS validation gates — inject the active session + workstation so G1
    // (identity) and G5 (authz) pass instead of "Blocked (G5): No active session".
    let mut ctx = RequestCtx::new("submit_leave_request")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("leave_type", req.leave_type, 30, FieldKind::Choice(&["CasualLeave", "SickLeave", "EarnedLeave", "LossOfPay"]))
        .field("start_date", req.start_date, 10, FieldKind::FreeText)
        .field("end_date", req.end_date, 10, FieldKind::FreeText)
        .field("reason", req.reason, 200, FieldKind::FreeText);
    
    aegis().inspect(&mut ctx)?;

    let leave_type = ctx.take("leave_type");
    let start_date = ctx.take("start_date");
    let end_date = ctx.take("end_date");
    let reason = ctx.take("reason");

    let has_override = actor.leave_clearance.contains(LeaveClearance::ADMIN_OVERRIDE);
    let requested_days = evaluate_leave_days(&start_date, &end_date, has_override)?;

    if requested_days <= 0.0 {
        return Err("Blocked (policy): Leave period contains zero working days".to_string());
    }

    // Check for Overlap (Task 2)
    let overlap_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM leave_requests
             WHERE employee_id = ?1 AND status IN ('PendingManager', 'Approved')
               AND NOT (end_date < ?2 OR start_date > ?3)",
            rusqlite::params![actor.employee_id, start_date, end_date],
            |r| r.get(0),
        )
        .unwrap_or(0);
    
    if overlap_count > 0 {
        return Err("Blocked (overlap): Overlapping request already exists for this date range".to_string());
    }

    // Check Balance and handle LOP split/conversion (Task 3 Verification)
    let balances = get_available_balances_internal(&conn, actor.employee_id)?;
    let balance_dto = balances.iter().find(|b| b.leave_type == leave_type)
        .ok_or_else(|| "Invalid leave type".to_string())?;
    
    let available_bal = balance_dto.balance - balance_dto.pending_balance;
    let now_str = chrono::Utc::now().to_rfc3339();

    // The notification quick-action buttons resolve ONE request id (the primary row).
    let primary_request_id: i64;

    if leave_type == "LossOfPay" || available_bal >= requested_days {
        // Direct request insert
        conn.execute(
            "INSERT INTO leave_requests (employee_id, leave_type, start_date, end_date, days, loss_of_pay_days, status, reason, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0.0, 'PendingManager', ?6, ?7, ?7)",
            rusqlite::params![actor.employee_id, leave_type, start_date, end_date, requested_days, reason, now_str],
        ).map_err(|e| format!("storage error: {e}"))?;
        let req_id = conn.last_insert_rowid();
        let req_id_str = req_id.to_string();

        audit_append(&conn, Some(actor.employee_id), "leave", "request.submit", None, Some(&req_id_str))?;
        primary_request_id = req_id;
    } else {
        // Balance exceeded: Automatic LossOfPay split (Task 3 Verification)
        let primary_days = available_bal.max(0.0);
        let lop_days = requested_days - primary_days;
        let mut split_primary: Option<i64> = None;

        if primary_days > 0.0 {
            // Primary leave request
            conn.execute(
                "INSERT INTO leave_requests (employee_id, leave_type, start_date, end_date, days, loss_of_pay_days, status, reason, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0.0, 'PendingManager', ?6, ?7, ?7)",
                rusqlite::params![actor.employee_id, leave_type, start_date, end_date, primary_days, reason, now_str],
            ).map_err(|e| format!("storage error: {e}"))?;
            let req_id1 = conn.last_insert_rowid();
            let req_id1_str = req_id1.to_string();

            audit_append(&conn, Some(actor.employee_id), "leave", "request.submit", None, Some(&req_id1_str))?;
            split_primary = Some(req_id1);
        }

        // LOP request
        let lop_reason = format!("{reason} (Auto-converted excess to LOP)");
        conn.execute(
            "INSERT INTO leave_requests (employee_id, leave_type, start_date, end_date, days, loss_of_pay_days, status, reason, created_at, updated_at)
             VALUES (?1, 'LossOfPay', ?2, ?3, ?4, ?4, 'PendingManager', ?5, ?6, ?6)",
            rusqlite::params![actor.employee_id, start_date, end_date, lop_days, lop_reason, now_str],
        ).map_err(|e| format!("storage error: {e}"))?;
        let req_id2 = conn.last_insert_rowid();
        let req_id2_str = req_id2.to_string();

        audit_append(&conn, Some(actor.employee_id), "leave", "request.submit_lop", None, Some(&req_id2_str))?;
        primary_request_id = split_primary.unwrap_or(req_id2);
    }

    // ── Persist a leave_applied notification for each local approver (bug-5 §1/§2) ──
    // payload_json carries request_id + action_state so the bell can render the
    // Approve/Reject buttons and flip them to a static chip on resolution.
    let body = format!("{leave_type} applied by {} ({})", actor.full_name, actor.employee_code);
    let payload = serde_json::json!({
        "applicant_code": actor.employee_code,
        "applicant_name": actor.full_name,
        "leave_type": leave_type,
        "start_date": start_date,
        "end_date": end_date,
        "request_id": primary_request_id,
        "action_state": "pending",
    })
    .to_string();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id FROM employees WHERE status = 'active' AND id <> ?1 \
           AND ((leave_clearance_mask & ?2) <> 0 OR (clearance_mask & ?3) <> 0)",
    ) {
        let approver_ids: Vec<i64> = stmt
            .query_map(
                rusqlite::params![
                    actor.employee_id,
                    LeaveClearance::EXECUTE_APPROVALS.bits() as i64,
                    EssAccess::MANAGER_REVIEW.bits() as i64,
                ],
                |r| r.get(0),
            )
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default();
        for aid in approver_ids {
            let _ = conn.execute(
                "INSERT INTO notifications (employee_id, kind, title, body, payload_json, created_at) \
                 VALUES (?1, 'leave_applied', ?2, ?3, ?4, ?5)",
                rusqlite::params![aid, "New leave request", body, payload, now_str],
            );
        }
    }

    Ok("Request submitted successfully".to_string())
}

#[tauri::command]
pub fn get_leave_requests(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<LeaveRequestDto>, String> {
    let actor = enforce_leave(&session, LeaveClearance::VIEW_BALANCES)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let is_manager = actor.clearance.contains(EssAccess::MANAGER_REVIEW) || 
                     actor.leave_clearance.contains(LeaveClearance::EXECUTE_APPROVALS);

    let query = if is_manager {
        // Managers see all requests from their department (or all requests for demo simplicity)
        "SELECT r.id, r.employee_id, e.employee_code, e.full_name, r.leave_type, r.start_date, r.end_date, r.days, r.loss_of_pay_days, r.status, r.reason, r.created_at
         FROM leave_requests r JOIN employees e ON r.employee_id = e.id
         ORDER BY r.created_at DESC"
    } else {
        // Employees only see their own
        "SELECT r.id, r.employee_id, e.employee_code, e.full_name, r.leave_type, r.start_date, r.end_date, r.days, r.loss_of_pay_days, r.status, r.reason, r.created_at
         FROM leave_requests r JOIN employees e ON r.employee_id = e.id
         WHERE r.employee_id = ?1
         ORDER BY r.created_at DESC"
    };

    let mut stmt = conn.prepare(query).map_err(|e| format!("storage error: {e}"))?;
    
    let mut rows = if is_manager {
        stmt.query([])
    } else {
        stmt.query([actor.employee_id])
    }.map_err(|e| format!("storage error: {e}"))?;

    let mut list = Vec::new();
    while let Some(row) = rows.next().map_err(|e| format!("storage error: {e}"))? {
        list.push(LeaveRequestDto {
            id: row.get(0).map_err(|e| e.to_string())?,
            employee_id: row.get(1).map_err(|e| e.to_string())?,
            employee_code: row.get(2).map_err(|e| e.to_string())?,
            full_name: row.get(3).map_err(|e| e.to_string())?,
            leave_type: row.get(4).map_err(|e| e.to_string())?,
            start_date: row.get(5).map_err(|e| e.to_string())?,
            end_date: row.get(6).map_err(|e| e.to_string())?,
            days: row.get(7).map_err(|e| e.to_string())?,
            loss_of_pay_days: row.get(8).map_err(|e| e.to_string())?,
            status: row.get(9).map_err(|e| e.to_string())?,
            reason: row.get(10).map_err(|e| e.to_string())?,
            created_at: row.get(11).map_err(|e| e.to_string())?,
        });
    }
    Ok(list)
}

#[tauri::command]
pub fn approve_leave_request(
    request_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_leave(&session, LeaveClearance::EXECUTE_APPROVALS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let current_status: String = conn
        .query_row(
            "SELECT status FROM leave_requests WHERE id = ?1",
            [request_id],
            |r| r.get(0),
        )
        .map_err(|_| "Request not found".to_string())?;

    if current_status != "PendingManager" {
        return Err("Blocked (workflow): request is not in PendingManager status".to_string());
    }

    let now_str = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE leave_requests SET status = 'Approved', updated_at = ?1 WHERE id = ?2",
        rusqlite::params![now_str, request_id],
    ).map_err(|e| format!("storage error: {e}"))?;

    audit_append(
        &conn,
        Some(actor.employee_id),
        "leave",
        "request.approve",
        Some("PendingManager"),
        Some("Approved"),
    )?;

    // Flip the approvers' leave_applied notification action_state → static chip (bug-5 §2).
    let _ = conn.execute(
        "UPDATE notifications SET payload_json = json_set(payload_json, '$.action_state', ?1) \
         WHERE kind = 'leave_applied' AND json_extract(payload_json, '$.request_id') = ?2",
        rusqlite::params!["approved", request_id],
    );

    Ok(())
}

#[tauri::command]
pub fn reject_leave_request(
    request_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let actor = enforce_leave(&session, LeaveClearance::EXECUTE_APPROVALS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let current_status: String = conn
        .query_row(
            "SELECT status FROM leave_requests WHERE id = ?1",
            [request_id],
            |r| r.get(0),
        )
        .map_err(|_| "Request not found".to_string())?;

    if current_status != "PendingManager" {
        return Err("Blocked (workflow): request is not in PendingManager status".to_string());
    }

    let now_str = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE leave_requests SET status = 'Rejected', updated_at = ?1 WHERE id = ?2",
        rusqlite::params![now_str, request_id],
    ).map_err(|e| format!("storage error: {e}"))?;

    audit_append(
        &conn,
        Some(actor.employee_id),
        "leave",
        "request.reject",
        Some("PendingManager"),
        Some("Rejected"),
    )?;

    let _ = conn.execute(
        "UPDATE notifications SET payload_json = json_set(payload_json, '$.action_state', ?1) \
         WHERE kind = 'leave_applied' AND json_extract(payload_json, '$.request_id') = ?2",
        rusqlite::params!["rejected", request_id],
    );

    Ok(())
}

#[tauri::command]
pub fn get_team_absences(
    start_date: String,
    end_date: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<TeamAbsenceDto>, String> {
    let _actor = enforce_leave(&session, LeaveClearance::VIEW_BALANCES)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // AEGIS validation G2
    if start_date.len() > 10 || end_date.len() > 10 {
        return Err("Blocked (G2): date length invalid".to_string());
    }

    // Load all approved leave requests for the period
    let mut stmt = conn
        .prepare(
            "SELECT start_date, end_date FROM leave_requests
             WHERE status = 'Approved' AND NOT (end_date < ?1 OR start_date > ?2)"
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let mut rows = stmt
        .query_map(rusqlite::params![start_date, end_date], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|e| format!("storage error: {e}"))?;

    let start = NaiveDate::parse_from_str(&start_date, "%Y-%m-%d")
        .map_err(|_| "Invalid start date format".to_string())?;
    let end = NaiveDate::parse_from_str(&end_date, "%Y-%m-%d")
        .map_err(|_| "Invalid end date format".to_string())?;

    // Compile absences per day
    let mut curr = start;
    let mut absences = Vec::new();

    let mut ranges = Vec::new();
    while let Some(row_res) = rows.next() {
        ranges.push(row_res.map_err(|e| format!("storage error: {e}"))?);
    }

    while curr <= end {
        let mut count = 0;
        for (r_start_str, r_end_str) in &ranges {
            let r_start = NaiveDate::parse_from_str(r_start_str, "%Y-%m-%d").unwrap();
            let r_end = NaiveDate::parse_from_str(r_end_str, "%Y-%m-%d").unwrap();
            if curr >= r_start && curr <= r_end {
                count += 1;
            }
        }
        absences.push(TeamAbsenceDto {
            date: curr.format("%Y-%m-%d").to_string(),
            count,
        });
        curr = curr.succ_opt().unwrap();
    }

    Ok(absences)
}

// ── Unit Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    fn setup_test_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE employees (
                id                   INTEGER PRIMARY KEY,
                employee_code        TEXT NOT NULL,
                full_name            TEXT NOT NULL,
                email                TEXT NOT NULL,
                leave_clearance_mask INTEGER DEFAULT 3
             );
             CREATE TABLE punch_queue (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id INTEGER NOT NULL,
                event_type  TEXT NOT NULL,
                occurred_at TEXT NOT NULL
             );
             CREATE TABLE leave_balances (
                employee_id INTEGER NOT NULL,
                leave_type  TEXT NOT NULL,
                balance     REAL NOT NULL,
                updated_at  TEXT NOT NULL,
                PRIMARY KEY(employee_id, leave_type)
             );
             CREATE TABLE leave_requests (
                id               INTEGER PRIMARY KEY AUTOINCREMENT,
                employee_id      INTEGER NOT NULL,
                leave_type       TEXT NOT NULL,
                start_date       TEXT NOT NULL,
                end_date         TEXT NOT NULL,
                days             REAL NOT NULL,
                loss_of_pay_days REAL DEFAULT 0.0,
                status           TEXT NOT NULL,
                reason           TEXT NOT NULL,
                created_at       TEXT NOT NULL,
                updated_at       TEXT NOT NULL
             );"
        ).unwrap();
        conn
    }

    #[test]
    fn test_weekend_and_holiday_exclusion() {
        // Jan 1, 2026 is a Thursday (Holiday)
        // Jan 2, 2026 is a Friday (Working)
        // Jan 3, 2026 is a Saturday (Weekend)
        // Jan 4, 2026 is a Sunday (Weekend)
        // Jan 5, 2026 is a Monday (Working)
        let days = evaluate_leave_days("2026-01-01", "2026-01-05", false).unwrap();
        // Thursday excluded (holiday), Sat/Sun excluded (weekend).
        // Only Jan 2 and Jan 5 count.
        assert_eq!(days, 2.0);
    }

    #[test]
    fn test_blackout_date_blocking() {
        // Jun 30, 2026 is corporate blackout
        let res_no_override = evaluate_leave_days("2026-06-29", "2026-07-01", false);
        assert!(res_no_override.is_err());
        assert!(res_no_override.unwrap_err().contains("blackout date"));

        let res_override = evaluate_leave_days("2026-06-29", "2026-07-01", true);
        assert!(res_override.is_ok());
    }

    #[test]
    fn test_dynamic_accruals() {
        let conn = setup_test_db();
        let emp_id: i64 = 1;

        // Insert punch cycles (in/out)
        conn.execute("INSERT INTO punch_queue (employee_id, event_type, occurred_at) VALUES (?1, 'in', '2026-01-01T09:00:00')", [emp_id]).unwrap();
        conn.execute("INSERT INTO punch_queue (employee_id, event_type, occurred_at) VALUES (?1, 'out', '2026-01-01T17:00:00')", [emp_id]).unwrap();

        conn.execute("INSERT INTO punch_queue (employee_id, event_type, occurred_at) VALUES (?1, 'in', '2026-01-02T09:00:00')", [emp_id]).unwrap();
        conn.execute("INSERT INTO punch_queue (employee_id, event_type, occurred_at) VALUES (?1, 'out', '2026-01-02T17:00:00')", [emp_id]).unwrap();

        let count = count_completed_shifts(&conn, emp_id).unwrap();
        assert_eq!(count, 2);

        let accrued = calculate_accrued_earned_leave(&conn, emp_id).unwrap();
        assert_eq!(accrued, 0.1); // 2 * 0.05
    }
}
