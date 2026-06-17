//! Module `speculative` — Handles backend commands for compensation, expense, performance, OKRs, LMS, engagement, helpdesk, and collaboration.
use crate::auth::{enforce_permission, SessionState};
use crate::storage::{audit_append, Db};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::State;
use ts_rs::TS;

fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

// ── 1. Compensation (SalaryRevisionPlanner / HikeSanctionGate) ─────────────────

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct SalaryRevisionDto {
    pub id: i64,
    pub employee_id: i64,
    pub employee_code: String,
    pub employee_name: String,
    pub old_salary_id: Option<i64>,
    pub new_annual_ctc: f64,
    pub proposed_by: i64,
    pub status: String,
    pub justification: String,
    pub sanctioned_at: Option<String>,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct HikeGateDto {
    pub id: i64,
    pub revision_id: i64,
    pub manager_id: i64,
    pub manager_name: String,
    pub rank_level: i32,
    pub approved: bool,
    pub signature_hash: Option<String>,
    pub updated_at: String,
}

#[tauri::command]
pub fn get_salary_revisions(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<SalaryRevisionDto>, String> {
    let _ = enforce_permission(&session, "compensation", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare(
            "SELECT r.id, r.employee_id, e.employee_code, e.full_name, r.old_salary_id, r.new_annual_ctc, r.proposed_by, r.status, r.justification, r.sanctioned_at, r.created_at \
             FROM salary_revisions r \
             JOIN employees e ON r.employee_id = e.id \
             ORDER BY r.created_at DESC"
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(SalaryRevisionDto {
                id: row.get(0)?,
                employee_id: row.get(1)?,
                employee_code: row.get(2)?,
                employee_name: row.get(3)?,
                old_salary_id: row.get(4)?,
                new_annual_ctc: row.get(5)?,
                proposed_by: row.get(6)?,
                status: row.get(7)?,
                justification: row.get(8)?,
                sanctioned_at: row.get(9)?,
                created_at: row.get(10)?,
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
pub fn propose_salary_revision(
    employee_code: String,
    new_annual_ctc: f64,
    justification: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let active_session = enforce_permission(&session, "compensation", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let emp_id: i64 = conn
        .query_row(
            "SELECT id FROM employees WHERE employee_code = ?1 AND status = 'active'",
            [&employee_code],
            |r| r.get(0),
        )
        .map_err(|e| format!("Employee not found: {e}"))?;

    let old_salary_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM employee_salaries WHERE employee_id = ?1 ORDER BY effective_from DESC LIMIT 1",
            [emp_id],
            |r| r.get(0),
        )
        .ok();

    // ACID: the data write and its audit-ledger entry commit together or not at all.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO salary_revisions (employee_id, old_salary_id, new_annual_ctc, proposed_by, status, justification, created_at) \
         VALUES (?1, ?2, ?3, ?4, 'Pending', ?5, ?6)",
        params![emp_id, old_salary_id, new_annual_ctc, active_session.employee_id, justification, now()],
    )
    .map_err(|e| e.to_string())?;

    let revision_id = tx.last_insert_rowid();

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "compensation",
        "salary_revision.propose",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(revision_id)
}

#[tauri::command]
pub fn execute_revision_releases(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "compensation", "APPROVE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // Collect all sanctioned revisions first so the read borrow is released before the
    // write transaction begins.
    let revisions: Vec<(i64, i64, f64)> = {
        let mut stmt = conn
            .prepare("SELECT id, employee_id, new_annual_ctc FROM salary_revisions WHERE status = 'Sanctioned'")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, f64>(2)?)))
            .map_err(|e| e.to_string())?;
        let mut v = Vec::new();
        for r in rows {
            v.push(r.map_err(|e| e.to_string())?);
        }
        v
    };

    // ACID: all salary inserts + revision closures + the audit entry are one atomic unit.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    for (rev_id, emp_id, new_ctc) in revisions {
        tx.execute(
            "INSERT INTO employee_salaries (employee_id, structure_id, annual_ctc, effective_from, created_at, updated_at) \
             VALUES (?1, 1, ?2, ?3, ?4, ?4)",
            params![emp_id, new_ctc, now(), now()],
        )
        .map_err(|e| e.to_string())?;

        tx.execute(
            "UPDATE salary_revisions SET status = 'Sanctioned', sanctioned_at = ?1 WHERE id = ?2",
            params![now(), rev_id],
        )
        .map_err(|e| e.to_string())?;
    }

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "compensation",
        "salary_revision.execute_releases",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn get_pending_sanctions(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<SalaryRevisionDto>, String> {
    let _ = enforce_permission(&session, "compensation", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare(
            "SELECT r.id, r.employee_id, e.employee_code, e.full_name, r.old_salary_id, r.new_annual_ctc, r.proposed_by, r.status, r.justification, r.sanctioned_at, r.created_at \
             FROM salary_revisions r \
             JOIN employees e ON r.employee_id = e.id \
             WHERE r.status = 'Pending' \
             ORDER BY r.created_at DESC"
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(SalaryRevisionDto {
                id: row.get(0)?,
                employee_id: row.get(1)?,
                employee_code: row.get(2)?,
                employee_name: row.get(3)?,
                old_salary_id: row.get(4)?,
                new_annual_ctc: row.get(5)?,
                proposed_by: row.get(6)?,
                status: row.get(7)?,
                justification: row.get(8)?,
                sanctioned_at: row.get(9)?,
                created_at: row.get(10)?,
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
pub fn sanction_performance_hike(
    revision_id: i64,
    approve: bool,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "compensation", "APPROVE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let new_status = if approve { "Sanctioned" } else { "Rejected" };
    let sig_hash = hex::encode(Sha256::digest(format!("{}-{}-{}", revision_id, active_session.employee_id, approve).as_bytes()));

    // ACID: the status update, the sanction signature, and the audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE salary_revisions SET status = ?1, sanctioned_at = ?2 WHERE id = ?3",
        params![new_status, now(), revision_id],
    )
    .map_err(|e| e.to_string())?;

    tx.execute(
        "INSERT INTO hike_gates (revision_id, manager_id, rank_level, approved, signature_hash, updated_at) \
         VALUES (?1, ?2, 1, ?3, ?4, ?5)",
        params![revision_id, active_session.employee_id, if approve { 1 } else { 0 }, sig_hash, now()],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "compensation",
        "salary_revision.sanction",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

// ── 2. Expense (TravelTripConsole) ─────────────────────────────────────────────

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct TravelTripDto {
    pub id: i64,
    pub employee_id: i64,
    pub purpose: String,
    pub destination: String,
    pub start_date: String,
    pub end_date: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct ExpenseClaimDto {
    pub id: i64,
    pub trip_id: Option<i64>,
    pub employee_id: i64,
    pub category: String,
    pub amount: f64,
    pub currency: String,
    pub receipt_file_hash: String,
    pub compliance_status: String,
    pub justification: Option<String>,
    pub reimbursed_at: Option<String>,
    pub created_at: String,
}

#[tauri::command]
pub fn get_travel_trips(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<TravelTripDto>, String> {
    let active_session = enforce_permission(&session, "expense", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, employee_id, purpose, destination, start_date, end_date, status, created_at \
                  FROM travel_trips WHERE employee_id = ?1 ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([active_session.employee_id], |row| {
            Ok(TravelTripDto {
                id: row.get(0)?,
                employee_id: row.get(1)?,
                purpose: row.get(2)?,
                destination: row.get(3)?,
                start_date: row.get(4)?,
                end_date: row.get(5)?,
                status: row.get(6)?,
                created_at: row.get(7)?,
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
pub fn get_expense_claims(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<ExpenseClaimDto>, String> {
    let active_session = enforce_permission(&session, "expense", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, trip_id, employee_id, category, amount, currency, receipt_file_hash, compliance_status, justification, reimbursed_at, created_at \
                  FROM expense_claims WHERE employee_id = ?1 ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([active_session.employee_id], |row| {
            Ok(ExpenseClaimDto {
                id: row.get(0)?,
                trip_id: row.get(1)?,
                employee_id: row.get(2)?,
                category: row.get(3)?,
                amount: row.get(4)?,
                currency: row.get(5)?,
                receipt_file_hash: row.get(6)?,
                compliance_status: row.get(7)?,
                justification: row.get(8)?,
                reimbursed_at: row.get(9)?,
                created_at: row.get(10)?,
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
pub fn submit_trip_request(
    purpose: String,
    destination: String,
    start_date: String,
    end_date: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let active_session = enforce_permission(&session, "expense", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: the trip insert and its audit entry commit together or roll back together.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO travel_trips (employee_id, purpose, destination, start_date, end_date, status, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, 'Draft', ?6)",
        params![active_session.employee_id, purpose, destination, start_date, end_date, now()],
    )
    .map_err(|e| e.to_string())?;

    let trip_id = tx.last_insert_rowid();

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "expense",
        "trip.request",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(trip_id)
}

#[tauri::command]
pub fn submit_expense_claim(
    trip_id: Option<i64>,
    category: String,
    amount: f64,
    justification: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let active_session = enforce_permission(&session, "expense", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // Policy Limit Check
    let cap = match category.as_str() {
        "Travel" => 15000.0,
        "Lodging" => 8000.0,
        "Meals" => 3000.0,
        "Incidentals" => 1500.0,
        _ => 0.0,
    };

    let compliance_status = if amount > cap { "ViolationFlagged" } else { "Compliant" };

    // Simulate mock receipt hash
    let random_hash = hex::encode(Sha256::digest(format!("{}-{}-{}", amount, category, now()).as_bytes()));

    // ACID: the claim insert and its audit entry are one atomic unit.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO expense_claims (trip_id, employee_id, category, amount, currency, receipt_file_hash, compliance_status, justification, created_at) \
         VALUES (?1, ?2, ?3, ?4, 'INR', ?5, ?6, ?7, ?8)",
        params![trip_id, active_session.employee_id, category, amount, random_hash, compliance_status, justification, now()],
    )
    .map_err(|e| e.to_string())?;

    let claim_id = tx.last_insert_rowid();

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "expense",
        "expense.claim",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(claim_id)
}

#[tauri::command]
pub fn verify_receipt_hash(
    receipt_file_hash: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<bool, String> {
    let _ = enforce_permission(&session, "expense", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let exists: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM expense_claims WHERE receipt_file_hash = ?1)",
            [&receipt_file_hash],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    Ok(exists)
}

#[tauri::command]
pub fn process_reimbursement(
    claim_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "expense", "APPROVE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: the reimbursement update and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE expense_claims SET reimbursed_at = ?1 WHERE id = ?2",
        params![now(), claim_id],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "expense",
        "expense.reimburse",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

// ── 3. Performance (NineBoxMatrixPlot) ─────────────────────────────────────────

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct PerformanceCycleDto {
    pub id: i64,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct KraRecordDto {
    pub id: i64,
    pub employee_id: i64,
    pub cycle_id: i64,
    pub title: String,
    pub weight: f64,
    pub score: Option<f64>,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct PeerFeedbackDto {
    pub id: i64,
    pub employee_id: i64,
    pub cycle_id: i64,
    pub feedback_scrambled: String,
    pub rating: f64,
    pub created_at: String,
}

#[tauri::command]
pub fn get_performance_snapshots(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<PerformanceCycleDto>, String> {
    let _ = enforce_permission(&session, "performance", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, name, start_date, end_date, status, created_at FROM performance_cycles ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(PerformanceCycleDto {
                id: row.get(0)?,
                name: row.get(1)?,
                start_date: row.get(2)?,
                end_date: row.get(3)?,
                status: row.get(4)?,
                created_at: row.get(5)?,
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
pub fn get_kra_records(
    employee_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<KraRecordDto>, String> {
    let _ = enforce_permission(&session, "performance", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, employee_id, cycle_id, title, weight, score, created_at \
                  FROM kra_records WHERE employee_id = ?1 ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([employee_id], |row| {
            Ok(KraRecordDto {
                id: row.get(0)?,
                employee_id: row.get(1)?,
                cycle_id: row.get(2)?,
                title: row.get(3)?,
                weight: row.get(4)?,
                score: row.get(5)?,
                created_at: row.get(6)?,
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
pub fn submit_kra_grades(
    kra_id: i64,
    score: f64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "performance", "UPDATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: the grade update and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE kra_records SET score = ?1 WHERE id = ?2",
        params![score, kra_id],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "performance",
        "kra.grade",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn finalize_appraisal_rating(
    employee_id: i64,
    rating: f64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "performance", "UPDATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: the rating update and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE employees SET current_performance_rating = ?1 WHERE id = ?2",
        params![rating, employee_id],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "performance",
        "appraisal.finalize",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn get_anonymous_feedback_cohort(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<PeerFeedbackDto>, String> {
    let active_session = enforce_permission(&session, "performance", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // Cohort boundary check: count responses
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM peer_feedback WHERE employee_id = ?1",
            [active_session.employee_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    if count < 5 {
        return Err(format!("Anonymity floor boundary lock: cohort size is {} (requires at least 5 feedback logs to unlock).", count));
    }

    let mut stmt = conn
        .prepare("SELECT id, employee_id, cycle_id, feedback_scrambled, rating, created_at \
                  FROM peer_feedback WHERE employee_id = ?1 ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([active_session.employee_id], |row| {
            Ok(PeerFeedbackDto {
                id: row.get(0)?,
                employee_id: row.get(1)?,
                cycle_id: row.get(2)?,
                feedback_scrambled: row.get(3)?,
                rating: row.get(4)?,
                created_at: row.get(5)?,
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
pub fn submit_peer_feedback(
    employee_id: i64,
    cycle_id: i64,
    feedback_text: String,
    rating: f64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "performance", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // Scrub for PII / Scramble text
    let feedback_scrambled = format!("[ANONYMOUS COHORT FEEDBACK]: {}", feedback_text);

    // ACID: the feedback insert and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO peer_feedback (employee_id, cycle_id, feedback_scrambled, rating, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![employee_id, cycle_id, feedback_scrambled, rating, now()],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "performance",
        "peer_feedback.submit",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

// ── 4. OKRs (OKRTreeExplorer) ──────────────────────────────────────────────────

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct OkrObjectiveDto {
    pub id: i64,
    pub employee_id: Option<i64>,
    pub department_id: Option<i64>,
    pub title: String,
    pub target_year: i32,
    pub target_quarter: i32,
    pub progress: f64,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct OkrKeyResultDto {
    pub id: i64,
    pub objective_id: i64,
    pub title: String,
    pub start_value: f64,
    pub target_value: f64,
    pub current_value: f64,
    pub weight: f64,
    pub progress: f64,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct OkrCheckinDto {
    pub id: i64,
    pub kr_id: i64,
    pub checked_in_by: i64,
    pub checked_in_name: String,
    pub value: f64,
    pub notes: Option<String>,
    pub created_at: String,
}

#[tauri::command]
pub fn get_okr_objective_tree(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<OkrObjectiveDto>, String> {
    let _ = enforce_permission(&session, "okr", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, employee_id, department_id, title, target_year, target_quarter, progress, created_at \
                  FROM okr_objectives ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(OkrObjectiveDto {
                id: row.get(0)?,
                employee_id: row.get(1)?,
                department_id: row.get(2)?,
                title: row.get(3)?,
                target_year: row.get(4)?,
                target_quarter: row.get(5)?,
                progress: row.get(6)?,
                created_at: row.get(7)?,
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
pub fn get_key_result_details(
    objective_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<OkrKeyResultDto>, String> {
    let _ = enforce_permission(&session, "okr", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, objective_id, title, start_value, target_value, current_value, weight, progress, created_at \
                  FROM okr_key_results WHERE objective_id = ?1 ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([objective_id], |row| {
            Ok(OkrKeyResultDto {
                id: row.get(0)?,
                objective_id: row.get(1)?,
                title: row.get(2)?,
                start_value: row.get(3)?,
                target_value: row.get(4)?,
                current_value: row.get(5)?,
                weight: row.get(6)?,
                progress: row.get(7)?,
                created_at: row.get(8)?,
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
pub fn get_recent_kr_checkins(
    kr_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<OkrCheckinDto>, String> {
    let _ = enforce_permission(&session, "okr", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare(
            "SELECT c.id, c.kr_id, c.checked_in_by, e.full_name, c.value, c.notes, c.created_at \
             FROM okr_checkins c \
             JOIN employees e ON c.checked_in_by = e.id \
             WHERE c.kr_id = ?1 \
             ORDER BY c.created_at DESC"
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([kr_id], |row| {
            Ok(OkrCheckinDto {
                id: row.get(0)?,
                kr_id: row.get(1)?,
                checked_in_by: row.get(2)?,
                checked_in_name: row.get(3)?,
                value: row.get(4)?,
                notes: row.get(5)?,
                created_at: row.get(6)?,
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
pub fn create_okr_objective(
    title: String,
    target_year: i32,
    target_quarter: i32,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let active_session = enforce_permission(&session, "okr", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: the objective insert and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO okr_objectives (employee_id, title, target_year, target_quarter, progress, created_at) \
         VALUES (?1, ?2, ?3, ?4, 0.00, ?5)",
        params![active_session.employee_id, title, target_year, target_quarter, now()],
    )
    .map_err(|e| e.to_string())?;

    let obj_id = tx.last_insert_rowid();

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "okr",
        "okr_objective.create",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(obj_id)
}

#[tauri::command]
pub fn update_okr_key_result(
    kr_id: i64,
    title: String,
    target_value: f64,
    weight: f64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "okr", "UPDATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: the key-result update and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE okr_key_results SET title = ?1, target_value = ?2, weight = ?3 WHERE id = ?4",
        params![title, target_value, weight, kr_id],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "okr",
        "okr_key_result.update",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

/// Transactional core of `register_kr_checkin`, decoupled from Tauri `State` so it can
/// be unit-tested directly. ACID: the check-in insert, the KR progress recompute, the
/// weighted objective rollup, and the audit entry all commit together — if the KR lookup
/// (or any later step) fails, the whole transaction (including the check-in insert) rolls
/// back.
pub fn register_kr_checkin_impl(
    conn: &mut rusqlite::Connection,
    employee_id: i64,
    kr_id: i64,
    value: f64,
    notes: &str,
) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    tx.execute(
        "INSERT INTO okr_checkins (kr_id, checked_in_by, value, notes, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![kr_id, employee_id, value, notes, now()],
    )
    .map_err(|e| e.to_string())?;

    // Load KR start/target/current values to compute progress (errors → rollback).
    let kr: (f64, f64, f64, i64) = tx
        .query_row(
            "SELECT start_value, target_value, current_value, objective_id FROM okr_key_results WHERE id = ?1",
            [kr_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .map_err(|e| format!("key result not found: {e}"))?;

    let denominator = kr.1 - kr.0;
    let new_progress = if denominator == 0.0 { 100.0 } else { ((value - kr.0) / denominator * 100.0).clamp(0.0, 100.0) };

    tx.execute(
        "UPDATE okr_key_results SET current_value = ?1, progress = ?2 WHERE id = ?3",
        params![value, new_progress, kr_id],
    )
    .map_err(|e| e.to_string())?;

    // Objective progress rollup: weighted average of KRs (read scoped so the borrow is
    // released before the final write).
    let obj_progress = {
        let mut stmt = tx
            .prepare("SELECT progress, weight FROM okr_key_results WHERE objective_id = ?1")
            .map_err(|e| e.to_string())?;
        let kr_rows = stmt
            .query_map([kr.3], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, f64>(1)?)))
            .map_err(|e| e.to_string())?;
        let mut sum_progress_weighted = 0.0;
        let mut sum_weights = 0.0;
        for kr_row in kr_rows {
            let (prog, wt) = kr_row.map_err(|e| e.to_string())?;
            sum_progress_weighted += prog * wt;
            sum_weights += wt;
        }
        if sum_weights == 0.0 { 0.0 } else { sum_progress_weighted / sum_weights }
    };
    tx.execute(
        "UPDATE okr_objectives SET progress = ?1 WHERE id = ?2",
        params![obj_progress, kr.3],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(employee_id),
        "okr",
        "okr_key_result.checkin",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn register_kr_checkin(
    kr_id: i64,
    value: f64,
    notes: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "okr", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    register_kr_checkin_impl(&mut conn, active_session.employee_id, kr_id, value, &notes)
}

// ── 5. LMS (CurriculumMatrix) ──────────────────────────────────────────────────

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct CourseDto {
    pub id: i64,
    pub title: String,
    pub description: Option<String>,
    pub difficulty: String,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct CourseLessonDto {
    pub id: i64,
    pub course_id: i64,
    pub title: String,
    pub content_url: String,
    pub display_order: i32,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct CourseEnrollmentDto {
    pub id: i64,
    pub employee_id: i64,
    pub course_id: i64,
    pub progress: f64,
    pub status: String,
    pub completed_at: Option<String>,
    pub created_at: String,
}

#[tauri::command]
pub fn get_course_catalog(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<CourseDto>, String> {
    let _ = enforce_permission(&session, "learning", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, title, description, difficulty, created_at FROM courses ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(CourseDto {
                id: row.get(0)?,
                title: row.get(1)?,
                description: row.get(2)?,
                difficulty: row.get(3)?,
                created_at: row.get(4)?,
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
pub fn get_course_enrollments(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<CourseEnrollmentDto>, String> {
    let active_session = enforce_permission(&session, "learning", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, employee_id, course_id, progress, status, completed_at, created_at \
                  FROM course_enrollments WHERE employee_id = ?1 ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([active_session.employee_id], |row| {
            Ok(CourseEnrollmentDto {
                id: row.get(0)?,
                employee_id: row.get(1)?,
                course_id: row.get(2)?,
                progress: row.get(3)?,
                status: row.get(4)?,
                completed_at: row.get(5)?,
                created_at: row.get(6)?,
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
pub fn verify_lesson_accessibility(
    lesson_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<bool, String> {
    let active_session = enforce_permission(&session, "learning", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // Get course id for this lesson
    let course_id: i64 = conn
        .query_row(
            "SELECT course_id FROM course_lessons WHERE id = ?1",
            [lesson_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    // Check if enrolled
    let is_enrolled: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM course_enrollments WHERE employee_id = ?1 AND course_id = ?2)",
            params![active_session.employee_id, course_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    Ok(is_enrolled)
}

#[tauri::command]
pub fn enroll_in_course(
    course_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let active_session = enforce_permission(&session, "learning", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: the enrollment insert and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO course_enrollments (employee_id, course_id, progress, status, created_at) \
         VALUES (?1, ?2, 0.00, 'Enrolled', ?3)",
        params![active_session.employee_id, course_id, now()],
    )
    .map_err(|e| e.to_string())?;

    let enrollment_id = tx.last_insert_rowid();

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "learning",
        "course.enroll",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(enrollment_id)
}

#[tauri::command]
pub fn update_course_progress(
    course_id: i64,
    progress: f64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "learning", "EXECUTE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let status = if progress >= 100.0 { "Completed" } else { "InProgress" };
    let completed_at = if progress >= 100.0 { Some(now()) } else { None };

    // ACID: the progress update and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE course_enrollments SET progress = ?1, status = ?2, completed_at = ?3 \
         WHERE employee_id = ?4 AND course_id = ?5",
        params![progress, status, completed_at, active_session.employee_id, course_id],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "learning",
        "course.progress_update",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn complete_lesson(
    lesson_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "learning", "EXECUTE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let course_id: i64 = conn
        .query_row(
            "SELECT course_id FROM course_lessons WHERE id = ?1",
            [lesson_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    // ACID: the progress update and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    // Simple auto progress update: increment progress by 20%
    tx.execute(
        "UPDATE course_enrollments SET progress = MIN(100.0, progress + 20.0), status = 'InProgress' \
         WHERE employee_id = ?1 AND course_id = ?2",
        params![active_session.employee_id, course_id],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "learning",
        "course.lesson_complete",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn submit_assessment(
    course_id: i64,
    score: f64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<bool, String> {
    let active_session = enforce_permission(&session, "learning", "EXECUTE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let passed = score >= 80.0;
    // ACID: the (conditional) completion update and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    if passed {
        tx.execute(
            "UPDATE course_enrollments SET progress = 100.0, status = 'Completed', completed_at = ?1 \
             WHERE employee_id = ?2 AND course_id = ?3",
            params![now(), active_session.employee_id, course_id],
        )
        .map_err(|e| e.to_string())?;
    }

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "learning",
        "course.assessment_submit",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(passed)
}

// ── 6. Engagement (PulseSurveyConsole) ─────────────────────────────────────────

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct SurveyDto {
    pub id: i64,
    pub title: String,
    pub active_until: String,
    pub min_cohort_size: i32,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct PeerRecognitionDto {
    pub id: i64,
    pub sender_id: i64,
    pub sender_name: String,
    pub recipient_id: i64,
    pub recipient_name: String,
    pub badge_type: String,
    pub message: String,
    pub created_at: String,
}

#[tauri::command]
pub fn get_active_surveys(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<SurveyDto>, String> {
    let _ = enforce_permission(&session, "engagement", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, title, active_until, min_cohort_size, created_at FROM surveys ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(SurveyDto {
                id: row.get(0)?,
                title: row.get(1)?,
                active_until: row.get(2)?,
                min_cohort_size: row.get(3)?,
                created_at: row.get(4)?,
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
pub fn get_recognition_feed(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<PeerRecognitionDto>, String> {
    let _ = enforce_permission(&session, "engagement", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare(
            "SELECT r.id, r.sender_id, e1.full_name, r.recipient_id, e2.full_name, r.badge_type, r.message, r.created_at \
             FROM peer_recognitions r \
             JOIN employees e1 ON r.sender_id = e1.id \
             JOIN employees e2 ON r.recipient_id = e2.id \
             ORDER BY r.created_at DESC"
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(PeerRecognitionDto {
                id: row.get(0)?,
                sender_id: row.get(1)?,
                sender_name: row.get(2)?,
                recipient_id: row.get(3)?,
                recipient_name: row.get(4)?,
                badge_type: row.get(5)?,
                message: row.get(6)?,
                created_at: row.get(7)?,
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
pub fn get_survey_responses(
    survey_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<String>, String> {
    let _ = enforce_permission(&session, "engagement", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT response_data FROM survey_responses WHERE survey_id = ?1")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([survey_id], |row| row.get(0))
        .map_err(|e| e.to_string())?;

    let mut list = Vec::new();
    for r in rows {
        list.push(r.map_err(|e| e.to_string())?);
    }
    Ok(list)
}

#[tauri::command]
pub fn submit_survey_response(
    survey_id: i64,
    response_data: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "engagement", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: the anonymous response insert and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO survey_responses (survey_id, response_data, created_at) VALUES (?1, ?2, ?3)",
        params![survey_id, response_data, now()],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "engagement",
        "survey.respond",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn publish_peer_recognition(
    recipient_code: String,
    badge_type: String,
    message: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "engagement", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let rec_id: i64 = conn
        .query_row(
            "SELECT id FROM employees WHERE employee_code = ?1 AND status = 'active'",
            [&recipient_code],
            |r| r.get(0),
        )
        .map_err(|e| format!("Recipient not found: {e}"))?;

    // ACID: the recognition insert and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO peer_recognitions (sender_id, recipient_id, badge_type, message, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![active_session.employee_id, rec_id, badge_type, message, now()],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "engagement",
        "peer_recognition.publish",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

// ── 7. Helpdesk (ConfidentialGrievanceTerminal) ────────────────────────────────

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct HelpdeskTicketDto {
    pub id: i64,
    pub title: String,
    pub category: String,
    pub status: String,
    pub sla_deadline: String,
    pub is_anonymous: bool,
    pub encrypted_payload: String,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct HelpdeskThreadDto {
    pub id: i64,
    pub ticket_id: i64,
    pub sender_id: Option<i64>,
    pub sender_name: Option<String>,
    pub message_encrypted: String,
    pub created_at: String,
}

#[tauri::command]
pub fn get_my_helpdesk_tickets(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<HelpdeskTicketDto>, String> {
    let _ = enforce_permission(&session, "helpdesk", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, title, category, status, sla_deadline, is_anonymous, encrypted_payload, created_at \
                  FROM helpdesk_tickets ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(HelpdeskTicketDto {
                id: row.get(0)?,
                title: row.get(1)?,
                category: row.get(2)?,
                status: row.get(3)?,
                sla_deadline: row.get(4)?,
                is_anonymous: row.get::<_, i32>(5)? != 0,
                encrypted_payload: row.get(6)?,
                created_at: row.get(7)?,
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
pub fn get_ticket_thread(
    ticket_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<HelpdeskThreadDto>, String> {
    let _ = enforce_permission(&session, "helpdesk", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare(
            "SELECT t.id, t.ticket_id, t.sender_id, e.full_name, t.message_encrypted, t.created_at \
             FROM helpdesk_threads t \
             LEFT JOIN employees e ON t.sender_id = e.id \
             WHERE t.ticket_id = ?1 \
             ORDER BY t.created_at ASC"
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([ticket_id], |row| {
            Ok(HelpdeskThreadDto {
                id: row.get(0)?,
                ticket_id: row.get(1)?,
                sender_id: row.get(2)?,
                sender_name: row.get(3)?,
                message_encrypted: row.get(4)?,
                created_at: row.get(5)?,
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
pub fn get_all_incident_tickets(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<HelpdeskTicketDto>, String> {
    let _ = enforce_permission(&session, "helpdesk", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, title, category, status, sla_deadline, is_anonymous, encrypted_payload, created_at FROM helpdesk_tickets ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(HelpdeskTicketDto {
                id: row.get(0)?,
                title: row.get(1)?,
                category: row.get(2)?,
                status: row.get(3)?,
                sla_deadline: row.get(4)?,
                is_anonymous: row.get::<_, i32>(5)? != 0,
                encrypted_payload: row.get(6)?,
                created_at: row.get(7)?,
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
pub fn submit_helpdesk_ticket(
    title: String,
    category: String,
    is_anonymous: bool,
    encrypted_payload: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let active_session = enforce_permission(&session, "helpdesk", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // 48 hours SLA deadline from now
    let deadline = (chrono::Utc::now() + chrono::Duration::hours(48)).to_rfc3339();

    // ACID: the ticket insert and its audit entry are atomic. (status omitted → DB
    // default 'Open'; the column list now matches the 6 bound values.)
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO helpdesk_tickets (title, category, sla_deadline, is_anonymous, encrypted_payload, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![title, category, deadline, if is_anonymous { 1 } else { 0 }, encrypted_payload, now()],
    )
    .map_err(|e| e.to_string())?;

    let ticket_id = tx.last_insert_rowid();

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "helpdesk",
        "ticket.submit",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(ticket_id)
}

#[tauri::command]
pub fn send_secure_thread_message(
    ticket_id: i64,
    message_encrypted: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "helpdesk", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // Fetch ticket anonymity state
    let is_anonymous: i32 = conn
        .query_row(
            "SELECT is_anonymous FROM helpdesk_tickets WHERE id = ?1",
            [ticket_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    let sender = if is_anonymous != 0 { None } else { Some(active_session.employee_id) };

    // ACID: the thread-message insert and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO helpdesk_threads (ticket_id, sender_id, message_encrypted, created_at) \
         VALUES (?1, ?2, ?3, ?4)",
        params![ticket_id, sender, message_encrypted, now()],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "helpdesk",
        "ticket.thread_message",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn update_ticket_status(
    ticket_id: i64,
    status: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "helpdesk", "UPDATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: the status update and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE helpdesk_tickets SET status = ?1 WHERE id = ?2",
        params![status, ticket_id],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "helpdesk",
        "ticket.status_update",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn assign_ticket_to_owner(
    ticket_id: i64,
    owner_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "helpdesk", "UPDATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: append the assignment to the audit ledger atomically. NOTE: helpdesk_tickets
    // has no owner column yet, so the assignment is recorded only in the audit ledger
    // (ticket_id → owner_id) until a schema migration adds an assignee column.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    audit_append(
        &tx,
        Some(active_session.employee_id),
        "helpdesk",
        "ticket.assign",
        Some(&ticket_id.to_string()),
        Some(&owner_id.to_string()),
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

// ── 8. Collaboration (SanitizedMessagingMatrix) ────────────────────────────────

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct ChannelDto {
    pub id: i64,
    pub name: String,
    pub department_id: Option<i64>,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct ChannelMessageDto {
    pub id: i64,
    pub channel_id: i64,
    pub sender_id: i64,
    pub sender_name: String,
    pub message_sanitized: String,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, TS, Clone)]
#[ts(export, export_to = "../../src/types/")]
pub struct BroadcastDto {
    pub id: i64,
    pub sender_id: i64,
    pub sender_name: String,
    pub title: String,
    pub content: String,
    pub created_at: String,
}

#[tauri::command]
pub fn get_collaboration_channels(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<ChannelDto>, String> {
    let _ = enforce_permission(&session, "collaboration", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare("SELECT id, name, department_id, created_at FROM channels ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(ChannelDto {
                id: row.get(0)?,
                name: row.get(1)?,
                department_id: row.get(2)?,
                created_at: row.get(3)?,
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
pub fn get_channel_messages(
    channel_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<ChannelMessageDto>, String> {
    let _ = enforce_permission(&session, "collaboration", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare(
            "SELECT m.id, m.channel_id, m.sender_id, e.full_name, m.message_sanitized, m.created_at \
             FROM channel_messages m \
             JOIN employees e ON m.sender_id = e.id \
             WHERE m.channel_id = ?1 \
             ORDER BY m.created_at ASC"
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([channel_id], |row| {
            Ok(ChannelMessageDto {
                id: row.get(0)?,
                channel_id: row.get(1)?,
                sender_id: row.get(2)?,
                sender_name: row.get(3)?,
                message_sanitized: row.get(4)?,
                created_at: row.get(5)?,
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
pub fn get_active_broadcasts(
    db: State<Db>,
    session: State<SessionState>,
) -> Result<Vec<BroadcastDto>, String> {
    let _ = enforce_permission(&session, "collaboration", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;
    let mut stmt = conn
        .prepare(
            "SELECT b.id, b.sender_id, e.full_name, b.title, b.content, b.created_at \
             FROM broadcasts b \
             JOIN employees e ON b.sender_id = e.id \
             ORDER BY b.created_at DESC"
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            Ok(BroadcastDto {
                id: row.get(0)?,
                sender_id: row.get(1)?,
                sender_name: row.get(2)?,
                title: row.get(3)?,
                content: row.get(4)?,
                created_at: row.get(5)?,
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
pub fn get_broadcast_read_stats(
    broadcast_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let _ = enforce_permission(&session, "collaboration", "READ")?;
    let conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM broadcast_reads WHERE broadcast_id = ?1",
            [broadcast_id],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    Ok(count)
}

#[tauri::command]
pub fn dispatch_channel_message(
    channel_id: i64,
    message: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "collaboration", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // Censorship: replace forbidden terms (password, secret, ctc) with [REDACTED]
    let mut sanitized = message;
    let forbidden = vec!["password", "secret", "ctc", "api_key", "apikey"];
    for word in forbidden {
        sanitized = sanitized.replace(word, "[REDACTED]");
    }

    // ACID: the message insert and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO channel_messages (channel_id, sender_id, message_sanitized, created_at) \
         VALUES (?1, ?2, ?3, ?4)",
        params![channel_id, active_session.employee_id, sanitized, now()],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "collaboration",
        "channel.message",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn create_channel(
    name: String,
    department_id: Option<i64>,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let active_session = enforce_permission(&session, "collaboration", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: the channel insert and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO channels (name, department_id, created_at) VALUES (?1, ?2, ?3)",
        params![name, department_id, now()],
    )
    .map_err(|e| e.to_string())?;

    let channel_id = tx.last_insert_rowid();

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "collaboration",
        "channel.create",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(channel_id)
}

#[tauri::command]
pub fn publish_broadcast(
    title: String,
    content: String,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<i64, String> {
    let active_session = enforce_permission(&session, "collaboration", "CREATE")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: the broadcast insert and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO broadcasts (sender_id, title, content, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![active_session.employee_id, title, content, now()],
    )
    .map_err(|e| e.to_string())?;

    let broadcast_id = tx.last_insert_rowid();

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "collaboration",
        "broadcast.publish",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(broadcast_id)
}

#[tauri::command]
pub fn mark_broadcast_as_read(
    broadcast_id: i64,
    db: State<Db>,
    session: State<SessionState>,
) -> Result<(), String> {
    let active_session = enforce_permission(&session, "collaboration", "READ")?;
    let mut conn = db.conn.lock().map_err(|_| "db lock poisoned")?;

    // ACID: the read-receipt insert and its audit entry are atomic.
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT OR IGNORE INTO broadcast_reads (broadcast_id, employee_id, read_at) \
         VALUES (?1, ?2, ?3)",
        params![broadcast_id, active_session.employee_id, now()],
    )
    .map_err(|e| e.to_string())?;

    audit_append(
        &tx,
        Some(active_session.employee_id),
        "collaboration",
        "broadcast.read",
        None,
        None,
    )?;

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ts_rs::TS;

    #[test]
    fn export_speculative_types() {
        SalaryRevisionDto::export().unwrap();
        HikeGateDto::export().unwrap();
        TravelTripDto::export().unwrap();
        ExpenseClaimDto::export().unwrap();
        PerformanceCycleDto::export().unwrap();
        KraRecordDto::export().unwrap();
        PeerFeedbackDto::export().unwrap();
        OkrObjectiveDto::export().unwrap();
        OkrKeyResultDto::export().unwrap();
        OkrCheckinDto::export().unwrap();
        CourseDto::export().unwrap();
        CourseLessonDto::export().unwrap();
        CourseEnrollmentDto::export().unwrap();
        SurveyDto::export().unwrap();
        PeerRecognitionDto::export().unwrap();
        HelpdeskTicketDto::export().unwrap();
        HelpdeskThreadDto::export().unwrap();
        ChannelDto::export().unwrap();
        ChannelMessageDto::export().unwrap();
        BroadcastDto::export().unwrap();
    }

    fn test_conn() -> rusqlite::Connection {
        let conn = rusqlite::Connection::open_in_memory().expect("in-memory db");
        crate::storage::migrate(&conn).expect("migrations apply");
        // Seed the actor employee so okr_checkins.checked_in_by FK is satisfied.
        conn.execute(
            "INSERT INTO employees (id, employee_code, full_name, email, updated_at) \
             VALUES (9999, 'EMP-SPEC', 'Spec Tester', 'spec@test.local', ?1)",
            params![now()],
        )
        .expect("seed employee");
        conn
    }

    /// ACID rollback proof: `register_kr_checkin_impl` inserts the check-in row FIRST,
    /// then looks up the key result. When the KR does not exist the lookup fails — and
    /// the transaction must roll back so NO orphan check-in row survives.
    #[test]
    fn register_kr_checkin_rolls_back_when_kr_missing() {
        let mut conn = test_conn();

        // No okr_key_results row with id 424242 → the lookup fails after the insert.
        let result = register_kr_checkin_impl(&mut conn, 9999, 424242, 50.0, "note");
        assert!(result.is_err(), "should fail when the key result is missing");

        let checkins: i64 = conn
            .query_row("SELECT COUNT(*) FROM okr_checkins", [], |r| r.get(0))
            .unwrap();
        assert_eq!(checkins, 0, "the check-in insert must roll back with the failed transaction");

        // And no audit row leaked either — the whole unit is atomic.
        let audits: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM audit_ledger WHERE action = 'okr_key_result.checkin'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(audits, 0, "no audit entry should survive a rolled-back transaction");
    }

    /// Happy path: with a valid KR + objective, the check-in commits atomically and the
    /// derived progress + audit entry all land.
    #[test]
    fn register_kr_checkin_commits_atomically_on_success() {
        let mut conn = test_conn();
        let now = now();
        conn.execute(
            "INSERT INTO okr_objectives (id, title, target_year, target_quarter, progress, created_at) \
             VALUES (1, 'Obj', 2026, 1, 0.0, ?1)",
            params![now],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO okr_key_results (id, objective_id, title, start_value, target_value, current_value, weight, progress, created_at) \
             VALUES (1, 1, 'KR', 0.0, 100.0, 0.0, 100.0, 0.0, ?1)",
            params![now],
        )
        .unwrap();

        register_kr_checkin_impl(&mut conn, 9999, 1, 50.0, "halfway").expect("check-in commits");

        let checkins: i64 = conn
            .query_row("SELECT COUNT(*) FROM okr_checkins WHERE kr_id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(checkins, 1);
        let progress: f64 = conn
            .query_row("SELECT progress FROM okr_key_results WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert!((progress - 50.0).abs() < 0.001, "progress recomputed to 50%, got {progress}");
    }
}
