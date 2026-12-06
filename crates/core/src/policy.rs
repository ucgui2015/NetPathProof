//! Target policy. See `spec/check-code-v1.md` section 8.
//!
//! The issuer applies the same rules before signing. The client applies them again, and also to every
//! address a host name resolves to, so that a signed public name cannot be pointed at a private network later.
//! `spec/test-vectors/policy-v1.json` keeps both implementations in step.

use crate::config::Task;
use crate::error::{codes, CoreError};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

const FORBIDDEN_SUFFIXES: &[&str] = &[".local", ".internal", ".lan", ".localhost"];

fn forbidden(detail: impl Into<String>) -> CoreError {
    CoreError::with_detail(codes::POLICY_FORBIDDEN_TARGET, detail)
}

pub fn is_forbidden_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    a == 0                                  // "this network", unspecified
        || a == 10                          // private
        || a == 127                         // loopback
        || (a == 100 && (64..=127).contains(&b)) // carrier-grade NAT
        || (a == 169 && b == 254)           // link-local
        || (a == 172 && (16..=31).contains(&b)) // private
        || (a == 192 && b == 168)           // private
        || a >= 224 // multicast, reserved, broadcast
}

pub fn is_forbidden_ipv6(ip: Ipv6Addr) -> bool {
    let g = ip.segments();
    let embedded_v4 =
        || Ipv4Addr::new((g[6] >> 8) as u8, g[6] as u8, (g[7] >> 8) as u8, g[7] as u8);
    if g.iter().all(|&x| x == 0) {
        return true; // unspecified
    }
    if g[..7].iter().all(|&x| x == 0) && g[7] == 1 {
        return true; // loopback
    }
    if g[0] & 0xfe00 == 0xfc00 {
        return true; // unique local fc00::/7
    }
    if g[0] & 0xffc0 == 0xfe80 {
        return true; // link-local fe80::/10
    }
    if g[0] & 0xff00 == 0xff00 {
        return true; // multicast
    }
    // IPv4-mapped ::ffff:a.b.c.d and IPv4-compatible ::a.b.c.d
    if g[..5].iter().all(|&x| x == 0) && (g[5] == 0xffff || g[5] == 0) {
        return is_forbidden_ipv4(embedded_v4());
    }
    // NAT64 well-known prefix 64:ff9b::/96
    if g[0] == 0x64 && g[1] == 0xff9b && g[2..6].iter().all(|&x| x == 0) {
        return is_forbidden_ipv4(embedded_v4());
    }
    false
}

pub fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_forbidden_ipv4(v4),
        IpAddr::V6(v6) => is_forbidden_ipv6(v6),
    }
}

fn valid_label(label: &str) -> bool {
    !label.is_empty()
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-')
}

/// Checks a host name or address literal as written in a task.
pub fn check_host(host: &str) -> Result<(), CoreError> {
    if host.is_empty() || host.len() > 253 {
        return Err(forbidden("host is missing or too long"));
    }
    let lower = host.to_ascii_lowercase();
    let mut h = lower.as_str();
    if h.starts_with('[') && h.ends_with(']') {
        h = &h[1..h.len() - 1];
    }
    if let Some(stripped) = h.strip_suffix('.') {
        h = stripped;
    }
    if let Ok(v4) = h.parse::<Ipv4Addr>() {
        return if is_forbidden_ipv4(v4) {
            Err(forbidden(format!("address {} is not allowed", h)))
        } else {
            Ok(())
        };
    }
    if h.contains(':') {
        let without_zone = h.split('%').next().unwrap_or(h);
        return match without_zone.parse::<Ipv6Addr>() {
            Ok(v6) if is_forbidden_ipv6(v6) => {
                Err(forbidden(format!("address {} is not allowed", h)))
            }
            Ok(_) => Ok(()),
            Err(_) => Err(forbidden(format!("invalid address {}", h))),
        };
    }
    // Resolvers accept forms such as "10.1", "2130706433" and "0x7f000001" as IPv4 addresses.
    let numeric = !h.is_empty() && h.bytes().all(|c| c.is_ascii_digit() || c == b'.');
    let hex = h.len() > 2 && h.starts_with("0x") && h[2..].bytes().all(|c| c.is_ascii_hexdigit());
    if numeric || hex {
        return Err(forbidden(format!("ambiguous numeric host {}", h)));
    }
    if h == "localhost" || FORBIDDEN_SUFFIXES.iter().any(|s| h.ends_with(s)) {
        return Err(forbidden(format!("host {} is not allowed", h)));
    }
    if !h.contains('.') {
        return Err(forbidden(format!("host {} is not a public name", h)));
    }
    if !h.split('.').all(valid_label) {
        return Err(forbidden(format!("invalid host name {}", h)));
    }
    Ok(())
}

