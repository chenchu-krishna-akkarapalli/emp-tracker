//! G3 Canonicalization & Sanitation gate.
//! Enforces Unicode NFC normalization, null-byte and C0 control character stripping,
//! CRLF stripping, and per-field charset/injection pattern checks.

use unicode_normalization::UnicodeNormalization;
use regex::Regex;
use std::sync::OnceLock;
use crate::middleware::FieldKind;

/// G3: canonicalize + sanitize free text:
/// strips C0 control chars and NUL (Embedding_Null_Code dossier) and blocks
/// script-injection patterns (xss / Reflected_DOM_Injection dossiers).
pub fn sanitize_text(field: &str, value: &str) -> Result<String, String> {
    // 1. NFC Unicode normalization
    let normalized: String = value.nfc().collect();

    // 2. Strip C0 control characters and null bytes
    let cleaned: String = normalized
        .chars()
        .filter(|c| !c.is_control() && *c != '\0')
        .collect::<String>()
        .trim()
        .to_string();

    // 3. Screen for script injection patterns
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

    // 4. Screen for query comment injection tokens in free-text fields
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
        // Latin block: A-Z, a-z
        if (65..=90).contains(&u) || (97..=122).contains(&u) {
            has_latin = true;
        }
        // Cyrillic block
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

/// Performs in-place sanitation and validation of ctx fields based on their FieldKind.
pub fn inspect_and_sanitize(name: &str, value: &mut String, kind: &FieldKind) -> Result<(), String> {
    // Strip CRLF from log or header parameters
    let single_line = value.replace("\r", "").replace("\n", "");
    *value = single_line;

    match kind {
        FieldKind::Code => {
            validate_code(name, value)?;
        }
        FieldKind::EmailOrCode => {
            validate_email_or_code(name, value)?;
        }
        FieldKind::FreeText => {
            *value = sanitize_text(name, value)?;
        }
        FieldKind::Phone => {
            let clean = sanitize_text(name, value)?;
            if !clean.chars().all(|c| c.is_ascii_digit() || " +-()".contains(c)) {
                return Err(format!("Blocked (G3): field '{name}' has invalid phone characters"));
            }
            *value = clean;
        }
        FieldKind::Alnum => {
            let clean = sanitize_text(name, value)?;
            if !clean.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err(format!("Blocked (G3): field '{name}' must be alphanumeric"));
            }
            *value = clean;
        }
        FieldKind::Choice(allowed) => {
            let clean = value.trim();
            if allowed.contains(&clean) {
                *value = clean.to_string();
            } else {
                return Err(format!(
                    "Blocked (G2): field '{name}' must be one of {:?}",
                    allowed
                ));
            }
        }
        FieldKind::Path => {
            *value = value.trim().to_string();
        }
        FieldKind::Url => {
            *value = value.trim().to_string();
        }
    }

    Ok(())
}
