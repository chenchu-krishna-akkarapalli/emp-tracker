//! Bitwise RBAC core (PLAYBOOK_RBAC_SECURITY + PLAYBOOK_CORE_HR bitmask space).
//! The session lives here, in native memory — never in webview storage.

use bitflags::bitflags;
use std::sync::Mutex;

bitflags! {
    /// ESS access-control space per PLAYBOOK_CORE_HR. The TS mirror lives in
    /// src/modules/rbac/bits.ts — keep both in sync (specta migration: P1).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct EssAccess: u32 {
        const READ_PROFILE    = 0b0000_0001;
        const WRITE_PERSONAL  = 0b0000_0010;
        const WRITE_FINANCIAL = 0b0000_0100;
        const MANAGER_REVIEW  = 0b0000_1000;
    }
}

bitflags! {
    /// Attendance permission space per PLAYBOOK_TIME_ATTENDANCE. BYPASS_GEOFENCE
    /// is reserved: geofencing (playbook Task 1) is deferred to the mobile phase,
    /// so no desktop gate consumes it yet.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct AttendanceClearance: u32 {
        const CAN_PUNCH       = 0b0001;
        const BYPASS_GEOFENCE = 0b0010;
        const ADJUST_TIMELOGS = 0b0100;
        const OVERRIDE_SHIFTS = 0b1000;
    }
}

bitflags! {
    /// Leave clearance space per PLAYBOOK_LEAVE_MANAGEMENT.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct LeaveClearance: u32 {
        const VIEW_BALANCES     = 0b0001;
        const SUBMIT_REQUEST    = 0b0010;
        const EXECUTE_APPROVALS = 0b0100;
        const ADMIN_OVERRIDE     = 0b1000;
    }
}

bitflags! {
    /// Shift clearance space per PLAYBOOK_SHIFT_MANAGEMENT.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ShiftClearance: u32 {
        const VIEW_ROSTER       = 0b0001;
        const MODIFY_SCHEDULE   = 0b0010;
        const OVERRIDE_CONFLICT = 0b0100;
        const DEFINE_PATTERNS   = 0b1000;
    }
}

bitflags! {
    /// Timesheet clearance space per PLAYBOOK_TIMESHEETS_TRACKING.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TimesheetClearance: u32 {
        const LOG_HOURS          = 0b0001;
        const MANAGE_PROJECTS     = 0b0010;
        const APPROVE_TIMESHEET   = 0b0100;
        const EXPORT_FINANCIALS   = 0b1000;
    }
}

bitflags! {
    /// Payroll clearance space per PLAYBOOK_PAYROLL_MANAGEMENT.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PayrollClearance: u32 {
        const VIEW_PAYSLIPS   = 0b0001;
        const DECLARE_TAX     = 0b0010;
        const EXECUTE_PAY_RUN = 0b0100;
        const REVIZE_CONFIG   = 0b1000;
    }
}

#[derive(Debug, Clone)]
pub struct Session {
    pub session_id: String,
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub role_id: Option<i64>,
    pub department_id: Option<i64>,
    pub branch_id: Option<i64>,
    pub permissions: Vec<String>,
    pub clearance: EssAccess,
    pub attendance: AttendanceClearance,
    pub leave_clearance: LeaveClearance,
    pub shift_clearance: ShiftClearance,
    pub timesheet_clearance: TimesheetClearance,
    pub payroll_clearance: PayrollClearance,
}

#[derive(Default)]
pub struct SessionState(pub Mutex<Option<Session>>);

/// AEGIS G5 — dynamic permission validation check.
pub fn enforce_permission(
    state: &SessionState,
    component_slug: &str,
    action: &str,
) -> Result<Session, String> {
    let guard = state
        .0
        .lock()
        .map_err(|_| "security fault: session state poisoned".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "Access denied: no active session".to_string())?;

    let required = format!("{}:{}", component_slug, action);
    if session.permissions.iter().any(|p| p == &required) {
        Ok(session.clone())
    } else {
        Err(format!("Access denied: requires {}", required))
    }
}

/// AEGIS G5 — every command calls this before touching business logic.
/// Deny-by-default: no session or missing bits is a uniform denial.
pub fn enforce_rbac(state: &SessionState, required: EssAccess) -> Result<Session, String> {
    let guard = state
        .0
        .lock()
        .map_err(|_| "security fault: session state poisoned".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "Access denied: no active session".to_string())?;
    if !session.clearance.contains(required) {
        return Err(format!(
            "Access denied: requires {:?}",
            required.difference(session.clearance)
        ));
    }
    Ok(session.clone())
}

/// AEGIS G5, attendance bitmask space — mirrors `enforce_rbac` exactly:
/// deny-by-default, uniform denial strings, no partial grants.
pub fn enforce_attendance(
    state: &SessionState,
    required: AttendanceClearance,
) -> Result<Session, String> {
    let guard = state
        .0
        .lock()
        .map_err(|_| "security fault: session state poisoned".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "Access denied: no active session".to_string())?;
    if !session.attendance.contains(required) {
        return Err(format!(
            "Access denied: requires {:?}",
            required.difference(session.attendance)
        ));
    }
    Ok(session.clone())
}

/// AEGIS G5, leave bitmask space.
pub fn enforce_leave(
    state: &SessionState,
    required: LeaveClearance,
) -> Result<Session, String> {
    let guard = state
        .0
        .lock()
        .map_err(|_| "security fault: session state poisoned".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "Access denied: no active session".to_string())?;
    if !session.leave_clearance.contains(required) {
        return Err(format!(
            "Access denied: requires {:?}",
            required.difference(session.leave_clearance)
        ));
    }
    Ok(session.clone())
}

/// AEGIS G5, shift bitmask space.
pub fn enforce_shifts(
    state: &SessionState,
    required: ShiftClearance,
) -> Result<Session, String> {
    let guard = state
        .0
        .lock()
        .map_err(|_| "security fault: session state poisoned".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "Access denied: no active session".to_string())?;
    if !session.shift_clearance.contains(required) {
        return Err(format!(
            "Access denied: requires {:?}",
            required.difference(session.shift_clearance)
        ));
    }
    Ok(session.clone())
}

/// AEGIS G5, timesheet bitmask space.
pub fn enforce_timesheets(
    state: &SessionState,
    required: TimesheetClearance,
) -> Result<Session, String> {
    let guard = state
        .0
        .lock()
        .map_err(|_| "security fault: session state poisoned".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "Access denied: no active session".to_string())?;
    if !session.timesheet_clearance.contains(required) {
        return Err(format!(
            "Access denied: requires {:?}",
            required.difference(session.timesheet_clearance)
        ));
    }
    Ok(session.clone())
}

/// AEGIS G5, payroll bitmask space.
pub fn enforce_payroll(
    state: &SessionState,
    required: PayrollClearance,
) -> Result<Session, String> {
    let guard = state
        .0
        .lock()
        .map_err(|_| "security fault: session state poisoned".to_string())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "Access denied: no active session".to_string())?;
    if !session.payroll_clearance.contains(required) {
        return Err(format!(
            "Access denied: requires {:?}",
            required.difference(session.payroll_clearance)
        ));
    }
    Ok(session.clone())
}
