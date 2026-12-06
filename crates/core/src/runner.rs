//! Runs the tasks of a check in order and builds the report.

use crate::check::Check;
use crate::config::ParsedTask;
use crate::error::{codes, CoreError};
use crate::netenv;
use crate::policy;
use crate::probe::{self, Outcome};
use crate::report::{ClientInfo, Environment, Report, Status, TaskResult};
use std::sync::atomic::{AtomicBool, Ordering};

pub enum Progress<'a> {
    TaskStarted { index: usize },
    TaskFinished { result: &'a TaskResult },
}

fn run_one(task: &ParsedTask) -> Outcome {
    match task {
        ParsedTask::Unknown { .. } => Outcome::unsupported(codes::TASK_UNKNOWN_KIND),
        ParsedTask::Known(task) => match policy::check_task(task) {
            // Forbidden targets are reported, and no packet is sent.
            Err(e) => Outcome::failed(e, None),
            Ok(()) => probe::run(task),
        },
    }
}

/// Runs every task. `cancel` is checked between tasks; the remaining ones are reported as skipped.
pub fn run(
    check: &Check,
    client: ClientInfo,
    mut environment: Environment,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(Progress<'_>),
) -> Report {
    let started_at = crate::now_ms();
    let mut results = Vec::with_capacity(check.tasks.len());
    for (index, (task, preview)) in check.tasks.iter().zip(&check.preview.tasks).enumerate() {
        let task_started = crate::now_ms();
        let outcome = if cancel.load(Ordering::Relaxed) {
            Outcome {
                status: Status::Skipped,
                error: Some(CoreError::new(codes::TASK_CANCELLED)),
                data: None,
            }
        } else {
            on_progress(Progress::TaskStarted { index });
            run_one(task)
        };
        let result = TaskResult {
            index,
            kind: preview.kind.clone(),
            target: preview.target.clone(),
            status: outcome.status,
            error: outcome.error,
            started_at: task_started,
            duration_ms: crate::now_ms().saturating_sub(task_started),
            data: outcome.data,
        };
        on_progress(Progress::TaskFinished { result: &result });
        results.push(result);
    }
    // Read-only: note whether the results show a VPN or proxy in the path.
    netenv::refine(&mut environment, &results);
    Report {
        v: 1,
        config_id: check.preview.config_id.clone(),
        preset_id: check.preview.preset_id.clone(),
        issuer_id: check.preview.issuer.as_ref().map(|i| i.id.clone()),
        started_at,
        finished_at: crate::now_ms(),
        client,
        environment,
        results,
    }
}
