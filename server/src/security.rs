//! Hub-side security core: field-level AEAD crypto for PII (ChaCha20-Poly1305,
//! same `hexnonce:hexciphertext` wire format as the desktop vault in
//! `src-tauri/src/storage.rs`), the hash-chained append-only audit ledger
//! (AEGIS G7), bearer-session authentication (G1) and bitmask clearance
//! enforcement (G5 — mirror of the desktop `EssAccess` space).

use axum::http::{header, HeaderMap, StatusCode};
use chacha20poly1305::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    ChaCha20Poly1305, Key, Nonce,
};
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

// ── ESS clearance bits (PLAYBOOK_CORE_HR — keep in sync with src-tauri/src/auth.rs) ──
pub const READ_PROFILE: i64 = 0b0001;
pub const WRITE_PERSONAL: i64 = 0b0010;
pub const WRITE_FINANCIAL: i64 = 0b0100;
#[allow(dead_code)] // hub routes don't gate on it yet — reserved per the bitmask space
pub const MANAGER_REVIEW: i64 = 0b1000;

// ── Leave clearance bits (PLAYBOOK_LEAVE_MANAGEMENT) ──
pub const LEAVE_VIEW_BALANCES: i64 = 0b0001;
pub const LEAVE_SUBMIT_REQUEST: i64 = 0b0010;
pub const LEAVE_EXECUTE_APPROVALS: i64 = 0b0100;
pub const LEAVE_ADMIN_OVERRIDE: i64 = 0b1000;

// ── Shift clearance bits (PLAYBOOK_SHIFT_MANAGEMENT) ──
pub const SHIFT_VIEW_ROSTER: i64 = 0b0001;
pub const SHIFT_MODIFY_SCHEDULE: i64 = 0b0010;
pub const SHIFT_OVERRIDE_CONFLICT: i64 = 0b0100;
pub const SHIFT_DEFINE_PATTERNS: i64 = 0b1000;

// ── Timesheet clearance bits (PLAYBOOK_TIMESHEETS_TRACKING) ──
pub const TIMESHEET_LOG_HOURS: i64 = 0b0001;
pub const TIMESHEET_MANAGE_PROJECTS: i64 = 0b0010;
pub const TIMESHEET_APPROVE_TIMESHEET: i64 = 0b0100;
pub const TIMESHEET_EXPORT_FINANCIALS: i64 = 0b1000;

// ── Payroll clearance bits (PLAYBOOK_PAYROLL_MANAGEMENT) ──
pub const PAYROLL_VIEW_PAYSLIPS:   i64 = 0b0001;
pub const PAYROLL_DECLARE_TAX:     i64 = 0b0010;
pub const PAYROLL_EXECUTE_PAY_RUN: i64 = 0b0100;
pub const PAYROLL_REVIZE_CONFIG:   i64 = 0b1000;

// ── G1: Velocity Lockout Registry ──
struct LoginAttempt {
    attempts: u32,
    locked_until: Option<Instant>,
}


static LOGIN_ATTEMPTS: OnceLock<Mutex<HashMap<String, LoginAttempt>>> = OnceLock::new();

fn get_login_attempts() -> &'static Mutex<HashMap<String, LoginAttempt>> {
    LOGIN_ATTEMPTS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn check_velocity_lock(code: &str) -> Result<(), (StatusCode, String)> {
    let registry = get_login_attempts()
        .lock()
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "security fault: login attempts lock poisoned".to_string()))?;

    if let Some(attempt) = registry.get(code) {
        if let Some(locked_until) = attempt.locked_until {
            if Instant::now() < locked_until {
                let remaining = locked_until.duration_since(Instant::now()).as_secs();
                return Err((
                    StatusCode::TOO_MANY_REQUESTS,
                    format!("Blocked (G1): Account locked out. Try again in {remaining} seconds (attempts: {})", attempt.attempts),
                ));
            }
        }
    }
    Ok(())
}

pub fn record_login_failure(code: &str) -> Result<(), (StatusCode, String)> {
    let mut registry = get_login_attempts()
        .lock()
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "security fault: login attempts lock poisoned".to_string()))?;

    let attempt = registry.entry(code.to_string()).or_insert(LoginAttempt {
        attempts: 0,
        locked_until: None,
    });

    attempt.attempts += 1;
    let lock_seconds = if attempt.attempts >= 10 {
        900 // 15 minutes hard lockout
    } else if attempt.attempts >= 3 {
        // Exponential backoff
        5 * (2_u32.pow(attempt.attempts - 3))
    } else {
        0
    };

    if lock_seconds > 0 {
        attempt.locked_until = Some(Instant::now() + Duration::from_secs(lock_seconds as u64));
        Err((
            StatusCode::TOO_MANY_REQUESTS,
            format!("Blocked (G1): Excess login attempts. Locked for {lock_seconds} seconds."),
        ))
    } else {
        Ok(())
    }
}

