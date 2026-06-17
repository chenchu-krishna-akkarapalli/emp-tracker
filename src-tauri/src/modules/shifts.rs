//! Module `shifts` — Shift & Rota Scheduling Engine.
use crate::auth::{enforce_shifts, ShiftClearance, SessionState};
use crate::middleware::{aegis, FieldKind, RequestCtx};
use crate::storage::{audit_append, Db};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;
use ts_rs::TS;
use chrono::{NaiveDate, Duration};
use uuid::Uuid;

#[derive(Serialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct ShiftTemplateDto {
    pub id: i64,
    pub name: String,
    pub slot_mask: u32,
    pub color: String,
}

#[derive(Serialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct RotaAssignmentDto {
    pub id: i64,
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub shift_id: Option<i64>,
    pub shift_name: Option<String>,
    pub date_string: String,
    pub slot_mask: u32,
    pub total_hours: f64,
    pub night_hours: f64,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct DefineShiftTemplate {
    pub name: String,
    pub slot_mask: u32,
    pub color: String,
}

#[derive(Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "../../src/types/")]
pub struct CommitRotaAssignment {
    pub employee_id: i64,
    pub shift_id: Option<i64>,
    pub date_string: String,
    pub override_conflict: bool,
}

// ── shift allowance parameters ───────────────────────────────────────────────

const NIGHT_SHIFT_MASK: u32 = 0x3FC0003F; // bits 22..23, 0..5, and next-day 24..29

fn calculate_shift_metrics(slot_mask: u32) -> (f64, f64) {
    let total_hours = slot_mask.count_ones() as f64;
    let night_hours = (slot_mask & NIGHT_SHIFT_MASK).count_ones() as f64;
    (total_hours, night_hours)
}

// ── overlap and rest gap validation ──────────────────────────────────────────

/// Helper to get the shift mask assigned to an employee on a given date.
fn get_daily_mask(conn: &Connection, employee_id: i64, date_str: &str) -> u32 {
    conn.query_row(
        "SELECT slot_mask FROM rota_assignments WHERE employee_id = ?1 AND date_string = ?2",
        rusqlite::params![employee_id, date_str],
        |r| r.get::<_, u32>(0),
    )
    .unwrap_or(0)
}

/// Checks if a gap between working shifts is less than 11 hours.
/// Stitching a 3-day window into a u128 timeline (hours 0 to 80).
fn check_rest_period_violation(mask_prev: u32, mask_curr: u32, mask_next: u32) -> bool {
    let timeline: u128 = (mask_prev as u128) 
        | ((mask_curr as u128) << 24) 
        | ((mask_next as u128) << 48);

    let mut last_active: Option<usize> = None;
    for i in 0..80 {
        let bit_active = (timeline & (1 << i)) != 0;
        if bit_active {
            if let Some(prev) = last_active {
                let gap = i - prev - 1;
                if gap > 0 && gap < 11 {
                    return true; // violation
                }
            }
            last_active = Some(i);
        }
    }
    false
}

// ── IPC Command Handlers ─────────────────────────────────────────────────────

