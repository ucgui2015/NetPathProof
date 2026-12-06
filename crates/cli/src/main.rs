//! `npp`: NetPathProof on the command line.
//!
//! The cheapest client to build and the first one to prove the report is useful. It runs on Windows,
//! macOS and Linux with no runtime dependencies, which also makes it the fallback where the graphical
//! client cannot be installed.

use clap::{Parser, Subcommand};
use npp_core::check::{Check, Preview};
use npp_core::config::pick;
use npp_core::envelope::TrustedKeys;
use npp_core::i18n::{self, Catalog};
use npp_core::report::{ClientInfo, Report, Status};
use npp_core::runner::{self, Progress};
use npp_core::{netenv, summary, CoreError};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

#[derive(Parser)]
#[command(name = "npp", version, about = "NetPathProof network checks")]
struct Cli {
    /// Language for messages, for example en, zh-Hans, ru, fa, ar. Defaults to the system language.
    #[arg(long, global = true)]
    lang: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show who requests a check and what it does, without running it
    Inspect {
        /// Check code or link
        input: String,
    },
    /// Run a check requested by a service
    Run {
        /// Check code or link
        input: String,
        /// Start without asking for confirmation
        #[arg(long)]
        yes: bool,
        /// Write the full report (JSON) to this file
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Run the free basic check against preset targets
    Basic {
        /// Preset set to use
        #[arg(long, default_value = "global-basic")]
        set: String,
        /// Write the full report (JSON) to this file
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// List supported languages
    Locales,
}

fn system_locale(explicit: Option<&str>) -> &'static str {
    if let Some(l) = explicit {
        return i18n::negotiate(&[l]);
    }
    // TODO(platform): on Windows read the user's UI language instead of POSIX variables.
    let vars: Vec<String> = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .filter(|v| !v.is_empty())
        .collect();
    let refs: Vec<&str> = vars.iter().map(String::as_str).collect();
    i18n::negotiate(&refs)
}

fn print_preview(c: &Catalog, preview: &Preview) {
    println!("{}", c.t("consent.title"));
    println!();
    if let Some(issuer) = &preview.issuer {
        println!(
            "{}: {}",
            c.t("consent.requester"),
            pick(&issuer.name, c.locale())
        );
    }
    if let Some(title) = &preview.title {
        println!("{}", pick(title, c.locale()));
    }
    if let Some(purpose) = &preview.purpose {
        println!("{}: {}", c.t("consent.purpose"), pick(purpose, c.locale()));
    }
    if let Some(exp) = preview.expires_at {
        println!(
            "{}: {} UTC",
            c.t("consent.expires"),
            summary::utc_string(exp * 1000)
        );
    }
    println!();
    println!("{}:", c.t("consent.tests"));
    for task in &preview.tasks {
        println!("  - {} {}", c.task_name(&task.kind), task.target);
    }
    println!();
    println!("{}:", c.t("consent.data_title"));
    for key in [
        "consent.data_results",
        "consent.data_env",
        "consent.data_device",
        "consent.data_none",
    ] {
        println!("  - {}", c.t(key));
    }
    println!();
    match &preview.report_email {
        Some(email) => {
            println!("{}: {}", c.t("consent.recipient"), email);
            println!("{}", c.t("consent.recipient_note"));
        }
        None => println!("{}", c.t("result.local_only")),
    }
    println!();
    println!("{}", c.t("consent.safety"));
}

fn confirm(c: &Catalog) -> bool {
    print!("\n{} [y/N] ", c.t("consent.agree"));
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().lock().read_line(&mut line).is_err() {
        return false;
    }
    matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn execute(c: &Catalog, check: &Check) -> Report {
    println!("\n{}", c.t("run.title"));
    let total = check.tasks.len();
    let client = ClientInfo::new("npp-cli", env!("CARGO_PKG_VERSION"), c.locale());
    // TODO(platform): collect network type and proxy state. Until then the report says "unknown".
    let environment = netenv::observe();
    runner::run(
        check,
        client,
        environment,
        &AtomicBool::new(false),
        &mut |p| match p {
            Progress::TaskStarted { index } => {
                let task = &check.preview.tasks[index];
                let (current, of) = ((index + 1).to_string(), total.to_string());
                let step = c.format(
                    "run.step",
                    &[("current", current.as_str()), ("total", of.as_str())],
                );
                print!(
                    "  {}  {} {} ... ",
                    step,
                    c.task_name(&task.kind),
                    task.target
                );
                let _ = io::stdout().flush();
            }
            Progress::TaskFinished { result } => {
                let status = c.t(&format!("status.{}", result.status.as_str()));
                match &result.error {
                    Some(e) => println!("{} ({})", status, c.error(&e.code)),
                    None => println!("{}", status),
                }
            }
        },
    )
}

fn finish(
    c: &Catalog,
    check: &Check,
    report: &Report,
    out: Option<PathBuf>,
) -> Result<ExitCode, CoreError> {
    println!(
        "\n{}",
        summary::render(report, Some(&check.preview), c.locale())
    );
    if let Some(path) = out {
        let json = serde_json::to_string_pretty(report)
            .map_err(|e| CoreError::with_detail("io.failed", e.to_string()))?;
        std::fs::write(&path, json)
            .map_err(|e| CoreError::with_detail("io.failed", e.to_string()))?;
        println!("\n{}: {}", c.t("result.export"), path.display());
    }
    if let Some(email) = &check.preview.report_email {
        println!("{}: {}", c.t("consent.recipient"), email);
    }
    // Exit code 1 tells scripts that at least one check found a problem.
    let problems = report.results.iter().any(|r| r.status == Status::Failed);
    Ok(if problems {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn open(input: &str) -> Result<Check, CoreError> {
    Check::from_input(input, &TrustedKeys::builtin(), npp_core::now_unix())
}

fn run(cli: Cli, c: &Catalog) -> Result<ExitCode, CoreError> {
    match cli.command {
        Command::Locales => {
            for code in i18n::supported() {
                println!("{}{}", code, if i18n::is_rtl(code) { " (rtl)" } else { "" });
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Inspect { input } => {
            print_preview(c, &open(&input)?.preview);
            Ok(ExitCode::SUCCESS)
        }
        Command::Run { input, yes, out } => {
            let check = open(&input)?;
            print_preview(c, &check.preview);
            if !yes && !confirm(c) {
                return Ok(ExitCode::from(2));
            }
            let report = execute(c, &check);
            finish(c, &check, &report, out)
        }
        Command::Basic { set, out } => {
            let check = Check::from_preset(&set)?;
            let report = execute(c, &check);
            finish(c, &check, &report, out)
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let c = i18n::catalog(system_locale(cli.lang.as_deref()));
    if TrustedKeys::includes_dev_key() {
        eprintln!("warning: this build trusts the public test key. Do not distribute it.");
    } else if TrustedKeys::builtin().is_empty() {
        eprintln!("note: this build has no platform keys yet. Only the basic check works. Build with --features dev-keys to try signed checks.");
    }
    match run(cli, &c) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{}", c.error(&e.code));
            if let Some(detail) = &e.detail {
                eprintln!("  {}", detail);
            }
            ExitCode::from(2)
        }
    }
}
