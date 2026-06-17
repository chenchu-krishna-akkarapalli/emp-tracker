//! G4 Injection Gate.
//! Implements path traversal jailing, SQL/Shell execution screening, and SSRF domain allowlists.

use std::fs;
use std::path::{Path, Component};
use std::net::IpAddr;
use std::sync::OnceLock;
use serde::Deserialize;
use regex::Regex;
use crate::middleware::{RequestCtx, FieldKind, Verdict};

#[derive(Debug, Deserialize, Clone)]
pub struct SsrfConfig {
    pub allowed_domains: Vec<String>,
}

impl Default for SsrfConfig {
    fn default() -> Self {
        Self {
            allowed_domains: vec![
                "zoho.com".to_string(),
                "slack.com".to_string(),
                "employee-tracker.local".to_string(),
                "127.0.0.1".to_string(),
            ],
        }
    }
}

/// Loads SSRF config from policy.toml.
pub fn load_ssrf_config() -> SsrfConfig {
    fs::read_to_string("src-tauri/src/middleware/policy.toml")
        .or_else(|_| fs::read_to_string("src/middleware/policy.toml"))
        .ok()
        .and_then(|content| toml::from_str::<toml::Table>(&content).ok())
        .and_then(|table| table.get("ssrf").cloned())
        .and_then(|value| value.try_into::<SsrfConfig>().ok())
        .unwrap_or_default()
}

fn is_local_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ipv4) => {
            ipv4.is_loopback()
                || ipv4.is_private()
                || ipv4.is_link_local()
                || ipv4.is_unspecified()
        }
        IpAddr::V6(ipv6) => {
            ipv6.is_loopback()
                || ipv6.is_unspecified()
                || (ipv6.segments()[0] & 0xfe00) == 0xfc00 // ULA (fc00::/7)
                || (ipv6.segments()[0] & 0xffc0) == 0xfe80 // Link-local (fe80::/10)
        }
    }
}

pub fn is_ssrf_safe(url_str: &str, config: &SsrfConfig) -> Result<(), String> {
    let url = reqwest::Url::parse(url_str)
        .map_err(|e| format!("Blocked (G4): Invalid URL: {e}"))?;

    let host = url.host_str().ok_or_else(|| "Blocked (G4): URL lacks host".to_string())?;

    if host.eq_ignore_ascii_case("localhost") {
        return Err("Blocked (G4): SSRF attempt targeting localhost".to_string());
    }

    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_local_ip(ip) {
            // Check if allowed
            if !config.allowed_domains.contains(&host.to_string()) {
                return Err(format!("Blocked (G4): SSRF attempt targeting local IP: {host}"));
            }
        }
    } else {
        if !config.allowed_domains.contains(&host.to_string()) {
            return Err(format!("Blocked (G4): Domain '{host}' is not in the allowed list"));
        }
    }

    Ok(())
}

pub fn is_path_safe(path_str: &str, app_data_dir: &Path) -> Result<(), String> {
    if path_str.contains("..") {
        return Err("Blocked (G4): Path contains directory traversal sequence ('..')".to_string());
    }

    let path = Path::new(path_str);
    let absolute_path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        app_data_dir.join(path)
    };

    let clean_base_str = app_data_dir.to_string_lossy().replace(r"\\?\", "");
    let clean_base = Path::new(&clean_base_str);

    if absolute_path.exists() {
        let canonical = fs::canonicalize(&absolute_path)
            .map_err(|e| format!("Blocked (G4): Path canonicalization failed: {e}"))?;
        let clean_canonical_str = canonical.to_string_lossy().replace(r"\\?\", "");
        let clean_canonical = Path::new(&clean_canonical_str);
        if !clean_canonical.starts_with(clean_base) {
            return Err(format!("Blocked (G4): Path '{:?}' resolves outside app_data_dir", canonical));
        }
    } else {
        for component in absolute_path.components() {
            if component == Component::ParentDir {
                return Err("Blocked (G4): Path resolves outside base directory".to_string());
            }
        }
        let mut parent = absolute_path.as_path();
        while !parent.exists() {
            if let Some(p) = parent.parent() {
                parent = p;
            } else {
                break;
            }
        }
        if parent.exists() {
            let canonical_parent = fs::canonicalize(parent)
                .map_err(|e| format!("Blocked (G4): Parent canonicalization failed: {e}"))?;
            let clean_canonical_parent_str = canonical_parent.to_string_lossy().replace(r"\\?\", "");
            let clean_canonical_parent = Path::new(&clean_canonical_parent_str);
            if !clean_canonical_parent.starts_with(clean_base) {
                return Err(format!("Blocked (G4): Path resolves outside app_data_dir parent: {:?}", canonical_parent));
            }
        }
    }

    Ok(())
}

pub struct InjectGate;

impl crate::middleware::Gate for InjectGate {
    fn name(&self) -> &'static str {
        "G4:inject"
    }

    fn inspect(&self, ctx: &mut RequestCtx<'_>) -> Verdict {
        let ssrf_config = load_ssrf_config();
        let app_data_dir = crate::storage::app_data_dir();

        static SQL_SHELL_PATTERN: OnceLock<Regex> = OnceLock::new();
        let sql_re = SQL_SHELL_PATTERN.get_or_init(|| {
            Regex::new(r"(?i)(union\s+all\s+select|union\s+select|insert\s+into|delete\s+from|drop\s+table|update\s+.*set|select\s+.*from|--|\x27\s*or\s*|\x22\s*or\s*)")
                .expect("static regex must compile")
        });

        for field in &ctx.fields {
            match &field.kind {
                FieldKind::Path => {
                    if let Err(e) = is_path_safe(&field.value, &app_data_dir) {
                        return Verdict::Block(e);
                    }
                }
                FieldKind::Url => {
                    if let Err(e) = is_ssrf_safe(&field.value, &ssrf_config) {
                        return Verdict::Block(e);
                    }
                }
                FieldKind::FreeText => {
                    if sql_re.is_match(&field.value) {
                        return Verdict::Block(format!("Blocked (G4): SQL injection pattern detected in field '{}'", field.name));
                    }
                }
                _ => {}
            }
        }

        Verdict::Allow
    }
}