#[tauri::command]
pub fn get_shift_templates(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<ShiftTemplateDto>, String> {
    let _actor = enforce_shifts(&session, ShiftClearance::VIEW_ROSTER)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    let mut stmt = conn
        .prepare("SELECT id, name, slot_mask, color FROM shift_templates ORDER BY name")
        .map_err(|e| format!("storage error: {e}"))?;

    let mut rows = stmt.query([]).map_err(|e| format!("storage error: {e}"))?;
    let mut list = Vec::new();

    while let Some(row) = rows.next().map_err(|e| format!("storage error: {e}"))? {
        list.push(ShiftTemplateDto {
            id: row.get(0).map_err(|e| e.to_string())?,
            name: row.get(1).map_err(|e| e.to_string())?,
            slot_mask: row.get(2).map_err(|e| e.to_string())?,
            color: row.get(3).map_err(|e| e.to_string())?,
        });
    }

    Ok(list)
}

#[tauri::command]
pub fn define_shift_template(
    req: DefineShiftTemplate,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<String, String> {
    let actor = enforce_shifts(&session, ShiftClearance::DEFINE_PATTERNS)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // AEGIS validation gates
    let mut ctx = RequestCtx::new("define_shift_template")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("name", req.name, 50, FieldKind::FreeText)
        .field("color", req.color, 20, FieldKind::FreeText);
    
    aegis().inspect(&mut ctx)?;

    let name = ctx.take("name");
    let color = ctx.take("color");

    let now = chrono::Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO shift_templates (name, slot_mask, color, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4)",
        rusqlite::params![name, req.slot_mask, color, now],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    let id = conn.last_insert_rowid();

    audit_append(&conn, Some(actor.employee_id), "shifts", "template.define", None, Some(&id.to_string()))?;

    Ok("Shift template defined successfully".to_string())
}

#[tauri::command]
pub fn get_rota_assignments(
    start_date: String,
    end_date: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<RotaAssignmentDto>, String> {
    let actor = enforce_shifts(&session, ShiftClearance::VIEW_ROSTER)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // AEGIS validation gates
    let mut ctx = RequestCtx::new("get_rota_assignments")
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
            "SELECT r.id, r.employee_id, e.employee_code, e.full_name, r.shift_id, s.name, r.date_string, r.slot_mask
             FROM rota_assignments r
             JOIN employees e ON r.employee_id = e.id
             LEFT JOIN shift_templates s ON r.shift_id = s.id
             WHERE r.date_string BETWEEN ?1 AND ?2
             ORDER BY r.date_string ASC, e.employee_code ASC",
        )
        .map_err(|e| format!("storage error: {e}"))?;

    let mut rows = stmt
        .query(rusqlite::params![start_date, end_date])
        .map_err(|e| format!("storage error: {e}"))?;

    let mut list = Vec::new();
    while let Some(row) = rows.next().map_err(|e| format!("storage error: {e}"))? {
        let slot_mask: u32 = row.get(7).map_err(|e| e.to_string())?;
        let (total_hours, night_hours) = calculate_shift_metrics(slot_mask);

        list.push(RotaAssignmentDto {
            id: row.get(0).map_err(|e| e.to_string())?,
            employee_id: row.get(1).map_err(|e| e.to_string())?,
            employee_code: row.get(2).map_err(|e| e.to_string())?,
            full_name: row.get(3).map_err(|e| e.to_string())?,
            shift_id: row.get(4).map_err(|e| e.to_string())?,
            shift_name: row.get(5).map_err(|e| e.to_string())?,
            date_string: row.get(6).map_err(|e| e.to_string())?,
            slot_mask,
            total_hours,
            night_hours,
        });
    }

    Ok(list)
}

#[tauri::command]
pub fn commit_rota_assignment(
    req: CommitRotaAssignment,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<String, String> {
    let actor = enforce_shifts(&session, ShiftClearance::MODIFY_SCHEDULE)?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned".to_string())?;

    // AEGIS validation gates
    let mut ctx = RequestCtx::new("commit_rota_assignment")
        .with_db(&conn)
        .with_session(actor.clone())
        .with_workstation(db.workstation_tag())
        .field("employee_id", req.employee_id.to_string(), 50, FieldKind::FreeText)
        .field("date_string", req.date_string.clone(), 10, FieldKind::FreeText);
    aegis().inspect(&mut ctx)?;

    let date_string = ctx.take("date_string");
    let employee_id = req.employee_id;

    // Load proposed slot mask
    let proposed_mask = if let Some(s_id) = req.shift_id {
        conn.query_row(
            "SELECT slot_mask FROM shift_templates WHERE id = ?1",
            [s_id],
            |r| r.get::<_, u32>(0),
        )
        .map_err(|_| "Invalid shift template ID".to_string())?
    } else {
        0 // Off-duty / cleared
    };

    // Parse dates to query adjacent days D-1 and D+1
    let curr_date = NaiveDate::parse_from_str(&date_string, "%Y-%m-%d")
        .map_err(|_| "Invalid date format".to_string())?;
    let prev_date = (curr_date - Duration::days(1)).format("%Y-%m-%d").to_string();
    let next_date = (curr_date + Duration::days(1)).format("%Y-%m-%d").to_string();

    let mask_prev = get_daily_mask(&conn, employee_id, &prev_date);
    let mask_next = get_daily_mask(&conn, employee_id, &next_date);

    // 1. Overlap Conflict Checks (spillovers)
    let overlap_prev = ((mask_prev >> 24) & proposed_mask) != 0;
    let overlap_next = ((proposed_mask >> 24) & mask_next) != 0;

    if overlap_prev || overlap_next {
        return Err("Blocked (overlap): Overlapping shift hours detected".to_string());
    }

    // 2. Rest Period Violation Checks
    let rest_violation = check_rest_period_violation(mask_prev, proposed_mask, mask_next);
    if rest_violation && !req.override_conflict {
        return Err(
            "Blocked (policy): Scheduling violates the minimum 11-hour consecutive rest gap limit. Requires OVERRIDE_CONFLICT."
                .to_string(),
        );
    }

    if rest_violation && req.override_conflict {
        // Enforce the override bitmask clearance
        if !actor.shift_clearance.contains(ShiftClearance::OVERRIDE_CONFLICT) {
            return Err("Access denied: Requires ShiftClearance::OVERRIDE_CONFLICT to override scheduling violations.".to_string());
        }
    }

    // Upsert the assignment record
    let now = chrono::Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO rota_assignments (employee_id, shift_id, date_string, slot_mask, override_conflict, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
         ON CONFLICT(employee_id, date_string) DO UPDATE SET
            shift_id = excluded.shift_id,
            slot_mask = excluded.slot_mask,
            override_conflict = excluded.override_conflict,
            updated_at = excluded.updated_at",
        rusqlite::params![
            employee_id,
            req.shift_id,
            date_string,
            proposed_mask,
            if req.override_conflict { 1 } else { 0 },
            now
        ],
    )
    .map_err(|e| format!("storage error: {e}"))?;

    audit_append(
        &conn,
        Some(actor.employee_id),
        "shifts",
        "assignment.commit",
        None,
        req.shift_id.map(|id| id.to_string()).as_deref(),
    )?;

    Ok("Rota assignment committed successfully".to_string())
}

// ── Unit Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allowance_calculation() {
        // General shift (9 AM - 5 PM): bits 9..16 set (130560).
        // Total working hours = 8. Night hours = 0.
        let (tot, nite) = calculate_shift_metrics(130560);
        assert_eq!(tot, 8.0);
        assert_eq!(nite, 0.0);

        // Night shift (10 PM - 6 AM): bits 22..23 and spillover 24..29 set.
        // Total working hours = 8. Night hours = 8.
        let (tot, nite) = calculate_shift_metrics(0x3FC00000);
        assert_eq!(tot, 8.0);
        assert_eq!(nite, 8.0);
    }

    #[test]
    fn test_overlap_conflict_detection() {
        // Shift A on Day 1 ends at 6 AM (sets spillover bits 24..29).
        let mask_prev = 0x3FC00000;
        // Shift B on Day 2 starts at 4 AM (sets bit 4).
        // Spillover from Day 1 overlaps with Day 2 morning.
        let proposed_mask = 0x00000010;

        let overlap = ((mask_prev >> 24) & proposed_mask) != 0;
        assert!(overlap); // should detect overlap
    }

    #[test]
    fn test_rest_period_violation() {
        // Shift A on Day 1 ends at 6 AM (sets spillover bits 24..29, i.e., Day 2 0..5).
        let mask_prev = 0x3FC00000;
        // Proposed Shift B on Day 2 starts at 9 AM (General shift, sets bit 9).
        // Gap is from 6 AM to 9 AM (3 hours), violating the 11-hour rest limit.
        let proposed_mask = 0x0001FE00;
        
        let violation = check_rest_period_violation(mask_prev, proposed_mask, 0);
        assert!(violation); // 3 hours rest < 11 hours rest limit

        // If Shift B starts at 6 PM (sets bits 18..23, i.e. 0x00FC0000).
        // Gap is from 6 AM to 6 PM (12 hours). No rest violation.
        let proposed_mask_ok = 0x00FC0000;
        let violation_ok = check_rest_period_violation(mask_prev, proposed_mask_ok, 0);
        assert!(!violation_ok);
    }
}