/// Extracts the host of an http or https URL.
///
/// Deliberately small: no task that fetches a URL is implemented yet. When `http` and `transfer` land,
/// replace this with a full URL parser and re-check the host that parser reports.
pub fn host_of_url(url: &str) -> Result<String, CoreError> {
    if url.len() > 2048 {
        return Err(forbidden("url is too long"));
    }
    let lower = url.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .ok_or_else(|| forbidden("only http and https are allowed"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return Err(forbidden("credentials in url are not allowed"));
    }
    if authority
        .chars()
        .any(|c| c.is_whitespace() || c == '\\' || c == '%')
    {
        return Err(forbidden("invalid url"));
    }
    let host = if authority.starts_with('[') {
        match authority.find(']') {
            Some(end) => &authority[..=end],
            None => return Err(forbidden("invalid url")),
        }
    } else {
        authority
            .rsplit_once(':')
            .map(|(h, _port)| h)
            .unwrap_or(authority)
    };
    if host.is_empty() {
        return Err(forbidden("invalid url"));
    }
    Ok(host.to_string())
}

/// Policy check for a task as written. Resolved addresses are checked again by the probes.
pub fn check_task(task: &Task) -> Result<(), CoreError> {
    match task {
        Task::Dns { host }
        | Task::Tcp { host, .. }
        | Task::Ping { host, .. }
        | Task::Trace { host, .. }
        | Task::Keepalive { host, .. } => check_host(host),
        Task::Tls { host, sni, .. } => {
            check_host(host)?;
            match sni {
                Some(s) => check_host(s),
                None => Ok(()),
            }
        }
        Task::Http { url } | Task::Transfer { url, .. } => check_host(&host_of_url(url)?),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(
            host_of_url("https://example.com/probe?size=1").unwrap(),
            "example.com"
        );
        assert_eq!(
            host_of_url("http://Example.com:8080/").unwrap(),
            "example.com"
        );
        assert_eq!(
            host_of_url("https://[2001:db8::1]:8443/x").unwrap(),
            "[2001:db8::1]"
        );
        assert!(host_of_url("ftp://example.com/").is_err());
        assert!(host_of_url("https://user:pw@example.com/").is_err());
        assert!(host_of_url("https:///path").is_err());
        assert!(check_task(&Task::Http {
            url: "http://localhost:8080/".into()
        })
        .is_err());
        assert!(check_task(&Task::Http {
            url: "https://[::1]:8443/".into()
        })
        .is_err());
        assert!(check_task(&Task::Http {
            url: "https://192.168.0.1/".into()
        })
        .is_err());
        assert!(check_task(&Task::Http {
            url: "https://example.com/".into()
        })
        .is_ok());
    }

    #[test]
    fn sni_is_checked_too() {
        let t = Task::Tls {
            host: "example.com".into(),
            port: 443,
            sni: Some("db.internal".into()),
        };
        assert_eq!(
            check_task(&t).unwrap_err().code,
            codes::POLICY_FORBIDDEN_TARGET
        );
    }
}
