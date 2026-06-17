//! G6 Resource Gate.
//! Implements token-bucket rate limiting per command type and verifies checked math boundaries.

use std::fs;
use std::sync::{Mutex, OnceLock};
use std::collections::HashMap;
use std::time::Instant;
use serde::Deserialize;
use crate::middleware::{RequestCtx, Verdict, Gate};

#[derive(Debug, Deserialize, Clone)]
pub struct RateLimitingConfig {
    pub auth_capacity: f64,
    pub auth_fill_rate: f64,
    pub mutation_capacity: f64,
    pub mutation_fill_rate: f64,
    pub query_capacity: f64,
    pub query_fill_rate: f64,
    pub export_capacity: f64,
    pub export_fill_rate: f64,
}

impl Default for RateLimitingConfig {
    fn default() -> Self {
        Self {
            auth_capacity: 5.0,
            auth_fill_rate: 0.0833, // 5 per minute
            mutation_capacity: 60.0,
            mutation_fill_rate: 1.0, // 60 per minute
            query_capacity: 240.0,
            query_fill_rate: 4.0, // 240 per minute
            export_capacity: 6.0,
            export_fill_rate: 0.00166, // 6 per hour
        }
    }
}

pub fn load_rate_config() -> RateLimitingConfig {
    fs::read_to_string("src-tauri/src/middleware/policy.toml")
        .or_else(|_| fs::read_to_string("src/middleware/policy.toml"))
        .ok()
        .and_then(|content| toml::from_str::<toml::Table>(&content).ok())
        .and_then(|table| table.get("rate_limiting").cloned())
        .and_then(|value| value.try_into::<RateLimitingConfig>().ok())
        .unwrap_or_default()
}

struct TokenBucket {
    tokens: f64,
    last_update: Instant,
}

static BUCKETS: OnceLock<Mutex<HashMap<String, TokenBucket>>> = OnceLock::new();

fn get_buckets() -> &'static Mutex<HashMap<String, TokenBucket>> {
    BUCKETS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn check_rate_limit(client_id: &str, bucket_type: &str) -> Result<(), String> {
    let config = load_rate_config();
    let (capacity, fill_rate) = match bucket_type {
        "auth" => (config.auth_capacity, config.auth_fill_rate),
        "mutation" => (config.mutation_capacity, config.mutation_fill_rate),
        "query" => (config.query_capacity, config.query_fill_rate),
        "export" => (config.export_capacity, config.export_fill_rate),
        _ => (60.0, 1.0),
    };

    let now = Instant::now();
    let mut registry = get_buckets()
        .lock()
        .map_err(|_| "Blocked (G6): Rate limiter mutex poisoned".to_string())?;

    let key = format!("{client_id}:{bucket_type}");
    let bucket = registry.entry(key).or_insert_with(|| TokenBucket {
        tokens: capacity,
        last_update: now,
    });

    let elapsed = now.duration_since(bucket.last_update).as_secs_f64();
    bucket.tokens = (bucket.tokens + elapsed * fill_rate).min(capacity);
    bucket.last_update = now;

    if bucket.tokens >= 1.0 {
        bucket.tokens -= 1.0;
        Ok(())
    } else {
        Err(format!(
            "Blocked (G6): Rate limit exceeded for bucket '{}'. Try again later.",
            bucket_type
        ))
    }
}

pub fn verify_checked_math(salary: u64, bonus: u64) -> Result<u64, String> {
    salary
        .checked_add(bonus)
        .ok_or_else(|| "Blocked (G6): Checked math overflow detected on financial arithmetic".to_string())
}

pub struct ResourceGate;

impl Gate for ResourceGate {
    fn name(&self) -> &'static str {
        "G6:resource"
    }

    fn inspect(&self, ctx: &mut RequestCtx<'_>) -> Verdict {
        let client_id = ctx
            .session
            .as_ref()
            .map(|s| s.employee_id.to_string())
            .unwrap_or_else(|| "anonymous".to_string());

        let bucket_type = match ctx.command {
            "login_local" | "logout" => "auth",
            "apply_profile_self_service_update" | "punch" | "set_employee_password" => "mutation",
            "current_session" | "get_my_profile" | "get_attendance_state"
            | "get_attendance_monitor" | "verify_ledger_integrity" => "query",
            "sync_punch_queue" => "export",
            _ => "query",
        };

        if let Err(e) = check_rate_limit(&client_id, bucket_type) {
            return Verdict::Block(e);
        }

        Verdict::Allow
    }
}
