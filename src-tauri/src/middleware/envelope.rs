//! G2 Envelope Integrity gate.
//! Validates structural payload sizes, individual field sizes, and overall limits.

use std::fs;
use serde::Deserialize;
use crate::middleware::RequestCtx;

#[derive(Debug, Deserialize, Clone)]
pub struct EnvelopeConfig {
    pub max_payload_bytes: usize,
    pub max_field_bytes: usize,
    pub max_json_depth: usize,
}

impl Default for EnvelopeConfig {
    fn default() -> Self {
        Self {
            max_payload_bytes: 262144, // 256 KB
            max_field_bytes: 8192,     // 8 KB
            max_json_depth: 16,
        }
    }
}

/// Loads the envelope configuration from policy.toml or returns defaults.
pub fn load_config() -> EnvelopeConfig {
    fs::read_to_string("src-tauri/src/middleware/policy.toml")
        .or_else(|_| fs::read_to_string("src/middleware/policy.toml"))
        .ok()
        .and_then(|content| toml::from_str::<toml::Table>(&content).ok())
        .and_then(|table| table.get("envelope").cloned())
        .and_then(|value| value.try_into::<EnvelopeConfig>().ok())
        .unwrap_or_default()
}

pub fn inspect_envelope(ctx: &RequestCtx) -> Result<(), String> {
    let config = load_config();
    let mut total_bytes = 0;

    for field in &ctx.fields {
        let field_bytes = field.value.len();
        total_bytes += field_bytes;

        // Individual field cap check
        if field_bytes > config.max_field_bytes {
            return Err(format!(
                "Blocked (G2): Field '{}' size ({} bytes) exceeds maximum allowed ({} bytes)",
                field.name, field_bytes, config.max_field_bytes
            ));
        }

        // Specific command-specified field limit check
        if field_bytes > field.max_len {
            return Err(format!(
                "Blocked (G2): Field '{}' size ({} bytes) exceeds specific maximum allowed ({} bytes)",
                field.name, field_bytes, field.max_len
            ));
        }
    }

    // Total payload size cap check
    if total_bytes > config.max_payload_bytes {
        return Err(format!(
            "Blocked (G2): Total payload size ({} bytes) exceeds maximum allowed ({} bytes)",
            total_bytes, config.max_payload_bytes
        ));
    }

    Ok(())
}
