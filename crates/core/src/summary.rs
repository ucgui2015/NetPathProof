//! Plain-text summary of a report in one locale. Used for the mail body and for the CLI.
//! The report file itself stays language-neutral; this is only a rendering of it.

use crate::check::Preview;
use crate::config::pick;
use crate::i18n::catalog;
use crate::report::Report;

/// `YYYY-MM-DD HH:MM:SS` in UTC, from Unix milliseconds. Avoids a date library for one format.
pub fn utc_string(unix_ms: u64) -> String {
    let secs = unix_ms / 1000;
    let (h, m, s) = ((secs / 3600) % 24, (secs / 60) % 60, secs % 60);
    // Civil-from-days, Howard Hinnant's algorithm.
    let z = (secs / 86400) as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        year, month, day, h, m, s
    )
}

pub fn render(report: &Report, preview: Option<&Preview>, locale: &str) -> String {
    let c = catalog(locale);
    let mut lines: Vec<String> = vec![c.t("summary.heading"), String::new()];
    if let Some(id) = &report.config_id {
        lines.push(format!("{}: {}", c.t("summary.config"), id));
    }
    if let Some(issuer) = preview.and_then(|p| p.issuer.as_ref()) {
        lines.push(format!(
            "{}: {}",
            c.t("summary.requester"),
            pick(&issuer.name, c.locale())
        ));
    }
    lines.push(format!(
        "{}: {}",
        c.t("summary.time"),
        utc_string(report.started_at)
    ));
    let system = format!(
        "{} {}",
        report.client.platform,
        report.client.os_version.as_deref().unwrap_or("")
    );
    lines.push(format!("{}: {}", c.t("env.platform"), system.trim_end()));
    lines.push(format!(
        "{}: {}",
        c.t("env.network_type"),
        c.t(&format!("env.{}", report.environment.network_type))
    ));
    lines.push(format!(
        "{}: {}",
        c.t("env.proxy"),
        c.t(&format!("env.{}", report.environment.proxy))
    ));
    match report.environment.proxy.as_str() {
        "vpn" => lines.extend([String::new(), c.t("result.proxy_vpn_note")]),
        "system_proxy" => lines.extend([String::new(), c.t("result.proxy_system_note")]),
        _ => {}
    }
    lines.push(String::new());
    lines.push(format!("{}:", c.t("summary.results")));
    for r in &report.results {
        let problem = r
            .error
            .as_ref()
            .map(|e| format!(" ({})", c.error(&e.code)))
            .unwrap_or_default();
        lines.push(format!(
            "- {} {}: {}{}",
            c.task_name(&r.kind),
            r.target,
            c.t(&format!("status.{}", r.status.as_str())),
            problem
        ));
    }
    lines.push(String::new());
    lines.push(c.t("summary.attachment"));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_formatting() {
        assert_eq!(utc_string(0), "1970-01-01 00:00:00");
        assert_eq!(utc_string(951_782_400_000), "2000-02-29 00:00:00");
        assert_eq!(utc_string(1_796_553_600_123), "2026-12-06 10:40:00");
        assert_eq!(utc_string(4_102_444_799_000), "2099-12-31 23:59:59");
    }
}
