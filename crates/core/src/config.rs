//! Check configuration model. See `spec/check-code-v1.md` section 6.

use crate::error::{codes, CoreError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Locale code to text. Supplied by the service provider and covered by the signature.
pub type LocalizedText = BTreeMap<String, String>;

pub const MAX_PAYLOAD_BYTES: usize = 16384;
pub const MAX_TASKS: usize = 32;
pub const MAX_TEXT_CHARS: usize = 200;
pub const MAX_COUNT: u32 = 20;
pub const TIMEOUT_MS_RANGE: (u32, u32) = (500, 30000);
pub const MAX_HOPS: u32 = 64;
pub const MAX_DURATION_S: u32 = 600;
pub const MAX_TRANSFER_BYTES: u64 = 50 * 1024 * 1024;
/// A configuration may be dated slightly in the future to allow for clock differences.
pub const CLOCK_SKEW_S: u64 = 600;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub v: u32,
    pub id: String,
    pub iat: u64,
    pub exp: u64,
    pub issuer: Issuer,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<LocalizedText>,
    pub report: ReportTo,
    /// Kept as raw JSON so that a task kind this build does not know cannot break the whole configuration.
    pub tasks: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Issuer {
    pub id: String,
    pub name: LocalizedText,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportTo {
    pub email: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enc_pubkey: Option<String>,
}

fn default_count_tcp() -> u32 {
    3
}
fn default_timeout_ms() -> u32 {
    5000
}
fn default_port_tls() -> u16 {
    443
}
fn default_count_ping() -> u32 {
    10
}
fn default_max_hops() -> u32 {
    30
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Task {
    Dns {
        host: String,
    },
    Tcp {
        host: String,
        port: u16,
        #[serde(default = "default_count_tcp")]
        count: u32,
        #[serde(default = "default_timeout_ms")]
        timeout_ms: u32,
    },
    Tls {
        host: String,
        #[serde(default = "default_port_tls")]
        port: u16,
        #[serde(default)]
        sni: Option<String>,
    },
    Ping {
        host: String,
        #[serde(default = "default_count_ping")]
        count: u32,
    },
    Trace {
        host: String,
        #[serde(default = "default_max_hops")]
        max_hops: u32,
    },
    Http {
        url: String,
    },
    Transfer {
        url: String,
        bytes: u64,
    },
    Keepalive {
        host: String,
        port: u16,
        duration_s: u32,
    },
}

pub const KNOWN_KINDS: &[&str] = &[
    "dns",
    "tcp",
    "tls",
    "ping",
    "trace",
    "http",
    "transfer",
    "keepalive",
];

/// A task as this build understands it.
#[derive(Debug, Clone, PartialEq)]
pub enum ParsedTask {
    Known(Task),
    /// A kind from a newer specification. Reported as unsupported; the rest of the check still runs.
    Unknown {
        kind: String,
        target: String,
    },
}

fn invalid(detail: impl Into<String>) -> CoreError {
    CoreError::with_detail(codes::CONFIG_INVALID, detail)
}

impl Task {
    pub fn kind(&self) -> &'static str {
        match self {
            Task::Dns { .. } => "dns",
            Task::Tcp { .. } => "tcp",
            Task::Tls { .. } => "tls",
            Task::Ping { .. } => "ping",
            Task::Trace { .. } => "trace",
            Task::Http { .. } => "http",
            Task::Transfer { .. } => "transfer",
            Task::Keepalive { .. } => "keepalive",
        }
    }

    /// Short form of the target for display and for the report.
    pub fn target(&self) -> String {
        match self {
            Task::Dns { host } | Task::Ping { host, .. } | Task::Trace { host, .. } => host.clone(),
            Task::Tcp { host, port, .. }
            | Task::Tls { host, port, .. }
            | Task::Keepalive { host, port, .. } => {
                format!("{}:{}", host, port)
            }
            Task::Http { url } | Task::Transfer { url, .. } => url.clone(),
        }
    }

    fn check_limits(&self) -> Result<(), String> {
        let within = |x: u32, min: u32, max: u32, name: &str| {
            if x < min || x > max {
                Err(format!("{} out of range", name))
            } else {
                Ok(())
            }
        };
        let port_ok = |p: u16| {
            if p == 0 {
                Err("port out of range".to_string())
            } else {
                Ok(())
            }
        };
        match self {
            Task::Dns { .. } | Task::Http { .. } => Ok(()),
            Task::Tcp {
                port,
                count,
                timeout_ms,
                ..
            } => {
                port_ok(*port)?;
                within(*count, 1, MAX_COUNT, "count")?;
                within(
                    *timeout_ms,
                    TIMEOUT_MS_RANGE.0,
                    TIMEOUT_MS_RANGE.1,
                    "timeout_ms",
                )
            }
            Task::Tls { port, .. } => port_ok(*port),
            Task::Ping { count, .. } => within(*count, 1, MAX_COUNT, "count"),
            Task::Trace { max_hops, .. } => within(*max_hops, 1, MAX_HOPS, "max_hops"),
            Task::Transfer { bytes, .. } => {
                if *bytes == 0 || *bytes > MAX_TRANSFER_BYTES {
                    Err("bytes out of range".to_string())
                } else {
                    Ok(())
                }
            }
            Task::Keepalive {
                port, duration_s, ..
            } => {
                port_ok(*port)?;
                within(*duration_s, 1, MAX_DURATION_S, "duration_s")
            }
        }
    }
}

fn check_text(text: &LocalizedText, name: &str) -> Result<(), CoreError> {
    if text.is_empty() {
        return Err(invalid(format!("{}: needs at least one language", name)));
    }
    for (lang, s) in text {
        let n = s.chars().count();
        if n == 0 || n > MAX_TEXT_CHARS {
            return Err(invalid(format!(
                "{}.{}: must be 1..{} characters",
                name, lang, MAX_TEXT_CHARS
            )));
        }
    }
    Ok(())
}

/// Picks text for a locale: the locale itself, its language, English, then anything.
pub fn pick<'a>(text: &'a LocalizedText, locale: &str) -> &'a str {
    let lang = locale.split('-').next().unwrap_or(locale);
    text.get(locale)
        .or_else(|| text.get(lang))
        .or_else(|| text.get("en"))
        .or_else(|| text.values().next())
        .map(String::as_str)
        .unwrap_or("")
}

