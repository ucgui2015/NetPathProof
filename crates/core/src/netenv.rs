//! Read-only observation of proxy and VPN use on the device.
//!
//! Hard rule (`docs/architecture.md`, principle 8): this module only looks. It never changes a proxy,
//! DNS, route or any other setting, never asks for elevated rights, and never asks the user to turn
//! something off as a condition for running a check. It records what it saw so the report is honest.
//!
//! What is recorded is the name of a signal, never the proxy's address or credentials.

use crate::report::{Environment, TaskResult};
use serde_json::Value;
use std::net::{IpAddr, SocketAddr};

/// A name resolved to 198.18.0.0/15, or a connection went there. That range is reserved for
/// benchmarking (RFC 2544) and is not routed on the internet. Tunnel-mode proxy tools hand out
/// such placeholder addresses and take over the traffic, so the probes measured the tool.
pub const SIGNAL_PLACEHOLDER_ADDRESS: &str = "placeholder_address";
/// The operating system has a proxy configured. The probes connect directly and do not use it.
pub const SIGNAL_SYSTEM_PROXY: &str = "system_proxy_setting";
/// A proxy environment variable is set for this process. The probes do not use it.
pub const SIGNAL_PROXY_ENV: &str = "proxy_env";

const PROXY_ENV_VARS: &[&str] = &[
    "ALL_PROXY",
    "all_proxy",
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
];

pub fn is_placeholder_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, _, _] = v4.octets();
            a == 198 && (b == 18 || b == 19)
        }
        IpAddr::V6(v6) => v6
            .to_ipv4_mapped()
            .is_some_and(|v4| is_placeholder_ip(IpAddr::V4(v4))),
    }
}

fn add(signals: &mut Vec<String>, signal: &str) {
    if !signals.iter().any(|s| s == signal) {
        signals.push(signal.to_string());
    }
}

/// Reads what the system says about proxies. Reads only.
/// Shells call this once before a run; platform shells may fill in more from their own interfaces.
pub fn observe() -> Environment {
    let mut environment = Environment::default();
    if PROXY_ENV_VARS
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|v| !v.is_empty()))
    {
        add(&mut environment.proxy_signals, SIGNAL_PROXY_ENV);
    }
    if system_proxy_configured() == Some(true) {
        add(&mut environment.proxy_signals, SIGNAL_SYSTEM_PROXY);
    }
    classify(&mut environment);
    environment
}

