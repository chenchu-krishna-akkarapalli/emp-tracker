//! AEGIS firewall pipeline — the component-based middleware from
//! `.source_playbook/Middleware/plan.md` §5. Gates are composable components;
//! each command declares its envelope as a `RequestCtx` of typed fields and the
//! pipeline runs the gates in order, canonicalizing values in place:
//!
//!   G1 `IdentityGate`  — session validation, workstation binding, velocity locking
//!   G2 `EnvelopeGate`  — per-field length caps (oversize ⇒ Block)
//!   G3 `SanitizeGate`  — control-char strip + per-kind charset/pattern policy
//!   G4 `InjectGate`    — path traversal jailing, SQL/Shell execution screening
//!   G5 `AuthzGate`     — RBAC/IDOR clearance verification
//!   G6 `ResourceGate`  — token-bucket rate limiting per command type
//!   G7 `EgressGate`    — response formatting & auditing
//!
//! Fail-closed: first Block wins.

pub mod identity;
pub mod envelope;
pub mod sanitize;
pub mod inject;
pub mod authz;
pub mod resource;
pub mod egress;

use std::sync::OnceLock;

/// Per-field sanitation policy (G3). `Choice` is a strict enum allowlist.
pub enum FieldKind {
    Code,
    FreeText,
    Phone,
    Alnum,
    Choice(&'static [&'static str]),
    Path,
    Url,
    EmailOrCode,
}

pub struct Field {
    pub name: &'static str,
    pub value: String,
    pub max_len: usize,
    pub kind: FieldKind,
}

/// One inbound command envelope. Built with the fluent `field()` builder;
/// cleaned values are read back with `take()` after the pipeline passes.
pub struct RequestCtx<'a> {
    pub command: &'static str,
    pub fields: Vec<Field>,
    pub session: Option<crate::auth::Session>,
    pub db_conn: Option<&'a rusqlite::Connection>,
    pub workstation_tag: Option<String>,
}

impl<'a> RequestCtx<'a> {
    pub fn new(command: &'static str) -> Self {
        Self {
            command,
            fields: Vec::new(),
            session: None,
            db_conn: None,
            workstation_tag: None,
        }
    }

    pub fn with_session(mut self, session: crate::auth::Session) -> Self {
        self.session = Some(session);
        self
    }

    pub fn with_db(mut self, db_conn: &'a rusqlite::Connection) -> Self {
        self.db_conn = Some(db_conn);
        self
    }

    pub fn with_workstation(mut self, tag: String) -> Self {
        self.workstation_tag = Some(tag);
        self
    }

    pub fn field(
        mut self,
        name: &'static str,
        value: impl Into<String>,
        max_len: usize,
        kind: FieldKind,
    ) -> Self {
        self.fields.push(Field {
            name,
            value: value.into(),
            max_len,
            kind,
        });
        self
    }

    /// Cleaned value back out (post-pipeline). Missing name is a programmer
    /// error — fail loud, not quiet.
    pub fn take(&mut self, name: &'static str) -> String {
        let field = self
            .fields
            .iter_mut()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("RequestCtx: unknown field '{name}'"));
        std::mem::take(&mut field.value)
    }
}

pub enum Verdict {
    Allow,
    Block(String),
}

pub trait Gate: Send + Sync {
    fn name(&self) -> &'static str;
    fn inspect(&self, ctx: &mut RequestCtx<'_>) -> Verdict;
}

/// G2 — envelope integrity: field length caps.
struct EnvelopeGate;

impl Gate for EnvelopeGate {
    fn name(&self) -> &'static str {
        "G2:envelope"
    }
    fn inspect(&self, ctx: &mut RequestCtx<'_>) -> Verdict {
        if let Err(e) = envelope::inspect_envelope(ctx) {
            Verdict::Block(e)
        } else {
            Verdict::Allow
        }
    }
}

/// G3 — canonicalization + per-kind sanitation.
struct SanitizeGate;

