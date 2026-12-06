//! Preset targets for the free basic check. The list ships inside the client: see `presets/`.

use crate::config::{LocalizedText, Task};
use crate::error::{codes, CoreError};
use serde::Deserialize;

const EMBEDDED: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../presets/targets-v1.json"
));

#[derive(Debug, Clone, Deserialize)]
struct File {
    v: u32,
    sets: Vec<Set>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Set {
    pub id: String,
    pub name: LocalizedText,
    pub targets: Vec<Target>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Target {
    pub id: String,
    pub host: String,
    pub port: u16,
}

pub fn sets() -> Result<Vec<Set>, CoreError> {
    let file: File = serde_json::from_str(EMBEDDED)
        .map_err(|e| CoreError::with_detail(codes::CONFIG_INVALID, format!("presets: {}", e)))?;
    if file.v != 1 {
        return Err(CoreError::with_detail(
            codes::CONFIG_INVALID,
            "presets: unsupported version",
        ));
    }
    Ok(file.sets)
}

pub fn find(id: &str) -> Result<Set, CoreError> {
    sets()?.into_iter().find(|s| s.id == id).ok_or_else(|| {
        CoreError::with_detail(codes::CONFIG_INVALID, format!("presets: no set {}", id))
    })
}

impl Set {
    /// A name lookup and a connection check per target.
    pub fn tasks(&self) -> Vec<Task> {
        self.targets
            .iter()
            .flat_map(|t| {
                [
                    Task::Dns {
                        host: t.host.clone(),
                    },
                    Task::Tcp {
                        host: t.host.clone(),
                        port: t.port,
                        count: 3,
                        timeout_ms: 5000,
                    },
                ]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::check_task;

    #[test]
    fn embedded_presets_parse_and_pass_policy() {
        let all = sets().unwrap();
        assert!(!all.is_empty());
        for set in &all {
            assert!(set.name.contains_key("en"));
            for task in set.tasks() {
                check_task(&task).unwrap();
            }
        }
        assert!(find("global-basic").is_ok());
        assert!(find("no-such-set").is_err());
    }
}