pub fn record_login_success(code: &str) -> Result<(), (StatusCode, String)> {
    let mut registry = get_login_attempts()
        .lock()
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "security fault: login attempts lock poisoned".to_string()))?;
    registry.remove(code);
    Ok(())
}

/// Dev-only fallback key. NEVER ship this beyond a workstation: set
/// HUB_VAULT_KEY (64 hex chars / 32 bytes) in the environment and rotate it.
const DEV_VAULT_KEY_HEX: &str =
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

pub fn sha256_hex(data: &str) -> String {
    hex::encode(Sha256::digest(data.as_bytes()))
}

// ── field-level PII crypto ────────────────────────────────────────────────────

#[derive(Clone)]
pub struct FieldVault {
    cipher: ChaCha20Poly1305,
}

impl FieldVault {
    /// Key from HUB_VAULT_KEY (64 hex chars), falling back to the dev default
    /// with a loud warning. Storage format: "hexnonce:hexciphertext" — identical
    /// to the desktop vault so records stay portable across the ecosystem.
    pub fn from_env() -> Result<Self, String> {
        let key_hex = match std::env::var("HUB_VAULT_KEY") {
            Ok(v) if !v.is_empty() => v,
            _ => {
                tracing::warn!(
                    "HUB_VAULT_KEY not set — using the built-in DEV key. \
                     PII at rest is NOT protected for production. Rotate before rollout."
                );
                DEV_VAULT_KEY_HEX.to_string()
            }
        };
        let key_bytes = hex::decode(key_hex.trim())
            .map_err(|_| "HUB_VAULT_KEY must be hex".to_string())?;
        if key_bytes.len() != 32 {
            return Err("HUB_VAULT_KEY must be 64 hex chars (32 bytes)".to_string());
        }
        Ok(Self {
            cipher: ChaCha20Poly1305::new(Key::from_slice(&key_bytes)),
        })
    }

    pub fn encrypt_field(&self, plaintext: &str) -> Result<String, String> {
        let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
        let ct = self
            .cipher
            .encrypt(&nonce, plaintext.as_bytes())
            .map_err(|_| "security fault: field encryption failed".to_string())?;
        Ok(format!("{}:{}", hex::encode(nonce), hex::encode(ct)))
    }

    pub fn decrypt_field(&self, stored: &str) -> Result<String, String> {
        let (nonce_hex, ct_hex) = stored
            .split_once(':')
            .ok_or_else(|| "security fault: malformed ciphertext".to_string())?;
        let nonce_bytes =
            hex::decode(nonce_hex).map_err(|_| "security fault: malformed nonce".to_string())?;
        let ct =
            hex::decode(ct_hex).map_err(|_| "security fault: malformed ciphertext".to_string())?;
        let pt = self
            .cipher
            .decrypt(Nonce::from_slice(&nonce_bytes), ct.as_ref())
            .map_err(|_| "security fault: field decryption failed (tamper?)".to_string())?;
        String::from_utf8(pt).map_err(|_| "security fault: decrypted field not UTF-8".to_string())
    }
}

// ── bearer session auth (AEGIS G1 — token at rest only as sha256) ───────────

pub struct Actor {
    pub employee_id: i64,
    pub employee_code: String,
    pub full_name: String,
    pub clearance: i64,
    pub attendance_clearance: i64,
    pub leave_clearance: i64,
    pub shift_clearance: i64,
    pub timesheet_clearance: i64,
    pub payroll_clearance: i64,
}

/// Inner authenticate — accepts an already-extracted bearer token string.
/// Shared by `authenticate` (header path) and `authenticate_sse` (query-param path).
pub async fn authenticate_token(
    db: &PgPool,
    token: &str,
    workstation: &str,
) -> Result<Actor, (StatusCode, String)> {
    const DENIED: &str = "Access denied: invalid or expired session";
    let denied = || (StatusCode::UNAUTHORIZED, DENIED.to_string());

    let token_hash = sha256_hex(token);
    let row = sqlx::query_as::<_, (i64, String, String, i64, i64, i64, i64, i64, i64)>(
        "SELECT e.id, e.employee_code, e.full_name, e.clearance_mask, e.leave_clearance_mask, e.shift_clearance_mask, e.timesheet_clearance_mask, e.payroll_clearance_mask, e.attendance_mask \
         FROM sessions s JOIN employees e ON e.id = s.employee_id \
         WHERE s.token_hash = $1 AND s.workstation_fingerprint = $2 \
           AND s.revoked = false AND s.expires_at > now() \
           AND e.status = 'active' \
         LIMIT 1",
    )
    .bind(&token_hash)
    .bind(workstation)
    .fetch_optional(db)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("storage error: {e}")))?
    .ok_or_else(denied)?;

    Ok(Actor {
        employee_id: row.0,
        employee_code: row.1,
        full_name: row.2,
        clearance: row.3,
        attendance_clearance: row.8,
        leave_clearance: row.4,
        shift_clearance: row.5,
        timesheet_clearance: row.6,
        payroll_clearance: row.7,
    })
}

