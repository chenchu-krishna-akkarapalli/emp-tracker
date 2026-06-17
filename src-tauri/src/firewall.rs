//! AEGIS firewall — P0 gates at the Tauri IPC boundary
//! (.source_playbook/Middleware/plan.md). Implemented here: G2 envelope caps,
//! G3 canonicalization/sanitation. G5 lives in auth::enforce_rbac; G7 audit
//! append lives in storage::audit_append. Remaining gates land per rollout phases.

use regex::Regex;
use std::sync::OnceLock;

pub const MAX_TEXT_FIELD: usize = 300; // G2: generic field cap
pub const MAX_CODE_FIELD: usize = 12;

/// G2 — field length cap with a uniform error shape.
pub fn check_len(field: &str, value: &str, max: usize) -> Result<(), String> {
    if value.len() > max {
        return Err(format!("Blocked (G2): field '{field}' exceeds {max} bytes"));
    }
    Ok(())
}

/// G3 — canonicalize + sanitize free text:
/// strips C0 control chars and NUL (Embedding_Null_Code dossier) and blocks
/// script-injection patterns (xss / Reflected_DOM_Injection dossiers).
pub fn sanitize_text(field: &str, value: &str) -> Result<String, String> {
    let cleaned: String = value
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string();

    static SCRIPT_PATTERN: OnceLock<Regex> = OnceLock::new();
    let re = SCRIPT_PATTERN.get_or_init(|| {
        Regex::new(r"(?i)(<\s*script|<\s*iframe|javascript\s*:|on\w+\s*=|<\s*img)")
            .expect("static regex must compile")
    });
    if re.is_match(&cleaned) {
        return Err(format!(
            "Blocked (G3): field '{field}' contains a script-injection pattern"
        ));
    }
    Ok(cleaned)
}

/// G3 — strict identifier validation (employee codes etc.).
pub fn validate_code(field: &str, value: &str) -> Result<(), String> {
    static CODE_PATTERN: OnceLock<Regex> = OnceLock::new();
    let re = CODE_PATTERN
        .get_or_init(|| Regex::new(r"^[A-Z0-9-]{4,12}$").expect("static regex must compile"));
    if !re.is_match(value) {
        return Err(format!("Blocked (G3): field '{field}' has invalid format"));
    }
    Ok(())
}
