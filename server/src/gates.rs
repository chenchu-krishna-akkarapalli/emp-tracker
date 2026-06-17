//! AEGIS firewall gates at the hub HTTP boundary — G2 envelope caps +
//! G3 canonicalization/sanitation. Mirrors `src-tauri/src/firewall.rs`
//! byte-for-byte in semantics and error strings: the hub re-hosts the same
//! gates server-side (.source_playbook/Middleware/plan.md). G5 clearance
//! checks live in `security::require_clearance`; G7 audit in
//! `security::audit_append`.

use regex::Regex;
use std::sync::OnceLock;

pub const MAX_TEXT_FIELD: usize = 300; // G2: generic field cap
pub const MAX_CODE_FIELD: usize = 12;
pub const MAX_PHONE_FIELD: usize = 20;
pub const MAX_BANK_TOKEN_FIELD: usize = 64;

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
        .filter(|c| !c.is_control() && *c != '\0')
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

    // Check for comment tokens in free text
    if cleaned.contains("--") || cleaned.contains("/*") || cleaned.contains("*/") {
        return Err(format!(
            "Blocked (G3): field '{field}' contains comment-injection tokens"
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

    // Check for comment tokens
    if value.contains('#') || value.contains("--") {
        return Err(format!("Blocked (G3): field '{field}' has comment-injection patterns"));
    }

    conn_check_homoglyphs(field, value)
}

/// G3 — strict validation for employee code or email address.
pub fn validate_email_or_code(field: &str, value: &str) -> Result<(), String> {
    static CODE_PATTERN: OnceLock<Regex> = OnceLock::new();
    let re_code = CODE_PATTERN
        .get_or_init(|| Regex::new(r"^[A-Z0-9-]{4,12}$").expect("static regex must compile"));

    static EMAIL_PATTERN: OnceLock<Regex> = OnceLock::new();
    let re_email = EMAIL_PATTERN
        .get_or_init(|| Regex::new(r"^[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}$").expect("static regex must compile"));

    if !re_code.is_match(value) && !re_email.is_match(value) {
        return Err(format!("Blocked (G3): field '{field}' has invalid format (must be an employee code or a valid email address)"));
    }

    // Check for comment tokens
    if value.contains('#') || value.contains("--") {
        return Err(format!("Blocked (G3): field '{field}' has comment-injection patterns"));
    }

    conn_check_homoglyphs(field, value)
}

/// Simple homoglyph checking: flags mixed-script identifiers or Cyrillic lookalikes in Latin fields.
fn conn_check_homoglyphs(field: &str, value: &str) -> Result<(), String> {
    let mut has_latin = false;
    let mut has_cyrillic = false;

    for c in value.chars() {
        let u = c as u32;
        if (65..=90).contains(&u) || (97..=122).contains(&u) {
            has_latin = true;
        }
        if (1024..=1279).contains(&u) {
            has_cyrillic = true;
        }
    }

    if has_latin && has_cyrillic {
        return Err(format!(
            "Blocked (G3): homoglyph attack detected on identifier field '{field}' (mixed character scripts)"
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_check_len() {
        assert!(check_len("test", "abc", 5).is_ok());
        assert!(check_len("test", "abcdef", 5).is_err());
    }

    #[test]
    fn test_sanitize_text_control_chars() {
        let input = "hello\x00world\x07!";
        let res = sanitize_text("comment", input).unwrap();
        assert_eq!(res, "helloworld!");
    }

    #[test]
    fn test_sanitize_text_script_patterns() {
        assert!(sanitize_text("bio", "normal text").is_ok());
        assert!(sanitize_text("bio", "hello <script>alert(1)</script>").is_err());
        assert!(sanitize_text("bio", "javascript:alert(1)").is_err());
        assert!(sanitize_text("bio", "<img src=x onerror=1>").is_err());
    }

    #[test]
    fn test_sanitize_text_comment_tokens() {
        assert!(sanitize_text("bio", "hello -- world").is_err());
        assert!(sanitize_text("bio", "hello /* comment */ world").is_err());
    }

    #[test]
    fn test_validate_code_format() {
        assert!(validate_code("code", "EMP-0001").is_ok());
        assert!(validate_code("code", "emp-0001").is_err()); // Lowercase is not allowed by regex ^[A-Z0-9-]{4,12}$
        assert!(validate_code("code", "E").is_err()); // Too short
    }

    #[test]
    fn test_validate_code_comments() {
        assert!(validate_code("code", "EMP#0001").is_err());
        assert!(validate_code("code", "EMP--01").is_err());
    }

    #[test]
    fn test_validate_code_homoglyphs() {
        // 'A' (Latin, U+0041) and 'А' (Cyrillic, U+0410)
        let mixed = "A\u{0410}";
        let res = conn_check_homoglyphs("code", mixed);
        assert!(res.is_err());
        assert!(res.unwrap_err().contains("homoglyph attack detected"));
    }
}