impl Config {
    /// Parses the tasks. An invalid task of a known kind makes the whole configuration invalid;
    /// a task of an unknown kind does not.
    pub fn parsed_tasks(&self) -> Result<Vec<ParsedTask>, CoreError> {
        let mut out = Vec::with_capacity(self.tasks.len());
        for (i, raw) in self.tasks.iter().enumerate() {
            let kind = raw
                .get("kind")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid(format!("tasks[{}].kind: missing", i)))?;
            if !KNOWN_KINDS.contains(&kind) {
                let target = raw
                    .get("host")
                    .or_else(|| raw.get("url"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                out.push(ParsedTask::Unknown {
                    kind: kind.to_string(),
                    target,
                });
                continue;
            }
            let task: Task = serde_json::from_value(raw.clone())
                .map_err(|e| invalid(format!("tasks[{}]: {}", i, e)))?;
            task.check_limits()
                .map_err(|e| invalid(format!("tasks[{}]: {}", i, e)))?;
            out.push(ParsedTask::Known(task));
        }
        Ok(out)
    }

    /// Steps 6 and 7 of `spec/check-code-v1.md` section 7. Target policy is checked per task at run time.
    pub fn validate(&self, now_unix: u64) -> Result<(), CoreError> {
        if self.v != 1 {
            return Err(invalid("v: must be 1"));
        }
        if self.id.is_empty() || self.id.len() > 64 {
            return Err(invalid("id: 1..64 characters"));
        }
        if self.issuer.id.is_empty() || self.issuer.id.len() > 64 {
            return Err(invalid("issuer.id: 1..64 characters"));
        }
        check_text(&self.issuer.name, "issuer.name")?;
        if let Some(p) = &self.purpose {
            check_text(p, "purpose")?;
        }
        let email = &self.report.email;
        let at = email.find('@');
        let plausible = email.len() <= 254
            && !email.chars().any(char::is_whitespace)
            && matches!(at, Some(i) if i > 0 && email[i + 1..].contains('.') && !email[i + 1..].contains('@'));
        if !plausible {
            return Err(invalid("report.email: not an email address"));
        }
        if self.tasks.is_empty() || self.tasks.len() > MAX_TASKS {
            return Err(invalid(format!("tasks: 1..{} items", MAX_TASKS)));
        }
        self.parsed_tasks()?;
        if self.exp <= self.iat {
            return Err(invalid("exp: must be after iat"));
        }
        if self.exp <= now_unix {
            return Err(CoreError::new(codes::CODE_EXPIRED));
        }
        if self.iat > now_unix + CLOCK_SKEW_S {
            return Err(invalid("iat: in the future"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Config {
        serde_json::from_value(json!({
            "v": 1, "id": "c_1", "iat": 1000, "exp": 2000,
            "issuer": { "id": "sp", "name": { "en": "Example", "zh-Hans": "示例" } },
            "report": { "email": "ops@example.com" },
            "tasks": [
                { "kind": "dns", "host": "example.com" },
                { "kind": "tcp", "host": "example.com", "port": 443 },
                { "kind": "from_the_future", "host": "example.com", "extra": 1 }
            ]
        }))
        .unwrap()
    }

    #[test]
    fn defaults_and_unknown_kinds() {
        let c = sample();
        c.validate(1500).unwrap();
        let tasks = c.parsed_tasks().unwrap();
        assert_eq!(
            tasks[1],
            ParsedTask::Known(Task::Tcp {
                host: "example.com".into(),
                port: 443,
                count: 3,
                timeout_ms: 5000
            })
        );
        assert_eq!(
            tasks[2],
            ParsedTask::Unknown {
                kind: "from_the_future".into(),
                target: "example.com".into()
            }
        );
    }

    #[test]
    fn expiry_and_limits() {
        let c = sample();
        assert_eq!(c.validate(2000).unwrap_err().code, codes::CODE_EXPIRED);
        assert_eq!(c.validate(100).unwrap_err().code, codes::CONFIG_INVALID);

        let mut bad = sample();
        bad.tasks
            .push(json!({ "kind": "tcp", "host": "example.com", "port": 443, "count": 21 }));
        assert_eq!(bad.validate(1500).unwrap_err().code, codes::CONFIG_INVALID);

        let mut bad = sample();
        bad.tasks
            .push(json!({ "kind": "tcp", "host": "example.com" }));
        assert_eq!(bad.validate(1500).unwrap_err().code, codes::CONFIG_INVALID);

        let mut bad = sample();
        bad.report.email = "nobody".into();
        assert_eq!(bad.validate(1500).unwrap_err().code, codes::CONFIG_INVALID);

        let mut bad = sample();
        bad.tasks.clear();
        assert_eq!(bad.validate(1500).unwrap_err().code, codes::CONFIG_INVALID);
    }

    #[test]
    fn text_selection() {
        let c = sample();
        assert_eq!(pick(&c.issuer.name, "zh-Hans"), "示例");
        assert_eq!(pick(&c.issuer.name, "ru"), "Example");
        let mut only_ru = LocalizedText::new();
        only_ru.insert("ru".into(), "Пример".into());
        assert_eq!(pick(&only_ru, "ja"), "Пример");
        assert_eq!(pick(&only_ru, "ru-KZ"), "Пример");
    }
}
