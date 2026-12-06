//! Tauri shell around `npp-core`.
//!
//! The web UI is treated as untrusted input. It hands over what the user typed, and every command
//! verifies from scratch: `run_check` opens and verifies the check code again instead of accepting a
//! configuration from the UI, so nothing the UI layer says can change what gets probed.

use npp_core::check::{Check, Preview};
use npp_core::envelope::TrustedKeys;
use npp_core::error::CoreError;
use npp_core::report::{ClientInfo, Report, TaskResult};
use npp_core::runner::{self, Progress};
use npp_core::{i18n, netenv, summary};
use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicBool;
use tauri::ipc::Channel;
use tauri::Manager;

#[derive(Serialize)]
struct AppInfo {
    app_version: &'static str,
    core_version: &'static str,
    platform: &'static str,
}

/// `{"input": "..."}` or `{"preset": "..."}`.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RunRequest {
    Input(String),
    Preset(String),
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ProgressEvent {
    TaskStarted { index: usize },
    TaskFinished { result: TaskResult },
}

fn open(request: &RunRequest) -> Result<Check, CoreError> {
    match request {
        RunRequest::Input(input) => {
            Check::from_input(input, &TrustedKeys::builtin(), npp_core::now_unix())
        }
        RunRequest::Preset(id) => Check::from_preset(id),
    }
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        app_version: env!("CARGO_PKG_VERSION"),
        core_version: npp_core::VERSION,
        platform: npp_core::platform(),
    }
}

#[tauri::command]
fn inspect(input: String) -> Result<Preview, CoreError> {
    Ok(open(&RunRequest::Input(input))?.preview)
}

#[tauri::command]
fn inspect_preset(id: String) -> Result<Preview, CoreError> {
    Ok(open(&RunRequest::Preset(id))?.preview)
}

/// Runs off the main thread: the core is synchronous and a check can take minutes.
#[tauri::command(async)]
fn run_check(
    request: RunRequest,
    locale: String,
    on_progress: Channel<ProgressEvent>,
) -> Result<Report, CoreError> {
    let check = open(&request)?;
    let client = ClientInfo::new(
        "npp-client",
        env!("CARGO_PKG_VERSION"),
        i18n::negotiate(&[locale.as_str()]),
    );
    // TODO(platform): collect network type, carrier and proxy state per platform.
    let environment = netenv::observe();
    // TODO: wire a cancel command to this flag.
    let cancel = AtomicBool::new(false);
    let report = runner::run(&check, client, environment, &cancel, &mut |progress| {
        let event = match progress {
            Progress::TaskStarted { index } => ProgressEvent::TaskStarted { index },
            Progress::TaskFinished { result } => ProgressEvent::TaskFinished {
                result: result.clone(),
            },
        };
        // A closed channel only means the window went away. The check still finishes.
        let _ = on_progress.send(event);
    });
    Ok(report)
}

#[tauri::command]
fn render_summary(report: Report, preview: Preview, locale: String) -> String {
    summary::render(&report, Some(&preview), &locale)
}

/// Writes the report as JSON and returns the path, so the UI can tell the user where it went.
#[tauri::command]
fn save_report(app: tauri::AppHandle, report: Report) -> Result<String, CoreError> {
    let io_error = |e: String| CoreError::with_detail("io.failed", e);
    let path = app.path();
    let dir = path
        .download_dir()
        .or_else(|_| path.document_dir())
        .or_else(|_| path.app_data_dir())
        .map_err(|e| io_error(e.to_string()))?;
    std::fs::create_dir_all(&dir).map_err(|e| io_error(e.to_string()))?;
    let file = dir.join(format!("netpathproof-report-{}.json", report.started_at));
    let json = serde_json::to_string_pretty(&report).map_err(|e| io_error(e.to_string()))?;
    std::fs::write(&file, json).map_err(|e| io_error(e.to_string()))?;
    Ok(file.display().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            app_info,
            inspect,
            inspect_preset,
            run_check,
            render_summary,
            save_report
        ])
        .run(tauri::generate_context!())
        .expect("error while running the NetPathProof client");
}
