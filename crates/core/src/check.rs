//! A check ready to be shown to the user and then run.
//!
//! `Preview` is everything the consent screen shows. For a paid check every field of it comes from the
//! signed configuration, so the shell never has to trust anything it was handed by its own UI layer.

use crate::config::{Config, Issuer, LocalizedText, ParsedTask};
use crate::envelope::{self, Input, TrustedKeys};
use crate::error::{codes, CoreError};
use crate::presets;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskPreview {
    pub index: usize,
    pub kind: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preview {
    pub config_id: Option<String>,
    pub preset_id: Option<String>,
    pub issuer: Option<Issuer>,
    pub purpose: Option<LocalizedText>,
    /// Name of the preset set, for free checks.
    pub title: Option<LocalizedText>,
    pub report_email: Option<String>,
    /// Unix seconds.
    pub expires_at: Option<u64>,
    pub tasks: Vec<TaskPreview>,
}

#[derive(Debug, Clone)]
pub struct Check {
    pub preview: Preview,
    pub tasks: Vec<ParsedTask>,
}

fn previews(tasks: &[ParsedTask]) -> Vec<TaskPreview> {
    tasks
        .iter()
        .enumerate()
        .map(|(index, t)| match t {
            ParsedTask::Known(task) => TaskPreview {
                index,
                kind: task.kind().to_string(),
                target: task.target(),
            },
            ParsedTask::Unknown { kind, target } => TaskPreview {
                index,
                kind: kind.clone(),
                target: target.clone(),
            },
        })
        .collect()
}

impl Check {
    /// From a configuration that `envelope::open` has already verified.
    pub fn from_config(config: &Config) -> Result<Check, CoreError> {
        let tasks = config.parsed_tasks()?;
        Ok(Check {
            preview: Preview {
                config_id: Some(config.id.clone()),
                preset_id: None,
                issuer: Some(config.issuer.clone()),
                purpose: config.purpose.clone(),
                title: None,
                report_email: Some(config.report.email.clone()),
                expires_at: Some(config.exp),
                tasks: previews(&tasks),
            },
            tasks,
        })
    }

    /// The free basic check for a preset set.
    pub fn from_preset(set_id: &str) -> Result<Check, CoreError> {
        let set = presets::find(set_id)?;
        let tasks: Vec<ParsedTask> = set.tasks().into_iter().map(ParsedTask::Known).collect();
        Ok(Check {
            preview: Preview {
                config_id: None,
                preset_id: Some(set.id.clone()),
                issuer: None,
                purpose: None,
                title: Some(set.name.clone()),
                report_email: None,
                expires_at: None,
                tasks: previews(&tasks),
            },
            tasks,
        })
    }

    /// From what the user typed, pasted or scanned.
    ///
    /// The link form is handled entirely offline. The short-code form needs the platform, which is not
    /// wired up yet: it reports `code.platform_unavailable`, and the message tells the user to ask for a link.
    pub fn from_input(input: &str, keys: &TrustedKeys, now_unix: u64) -> Result<Check, CoreError> {
        match envelope::parse_input(input)? {
            Input::Link { blob, code } => {
                Check::from_config(&envelope::open(&blob, &code, keys, now_unix)?)
            }
            Input::ShortCode(_code) => {
                // TODO(platform): POST /v1/redeem with code.derive().lookup_id, then envelope::open the blob.
                Err(CoreError::new(codes::CODE_PLATFORM_UNAVAILABLE))
            }
        }
    }
}
