/**
 * Mirror of `src-tauri/src/auth.rs` EssAccess — keep both in sync.
 * (tauri-specta/generated enum migration is firewall rollout phase P1.)
 */
export const ESS = {
  READ_PROFILE: 0b0001,
  WRITE_PERSONAL: 0b0010,
  WRITE_FINANCIAL: 0b0100,
  MANAGER_REVIEW: 0b1000,
} as const;

export const ATTENDANCE = {
  CAN_PUNCH:       0b0001,
  BYPASS_GEOFENCE: 0b0010,
  ADJUST_TIMELOGS: 0b0100,
  OVERRIDE_SHIFTS: 0b1000,
} as const;

export const LEAVE = {
  VIEW_BALANCES: 0b0001,
  SUBMIT_REQUEST: 0b0010,
  EXECUTE_APPROVALS: 0b0100,
  ADMIN_OVERRIDE: 0b1000,
} as const;

export const SHIFT = {
  VIEW_ROSTER: 0b0001,
  MODIFY_SCHEDULE: 0b0010,
  OVERRIDE_CONFLICT: 0b0100,
  DEFINE_PATTERNS: 0b1000,
} as const;

export const TIMESHEET = {
  LOG_HOURS: 0b0001,
  MANAGE_PROJECTS: 0b0010,
  APPROVE_TIMESHEET: 0b0100,
  EXPORT_FINANCIALS: 0b1000,
} as const;

export const PAYROLL = {
  VIEW_PAYSLIPS:   0b0001,
  DECLARE_TAX:     0b0010,
  EXECUTE_PAY_RUN: 0b0100,
  REVIZE_CONFIG:   0b1000,
} as const;

export const hasBits = (clearance: number, bits: number): boolean =>
  (clearance & bits) === bits;

