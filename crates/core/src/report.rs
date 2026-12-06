//! Report model. See `spec/report-v1.md`.
//! A report holds data and stable codes only. Sentences are produced at display time, per locale.

use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub v: u32,
    pub config_id: Option<String>,
    pub preset_id: Option<String>,
    pub issuer_id: Option<String>,
    /// Unix milliseconds.
    pub started_at: u64,
    pub finished_at: u64,
    pub client: ClientInfo,
    pub environment: Environment,
    pub results: Vec<TaskResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientInfo {
    pub app: String,
    pub app_version: String,
    pub core_version: String,
    pub platform: String,
    pub os_version: Option<String>,
    pub locale: String,
}

impl ClientInfo {
    pub fn new(app: &str, app_version: &str, locale: &str) -> Self {
        ClientInfo {
            app: app.to_string(),
            app_version: app_version.to_string(),
            core_version: crate::VERSION.to_string(),
            platform: crate::platform().to_string(),
            os_version: None,
            locale: locale.to_string(),
        }
    }
}

/// Network environment. Collected read-only: `netenv::observe` gives the portable part, shells add
/// what their platform interfaces report, and the runner adds what the results themselves show.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Environment {
    /// `wifi`, `cellular`, `ethernet`, `other` or `unknown`.
    pub network_type: String,
    pub carrier: Option<String>,
    /// `none`, `system_proxy`, `vpn` or `unknown`.
    pub proxy: String,
    /// Why `proxy` has its value. Signal names from `netenv`; never an address or a credential.
    #[serde(default)]
    pub proxy_signals: Vec<String>,
    pub public_ip: Option<String>,
}

impl Default for Environment {
    fn default() -> Self {
        Environment {
            network_type: "unknown".into(),
            carrier: None,
            proxy: "unknown".into(),
            proxy_signals: Vec::new(),
            public_ip: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Completed, nothing wrong found.
    Ok,
    /// Completed and found a problem, or the target is forbidden by policy.
    Failed,
    /// This client cannot run the task. The reason is in `error.code`.
    Unsupported,
    /// Not run, for example because the user stopped the check.
    Skipped,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Failed => "failed",
            Status::Unsupported => "unsupported",
            Status::Skipped => "skipped",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskResult {
    pub index: usize,
    pub kind: String,
    pub target: String,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<CoreError>,
    /// Unix milliseconds.
    pub started_at: u64,
    pub duration_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}
