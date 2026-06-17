//! G5 Authorization and RBAC/IDOR Gate.
//! Validates permissions using EssAccess and AttendanceClearance bitmasks, and prevents IDOR attacks.

use crate::middleware::{RequestCtx, Verdict, Gate};
use crate::auth::EssAccess;

pub struct AuthzGate;

impl Gate for AuthzGate {
    fn name(&self) -> &'static str {
        "G5:authz"
    }

    fn inspect(&self, ctx: &mut RequestCtx<'_>) -> Verdict {
        let session = match &ctx.session {
            Some(s) => s,
            None => {
                // If it's login_local, we don't have a session yet. That's allowed.
                if ctx.command == "login_local" || ctx.command == "test" {
                    return Verdict::Allow;
                }
                return Verdict::Block("Blocked (G5): No active session".to_string());
            }
        };

        match ctx.command {
            "get_my_profile" => {
                if !session.clearance.contains(EssAccess::READ_PROFILE) {
                    return Verdict::Block("Blocked (G5): Requires READ_PROFILE".to_string());
                }
            }
            "apply_profile_self_service_update" => {
                if !session.clearance.contains(EssAccess::WRITE_PERSONAL) {
                    return Verdict::Block("Blocked (G5): Requires WRITE_PERSONAL".to_string());
                }

                let has_bank_token = ctx.fields.iter().any(|f| f.name == "bank_token");
                if has_bank_token && !session.clearance.contains(EssAccess::WRITE_FINANCIAL) {
                    return Verdict::Block("Blocked (G5): Requires WRITE_FINANCIAL".to_string());
                }

                // IDOR check: Enforce that the user is modifying their own record
                if let Some(target_employee_id) = ctx.fields.iter().find(|f| f.name == "employee_id") {
                    let parsed_id = target_employee_id.value.parse::<i64>().unwrap_or(-1);
                    if parsed_id != session.employee_id && !session.clearance.contains(EssAccess::MANAGER_REVIEW) {
                        return Verdict::Block("Blocked (G5): IDOR attempt detected (cannot modify another user's profile)".to_string());
                    }
                }
            }
            "punch" | "get_attendance_state" | "sync_punch_queue" => {
                if !session.attendance.contains(crate::auth::AttendanceClearance::CAN_PUNCH) {
                    return Verdict::Block("Blocked (G5): Requires CAN_PUNCH".to_string());
                }
            }
            _ => {}
        }

        Verdict::Allow
    }
}
