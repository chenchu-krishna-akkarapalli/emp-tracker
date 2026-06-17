//! Core types and traits for AI providers.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProviderId {
    Claude,
    Copilot,
    Codex,
    Antigravity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceMode {
    Auto,
    OAuth,
    Cli,
    Web,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderMetadata {
    pub id: ProviderId,
    pub display_name: &'static str,
    pub session_label: &'static str,
    pub weekly_label: &'static str,
    pub supports_opus: bool,
    pub supports_credits: bool,
    pub default_enabled: bool,
    pub is_primary: bool,
    pub dashboard_url: Option<&'static str>,
    pub status_page_url: Option<&'static str>,
}

#[derive(Debug, Clone)]
pub struct FetchContext {
    pub source_mode: SourceMode,
    pub api_key: Option<String>,
    pub manual_cookie_header: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProviderError {
    Parse(String),
    Other(String),
    NotInstalled(String),
    AuthRequired,
    Timeout,
    OAuth(String),
    NoCookies,
}

impl std::fmt::Display for ProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProviderError::Parse(s) => write!(f, "Parse error: {}", s),
            ProviderError::Other(s) => write!(f, "{}", s),
            ProviderError::NotInstalled(s) => write!(f, "Not installed: {}", s),
            ProviderError::AuthRequired => write!(f, "Authentication required"),
            ProviderError::Timeout => write!(f, "Timeout"),
            ProviderError::OAuth(s) => write!(f, "OAuth error: {}", s),
            ProviderError::NoCookies => write!(f, "No cookies available for web API"),
        }
    }
}

impl std::error::Error for ProviderError {}

impl From<reqwest::Error> for ProviderError {
    fn from(e: reqwest::Error) -> Self {
        ProviderError::Other(e.to_string())
    }
}

impl From<std::io::Error> for ProviderError {
    fn from(e: std::io::Error) -> Self {
        ProviderError::Other(e.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateWindow {
    pub used_percent: f64,
    pub window_minutes: Option<u32>,
    pub reset_at: Option<DateTime<Utc>>,
    pub countdown: Option<String>,
}

impl RateWindow {
    pub fn new(used_percent: f64) -> Self {
        Self {
            used_percent,
            window_minutes: None,
            reset_at: None,
            countdown: None,
        }
    }

    pub fn with_details(
        used_percent: f64,
        window_minutes: Option<u32>,
        reset_at: Option<DateTime<Utc>>,
        countdown: impl Into<Option<String>>,
    ) -> Self {
        Self {
            used_percent,
            window_minutes,
            reset_at,
            countdown: countdown.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NamedRateWindow {
    pub id: String,
    pub title: String,
    pub window: RateWindow,
}

impl NamedRateWindow {
    pub fn new(id: impl Into<String>, title: impl Into<String>, window: RateWindow) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            window,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostSnapshot {
    pub balance: f64,
    pub currency: String,
    pub label: String,
    pub limit: Option<f64>,
}

impl CostSnapshot {
    pub fn new(balance: f64, currency: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            balance,
            currency: currency.into(),
            label: label.into(),
            limit: None,
        }
    }

    pub fn with_limit(mut self, limit: f64) -> Self {
        self.limit = Some(limit);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageSnapshot {
    pub primary: RateWindow,
    pub secondary: Option<RateWindow>,
    pub model_specific: Option<RateWindow>,
    pub extra_rate_windows: Vec<NamedRateWindow>,
    pub login_method: Option<String>,
    pub email: Option<String>,
    pub updated_at: DateTime<Utc>,
}

impl UsageSnapshot {
    pub fn new(primary: RateWindow) -> Self {
        Self {
            primary,
            secondary: None,
            model_specific: None,
            extra_rate_windows: Vec::new(),
            login_method: None,
            email: None,
            updated_at: Utc::now(),
        }
    }

    pub fn with_secondary(mut self, secondary: RateWindow) -> Self {
        self.secondary = Some(secondary);
        self
    }

    pub fn with_model_specific(mut self, model_specific: RateWindow) -> Self {
        self.model_specific = Some(model_specific);
        self
    }

    pub fn with_extra_rate_window(
        mut self,
        id: impl Into<String>,
        title: impl Into<String>,
        window: RateWindow,
    ) -> Self {
        self.extra_rate_windows.push(NamedRateWindow::new(id, title, window));
        self
    }

    pub fn with_login_method(mut self, login_method: impl Into<String>) -> Self {
        self.login_method = Some(login_method.into());
        self
    }

    pub fn with_email(mut self, email: impl Into<String>) -> Self {
        self.email = Some(email.into());
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderFetchResult {
    pub usage: UsageSnapshot,
    pub source: String,
    pub cost: Option<CostSnapshot>,
}

impl ProviderFetchResult {
    pub fn new(usage: UsageSnapshot, source: impl Into<String>) -> Self {
        Self {
            usage,
            source: source.into(),
            cost: None,
        }
    }

    pub fn with_cost(mut self, cost: CostSnapshot) -> Self {
        self.cost = Some(cost);
        self
    }
}

#[async_trait]
pub trait Provider: Send + Sync {
    fn id(&self) -> ProviderId;
    fn metadata(&self) -> &ProviderMetadata;
    async fn fetch_usage(&self, ctx: &FetchContext) -> Result<ProviderFetchResult, ProviderError>;
    fn available_sources(&self) -> Vec<SourceMode>;
    fn supports_oauth(&self) -> bool {
        false
    }
    fn supports_web(&self) -> bool {
        false
    }
    fn supports_cli(&self) -> bool {
        false
    }
    fn detect_version(&self) -> Option<String> {
        None
    }
}
