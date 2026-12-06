//! NetPathProof shared core.
//!
//! One implementation of everything that must behave the same on every platform:
//! check-code handling, signature verification, target policy, probes and reports.
//! Shells (the Tauri client, the CLI) provide the user interface and platform services.
//!
//! The core is synchronous and has no async runtime. See `docs/architecture.md`.

pub mod check;
pub mod code;
pub mod config;
pub mod envelope;
pub mod error;
pub mod i18n;
pub mod netenv;
pub mod policy;
pub mod presets;
pub mod probe;
pub mod report;
pub mod runner;
pub mod summary;

pub use check::{Check, Preview};
pub use error::CoreError;
pub use report::Report;

use std::time::{SystemTime, UNIX_EPOCH};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Seconds since the Unix epoch.
pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Platform name as used in reports. See `spec/report-v1.md`.
pub fn platform() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_env = "ohos") {
        "harmonyos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    }
}