/// SSE variant — token and workstation arrive as query params (EventSource can't
/// send headers). Workstation binding is preserved via `?ws=` so the G1 session
/// fingerprint still matches; falls back to the header, then "web".
pub async fn authenticate_sse(
    db: &PgPool,
    query_token: &str,
    query_ws: Option<&str>,
    headers: &HeaderMap,
) -> Result<Actor, (StatusCode, String)> {
    const DENIED: &str = "Access denied: invalid or expired session";
    let denied = || (StatusCode::UNAUTHORIZED, DENIED.to_string());

    if query_token.is_empty() || query_token.len() > 128 {
        return Err(denied());
    }
    let workstation = query_ws
        .or_else(|| {
            headers
                .get("x-workstation-id")
                .and_then(|v| v.to_str().ok())
        })
        .map(str::trim)
        .filter(|v| !v.is_empty() && v.len() <= 128)
        .unwrap_or("web");

    authenticate_token(db, query_token, workstation).await
}

/// Resolves `Authorization: Bearer <token>` to an active employee session.
/// Enforces G1 workstation binding verification.
pub async fn authenticate(db: &PgPool, headers: &HeaderMap) -> Result<Actor, (StatusCode, String)> {
    const DENIED: &str = "Access denied: invalid or expired session";
    let denied = || (StatusCode::UNAUTHORIZED, DENIED.to_string());

    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|t| !t.is_empty() && t.len() <= 128)
        .ok_or_else(denied)?;

    // G1 Workstation Binding check
    let workstation = headers
        .get("x-workstation-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty() && v.len() <= 128)
        .unwrap_or("web")
        .to_string();

    authenticate_token(db, token, &workstation).await
}

/// AEGIS G5 — deny-by-default bitmask check; every protected route calls this
/// before touching business logic.
pub fn require_clearance(
    actor: &Actor,
    bit: i64,
    name: &str,
) -> Result<(), (StatusCode, String)> {
    if actor.clearance & bit == 0 {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Access denied: requires {name}"),
        ));
    }
    Ok(())
}

/// AEGIS G5, leave bitmask check.
pub fn require_leave_clearance(
    actor: &Actor,
    bit: i64,
    name: &str,
) -> Result<(), (StatusCode, String)> {
    if actor.leave_clearance & bit == 0 {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Access denied: requires {name}"),
        ));
    }
    Ok(())
}

/// AEGIS G5, timesheet bitmask check.
pub fn require_timesheet_clearance(
    actor: &Actor,
    bit: i64,
    name: &str,
) -> Result<(), (StatusCode, String)> {
    if actor.timesheet_clearance & bit == 0 {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Access denied: requires {name}"),
        ));
    }
    Ok(())
}

/// AEGIS G5, shift bitmask check.
pub fn require_shift_clearance(
    actor: &Actor,
    bit: i64,
    name: &str,
) -> Result<(), (StatusCode, String)> {
    if actor.shift_clearance & bit == 0 {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Access denied: requires {name}"),
        ));
    }
    Ok(())
}

/// AEGIS G5, payroll bitmask check.
pub fn require_payroll_clearance(
    actor: &Actor,
    bit: i64,
    name: &str,
) -> Result<(), (StatusCode, String)> {
    if actor.payroll_clearance & bit == 0 {
        return Err((
            StatusCode::FORBIDDEN,
            format!("Access denied: requires {name}"),
        ));
    }
    Ok(())
}

// ── append-only audit ledger (AEGIS G7) ──────────────────────────────────────

