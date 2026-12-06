//! Errors cross every boundary as a stable code plus optional technical detail.
//! The code is what gets translated; the detail is for logs and reports and is never translated.
//! The list of codes is in `spec/report-v1.md`.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreError {
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl CoreError {
    pub fn new(code: &str) -> Self {
        CoreError {
            code: code.to_string(),
            detail: None,
        }
    }

    pub fn with_detail(code: &str, detail: impl Into<String>) -> Self {
        CoreError {
            code: code.to_string(),
            detail: Some(detail.into()),
        }
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.detail {
            Some(d) => write!(f, "{} ({})", self.code, d),
            None => write!(f, "{}", self.code),
        }
    }
}

impl std::error::Error for CoreError {}

pub mod codes {
    pub const CODE_INVALID_FORMAT: &str = "code.invalid_format";
    pub const CODE_DECRYPT_FAILED: &str = "code.decrypt_failed";
    pub const CODE_UNKNOWN_KEY: &str = "code.unknown_key";
    pub const CODE_BAD_SIGNATURE: &str = "code.bad_signature";
    pub const CODE_EXPIRED: &str = "code.expired";
    pub const CODE_NOT_FOUND: &str = "code.not_found";
    pub const CODE_ALREADY_USED: &str = "code.already_used";
    pub const CODE_PLATFORM_UNAVAILABLE: &str = "code.platform_unavailable";
    pub const CONFIG_INVALID: &str = "config.invalid";
    pub const POLICY_FORBIDDEN_TARGET: &str = "policy.forbidden_target";
    pub const TASK_UNKNOWN_KIND: &str = "task.unknown_kind";
    pub const TASK_NOT_IMPLEMENTED: &str = "task.not_implemented";
    pub const TASK_UNSUPPORTED_PLATFORM: &str = "task.unsupported_platform";
    pub const TASK_CANCELLED: &str = "task.cancelled";
    pub const DNS_NO_RECORDS: &str = "dns.no_records";
    pub const DNS_FAILED: &str = "dns.failed";
    pub const TCP_TIMEOUT: &str = "tcp.timeout";
    pub const TCP_REFUSED: &str = "tcp.refused";
    pub const TCP_UNREACHABLE: &str = "tcp.unreachable";
    pub const TCP_FAILED: &str = "tcp.failed";
}