impl Gate for SanitizeGate {
    fn name(&self) -> &'static str {
        "G3:sanitize"
    }
    fn inspect(&self, ctx: &mut RequestCtx<'_>) -> Verdict {
        for f in &mut ctx.fields {
            if let Err(e) = sanitize::inspect_and_sanitize(&f.name, &mut f.value, &f.kind) {
                return Verdict::Block(e);
            }
        }
        Verdict::Allow
    }
}

/// Ordered gate chain. The first Block short-circuits (fail-closed).
pub struct Firewall {
    gates: Vec<Box<dyn Gate>>,
}

impl Firewall {
    pub fn inspect(&self, ctx: &mut RequestCtx<'_>) -> Result<(), String> {
        for gate in &self.gates {
            if let Verdict::Block(reason) = gate.inspect(ctx) {
                return Err(reason);
            }
        }
        Ok(())
    }
}

/// The AEGIS singleton — G1 → G7, in plan order.
pub fn aegis() -> &'static Firewall {
    static FIREWALL: OnceLock<Firewall> = OnceLock::new();
    FIREWALL.get_or_init(|| Firewall {
        gates: vec![
            Box::new(identity::IdentityGate),
            Box::new(EnvelopeGate),
            Box::new(SanitizeGate),
            Box::new(inject::InjectGate),
            Box::new(authz::AuthzGate),
            Box::new(resource::ResourceGate),
            Box::new(egress::EgressGate),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firewall;

    #[test]
    fn pipeline_blocks_oversize_field_at_g2() {
        let mut ctx = RequestCtx::new("test").field(
            "note",
            "x".repeat(400),
            firewall::MAX_TEXT_FIELD,
            FieldKind::FreeText,
        );
        let err = aegis().inspect(&mut ctx).unwrap_err();
        assert!(err.starts_with("Blocked (G2):"), "got: {err}");
    }

    #[test]
    fn pipeline_blocks_script_pattern_at_g3() {
        let mut ctx = RequestCtx::new("test").field(
            "note",
            "hello <script>alert(1)</script>",
            firewall::MAX_TEXT_FIELD,
            FieldKind::FreeText,
        );
        let err = aegis().inspect(&mut ctx).unwrap_err();
        assert!(err.starts_with("Blocked (G3):"), "got: {err}");
    }

    #[test]
    fn pipeline_canonicalizes_free_text_in_place() {
        let mut ctx = RequestCtx::new("test").field(
            "note",
            "  42 Aurora Lane\u{0000}\u{0007}  ",
            firewall::MAX_TEXT_FIELD,
            FieldKind::FreeText,
        );
        aegis().inspect(&mut ctx).expect("clean input passes");
        assert_eq!(ctx.take("note"), "42 Aurora Lane");
    }

    #[test]
    fn choice_kind_enforces_allowlist() {
        let mut ok = RequestCtx::new("test").field("event_type", "in", 8, FieldKind::Choice(&["in", "out"]));
        assert!(aegis().inspect(&mut ok).is_ok());

        let mut bad =
            RequestCtx::new("test").field("event_type", "lunch", 8, FieldKind::Choice(&["in", "out"]));
        assert!(aegis().inspect(&mut bad).is_err());
    }

    #[test]
    fn phone_and_alnum_policies_hold() {
        let mut phone_bad =
            RequestCtx::new("test").field("phone", "98765abc", 20, FieldKind::Phone);
        assert!(aegis().inspect(&mut phone_bad).is_err());

        let mut phone_ok =
            RequestCtx::new("test").field("phone", "+91 (40) 1234-5678", 20, FieldKind::Phone);
        assert!(aegis().inspect(&mut phone_ok).is_ok());

        let mut alnum_bad =
            RequestCtx::new("test").field("bank_token", "AB-123", 64, FieldKind::Alnum);
        assert!(aegis().inspect(&mut alnum_bad).is_err());
    }

    #[test]
    fn g4_path_traversal_jail() {
        let app_data_dir = crate::storage::app_data_dir();
        
        let ok_path = app_data_dir.join("test_file.txt");
        assert!(inject::is_path_safe(ok_path.to_str().unwrap(), &app_data_dir).is_ok());
        
        assert!(inject::is_path_safe("relative/path/../outside.txt", &app_data_dir).is_err());
        assert!(inject::is_path_safe("../outside.txt", &app_data_dir).is_err());
    }

    #[test]
    fn g4_ssrf_webhook_guard() {
        let config = inject::SsrfConfig {
            allowed_domains: vec!["zoho.com".to_string(), "127.0.0.1".to_string()],
        };
        
        assert!(inject::is_ssrf_safe("https://zoho.com/api/sync", &config).is_ok());
        
        assert!(inject::is_ssrf_safe("http://localhost/api", &config).is_err());
        assert!(inject::is_ssrf_safe("http://192.168.1.1/api", &config).is_err());
        assert!(inject::is_ssrf_safe("https://malicious.com/api", &config).is_err());
    }

    #[test]
    fn g5_authz_checks() {
        use crate::auth::{EssAccess, AttendanceClearance};
        
        let session = crate::auth::Session {
            session_id: "s1".to_string(),
            employee_id: 1,
            employee_code: "EMP-0001".to_string(),
            full_name: "John Doe".to_string(),
            role_id: None,
            department_id: None,
            branch_id: None,
            permissions: vec!["profile:READ".to_string(), "profile:UPDATE".to_string()],
            clearance: EssAccess::READ_PROFILE | EssAccess::WRITE_PERSONAL,
            attendance: AttendanceClearance::CAN_PUNCH,
            leave_clearance: crate::auth::LeaveClearance::empty(),
            shift_clearance: crate::auth::ShiftClearance::empty(),
            timesheet_clearance: crate::auth::TimesheetClearance::empty(),
            payroll_clearance: crate::auth::PayrollClearance::empty(),
        };
        
        let mut ok_ctx = RequestCtx::new("apply_profile_self_service_update")
            .with_session(session.clone())
            .field("employee_id", "emp1", 10, FieldKind::Alnum)
            .field("phone", "+123456", 20, FieldKind::Phone);
        assert!(aegis().inspect(&mut ok_ctx).is_ok());
        
        let mut bad_ctx = RequestCtx::new("apply_profile_self_service_update")
            .with_session(session.clone())
            .field("employee_id", "emp2", 10, FieldKind::Alnum)
            .field("phone", "+123456", 20, FieldKind::Phone);
        assert!(aegis().inspect(&mut bad_ctx).is_err());
    }

    #[test]
    fn g6_checked_math_and_rate_limiting() {
        assert!(resource::verify_checked_math(u64::MAX - 10, 5).is_ok());
        assert!(resource::verify_checked_math(u64::MAX, 1).is_err());
        
        let client = "test_client";
        let bucket = "auth";
        
        for _ in 0..5 {
            assert!(resource::check_rate_limit(client, bucket).is_ok());
        }
        assert!(resource::check_rate_limit(client, bucket).is_err());
    }

    #[test]
    fn g7_csv_escaping_and_masking() {
        assert_eq!(egress::mask_pii_bank_token("1234567890"), "•••• 7890");
        assert_eq!(egress::mask_pii_bank_token(""), "");
        
        assert_eq!(egress::escape_csv_field("=SUM(A1:A2)"), "'=SUM(A1:A2)");
        assert_eq!(egress::escape_csv_field("+123"), "'+123");
        assert_eq!(egress::escape_csv_field("NormalText"), "NormalText");
    }

    #[test]
    fn g7_audit_chain_tamper_detection() {
        use rusqlite::Connection;
        let conn = Connection::open_in_memory().unwrap();
        crate::storage::migrate(&conn).unwrap();
        
        crate::storage::audit_append(&conn, Some(1), "core_hr", "profile.update", None, None).unwrap();
        crate::storage::audit_append(&conn, Some(1), "core_hr", "profile.update", Some("before"), Some("after")).unwrap();
        
        assert!(crate::storage::verify_audit_chain(&conn).is_ok());
        
        conn.execute("UPDATE audit_ledger SET action = 'tampered' WHERE id = 1", []).unwrap();
        
        let verify_res = crate::storage::verify_audit_chain(&conn);
        assert!(verify_res.is_err());
        let err_msg = verify_res.unwrap_err();
        assert!(err_msg.contains("Security breach: Audit chain entry hash mismatch"));
    }
}
