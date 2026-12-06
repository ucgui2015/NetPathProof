//! Probes. Each one takes a task and returns an outcome; none of them decides policy.
//! The capability matrix is in `docs/architecture.md` section 8.

pub mod dns;
pub mod tcp;

use crate::config::Task;
use crate::error::{codes, CoreError};
use crate::report::Status;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Outcome {
    pub status: Status,
    pub error: Option<CoreError>,
    pub data: Option<Value>,
}

impl Outcome {
    pub fn ok(data: Value) -> Self {
        Outcome {
            status: Status::Ok,
            error: None,
            data: Some(data),
        }
    }

    pub fn failed(error: CoreError, data: Option<Value>) -> Self {
        Outcome {
            status: Status::Failed,
            error: Some(error),
            data,
        }
    }

    pub fn unsupported(code: &str) -> Self {
        Outcome {
            status: Status::Unsupported,
            error: Some(CoreError::new(code)),
            data: None,
        }
    }
}

/// Runs one task. The caller has already applied the target policy to the task as written.
pub fn run(task: &Task) -> Outcome {
    match task {
        Task::Dns { host } => dns::run(host),
        Task::Tcp {
            host,
            port,
            count,
            timeout_ms,
        } => tcp::run(host, *port, *count, *timeout_ms),
        // Planned. Until a probe exists the report says so explicitly instead of leaving a gap.
        Task::Tls { .. }
        | Task::Ping { .. }
        | Task::Trace { .. }
        | Task::Http { .. }
        | Task::Transfer { .. }
        | Task::Keepalive { .. } => Outcome::unsupported(codes::TASK_NOT_IMPLEMENTED),
    }
}