/// `Some(true)` when a system proxy is configured, `None` when this platform has no reader yet.
#[cfg(target_os = "macos")]
fn system_proxy_configured() -> Option<bool> {
    // `scutil --proxy` prints the current settings. It has no side effects.
    let output = std::process::Command::new("/usr/sbin/scutil")
        .arg("--proxy")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(scutil_reports_proxy(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

#[cfg(not(target_os = "macos"))]
fn system_proxy_configured() -> Option<bool> {
    None
}

/// True when any `...Enable : 1` line for a proxy kind is present in `scutil --proxy` output.
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
fn scutil_reports_proxy(text: &str) -> bool {
    const KEYS: &[&str] = &[
        "HTTPEnable",
        "HTTPSEnable",
        "SOCKSEnable",
        "ProxyAutoConfigEnable",
        "ProxyAutoDiscoveryEnable",
    ];
    text.lines().any(|line| {
        let mut parts = line.splitn(2, ':');
        let key = parts.next().unwrap_or("").trim();
        let value = parts.next().unwrap_or("").trim();
        KEYS.contains(&key) && value == "1"
    })
}

fn result_addresses(result: &TaskResult) -> Vec<IpAddr> {
    let mut found = Vec::new();
    let Some(data) = &result.data else {
        return found;
    };
    if let Some(list) = data.get("addresses").and_then(Value::as_array) {
        found.extend(
            list.iter()
                .filter_map(Value::as_str)
                .filter_map(|s| s.parse::<IpAddr>().ok()),
        );
    }
    if let Some(list) = data.get("attempts").and_then(Value::as_array) {
        found.extend(
            list.iter()
                .filter_map(|a| a.get("address").and_then(Value::as_str))
                .filter_map(|s| s.parse::<SocketAddr>().ok())
                .map(|a| a.ip()),
        );
    }
    found
}

/// Adds what the results themselves show. Called by the runner after the last task.
pub fn refine(environment: &mut Environment, results: &[TaskResult]) {
    if results
        .iter()
        .flat_map(result_addresses)
        .any(is_placeholder_ip)
    {
        add(&mut environment.proxy_signals, SIGNAL_PLACEHOLDER_ADDRESS);
    }
    classify(environment);
}

/// Sets `proxy` from the signals. Never downgrades what a shell found through a platform interface,
/// and never claims `none`: the core cannot prove that no VPN is active.
fn classify(environment: &mut Environment) {
    let has = |signal: &str| environment.proxy_signals.iter().any(|s| s == signal);
    if has(SIGNAL_PLACEHOLDER_ADDRESS) {
        environment.proxy = "vpn".into();
    } else if (has(SIGNAL_SYSTEM_PROXY) || has(SIGNAL_PROXY_ENV)) && environment.proxy != "vpn" {
        environment.proxy = "system_proxy".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Status;
    use serde_json::json;

    fn result(kind: &str, data: Value) -> TaskResult {
        TaskResult {
            index: 0,
            kind: kind.into(),
            target: "example.com".into(),
            status: Status::Ok,
            error: None,
            started_at: 0,
            duration_ms: 0,
            data: Some(data),
        }
    }

    #[test]
    fn placeholder_range() {
        for ip in ["198.18.0.1", "198.19.255.254", "::ffff:198.18.3.149"] {
            assert!(is_placeholder_ip(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "198.17.255.255",
            "198.20.0.0",
            "93.184.216.34",
            "2606:4700::1",
        ] {
            assert!(!is_placeholder_ip(ip.parse().unwrap()), "{ip}");
        }
    }

    #[test]
    fn placeholder_answers_mark_the_report() {
        let mut env = Environment::default();
        refine(
            &mut env,
            &[result(
                "dns",
                json!({ "addresses": ["198.18.3.149"], "filtered": 0 }),
            )],
        );
        assert_eq!(env.proxy, "vpn");
        assert_eq!(env.proxy_signals, [SIGNAL_PLACEHOLDER_ADDRESS]);

        let mut env = Environment::default();
        refine(
            &mut env,
            &[result(
                "tcp",
                json!({ "attempts": [{ "address": "198.18.3.149:443", "ok": true }] }),
            )],
        );
        assert_eq!(env.proxy, "vpn");
    }

    #[test]
    fn ordinary_answers_leave_it_unknown() {
        let mut env = Environment::default();
        refine(
            &mut env,
            &[
                result(
                    "dns",
                    json!({ "addresses": ["93.184.216.34"], "filtered": 0 }),
                ),
                result(
                    "tcp",
                    json!({ "attempts": [{ "address": "[2606:4700::1]:443" }] }),
                ),
            ],
        );
        assert_eq!(env.proxy, "unknown");
        assert!(env.proxy_signals.is_empty());
    }

    #[test]
    fn a_placeholder_answer_outranks_a_system_proxy() {
        let mut env = Environment::default();
        env.proxy_signals.push(SIGNAL_SYSTEM_PROXY.into());
        classify(&mut env);
        assert_eq!(env.proxy, "system_proxy");
        refine(
            &mut env,
            &[result("dns", json!({ "addresses": ["198.18.0.7"] }))],
        );
        assert_eq!(env.proxy, "vpn");
        assert_eq!(env.proxy_signals.len(), 2);
    }

    #[test]
    fn reads_scutil_output() {
        let off = "<dictionary> {\n  FTPPassive : 1\n  HTTPEnable : 0\n  HTTPSEnable : 0\n  ProxyAutoConfigEnable : 0\n  SOCKSEnable : 0\n}\n";
        let on = "<dictionary> {\n  HTTPEnable : 1\n  HTTPPort : 7890\n  HTTPProxy : 127.0.0.1\n  SOCKSEnable : 0\n}\n";
        let pac = "<dictionary> {\n  ProxyAutoConfigEnable : 1\n  ProxyAutoConfigURLString : http://example.com/p.pac\n}\n";
        assert!(!scutil_reports_proxy(off));
        assert!(scutil_reports_proxy(on));
        assert!(scutil_reports_proxy(pac));
    }
}