/// Appends one entry to the hash chain, replicating the desktop formula:
/// entry_hash = sha256_hex(prev|actor|module|action|before|after), prev =
/// "genesis" for the first row. An advisory xact lock serializes appenders so
/// concurrent requests cannot fork the chain. Runs inside the caller's
/// transaction — the mutation and its ledger entry commit or fail together.
pub async fn audit_append(
    tx: &mut Transaction<'_, Postgres>,
    actor_id: Option<i64>,
    module: &str,
    action: &str,
    before_hash: Option<&str>,
    after_hash: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock(710741)") // G7 chain mutex
        .execute(&mut **tx)
        .await?;
    let prev_hash: Option<String> =
        sqlx::query_scalar("SELECT entry_hash FROM audit_ledger ORDER BY id DESC LIMIT 1")
            .fetch_optional(&mut **tx)
            .await?;
    let actor_str = actor_id.map(|u| u.to_string()).unwrap_or_default();
    let entry_hash = sha256_hex(&format!(
        "{}|{}|{}|{}|{}|{}",
        prev_hash.as_deref().unwrap_or("genesis"),
        actor_str,
        module,
        action,
        before_hash.unwrap_or(""),
        after_hash.unwrap_or("")
    ));
    sqlx::query(
        "INSERT INTO audit_ledger (actor_id, module, action, before_hash, after_hash, prev_hash, entry_hash) \
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(actor_id)
    .bind(module)
    .bind(action)
    .bind(before_hash)
    .bind(after_hash)
    .bind(prev_hash)
    .bind(entry_hash)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Verifies the cryptographic integrity of the entire audit chain.
pub async fn verify_audit_chain(db: &PgPool) -> Result<(), String> {
    let rows = sqlx::query_as::<_, (i64, Option<i64>, String, String, Option<String>, Option<String>, Option<String>, String)>(
        "SELECT id, actor_id, module, action, before_hash, after_hash, prev_hash, entry_hash \
         FROM audit_ledger ORDER BY id ASC"
    )
    .fetch_all(db)
    .await
    .map_err(|e| format!("Database error querying audit ledger: {e}"))?;

    let mut expected_prev_hash: Option<String> = None;

    for (idx, row) in rows.iter().enumerate() {
        let actor_str = row.1.map(|u| u.to_string()).unwrap_or_default();
        
        if row.6 != expected_prev_hash {
            return Err(format!(
                "Security breach: Audit chain link broken at index {idx} (ID: {}). Expected prev_hash: {:?}, found: {:?}",
                row.0, expected_prev_hash, row.6
            ));
        }

        let calculated = sha256_hex(&format!(
            "{}|{}|{}|{}|{}|{}",
            row.6.as_deref().unwrap_or("genesis"),
            actor_str,
            row.2,
            row.3,
            row.4.as_deref().unwrap_or(""),
            row.5.as_deref().unwrap_or("")
        ));

        if calculated != row.7 {
            return Err(format!(
                "Security breach: Audit chain entry hash mismatch at index {idx} (ID: {}). Calculated: {}, stored: {}",
                row.0, calculated, row.7
            ));
        }

        expected_prev_hash = Some(row.7.clone());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_field_vault_encrypt_decrypt() {
        // Use a test vault key (32 bytes = 64 hex chars)
        let key_hex = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
        std::env::set_var("HUB_VAULT_KEY", key_hex);
        let vault = FieldVault::from_env().unwrap();

        let plaintext = "Sensitive Employee Data";
        let encrypted = vault.encrypt_field(plaintext).unwrap();
        assert!(encrypted.contains(':'));

        let decrypted = vault.decrypt_field(&encrypted).unwrap();
        assert_eq!(decrypted, plaintext);

        // Verify tampering is detected
        let mut tampered = encrypted.clone();
        if let Some(pos) = tampered.rfind('0') {
            tampered.replace_range(pos..pos+1, "f");
        } else {
            tampered.replace_range(0..1, "f");
        }
        assert!(vault.decrypt_field(&tampered).is_err());
    }

    #[test]
    fn test_velocity_lockout() {
        let code = "TEST-VOL-001";
        
        // Reset state first to ensure clean test
        let _ = record_login_success(code);

        // Initially no lockout
        assert!(check_velocity_lock(code).is_ok());

        // First failure: ok (no lockout yet)
        assert!(record_login_failure(code).is_ok());
        assert!(check_velocity_lock(code).is_ok());

        // Second failure: ok (no lockout yet)
        assert!(record_login_failure(code).is_ok());
        assert!(check_velocity_lock(code).is_ok());

        // Third failure: triggers backoff (lockout 5 seconds)
        let fail3 = record_login_failure(code);
        assert!(fail3.is_err());
        let (status, msg) = fail3.unwrap_err();
        assert_eq!(status, axum::http::StatusCode::TOO_MANY_REQUESTS);
        assert!(msg.contains("Locked for 5 seconds"));

        // check_velocity_lock should block now
        let check = check_velocity_lock(code);
        assert!(check.is_err());
        let (status, msg) = check.unwrap_err();
        assert_eq!(status, axum::http::StatusCode::TOO_MANY_REQUESTS);
        assert!(msg.contains("Account locked out"));

        // Login success clears failures and resets lockout
        assert!(record_login_success(code).is_ok());
        assert!(check_velocity_lock(code).is_ok());
    }
}

