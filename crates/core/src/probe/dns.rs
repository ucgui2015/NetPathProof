//! Name lookup through the system resolver.
//!
//! The system resolver is what the user's other apps use, so it shows what they experience.
//! A later version can add lookups against specific resolvers to detect tampering.

use super::Outcome;
use crate::error::{codes, CoreError};
use crate::policy::is_forbidden_ip;
use serde_json::json;
use std::net::{IpAddr, ToSocketAddrs};

/// Resolves a host and drops every address the target policy forbids.
/// Returns the allowed addresses and how many were dropped.
pub fn resolve(host: &str) -> Result<(Vec<IpAddr>, usize), CoreError> {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let resolved = (bare, 0u16)
        .to_socket_addrs()
        .map_err(|e| CoreError::with_detail(codes::DNS_FAILED, e.to_string()))?;
    let mut all: Vec<IpAddr> = Vec::new();
    for addr in resolved {
        if !all.contains(&addr.ip()) {
            all.push(addr.ip());
        }
    }
    if all.is_empty() {
        return Err(CoreError::new(codes::DNS_NO_RECORDS));
    }
    let total = all.len();
    let allowed: Vec<IpAddr> = all.into_iter().filter(|ip| !is_forbidden_ip(*ip)).collect();
    if allowed.is_empty() {
        // A public name that points only at private addresses. Nothing is probed.
        return Err(CoreError::new(codes::POLICY_FORBIDDEN_TARGET));
    }
    let dropped = total - allowed.len();
    Ok((allowed, dropped))
}

pub fn run(host: &str) -> Outcome {
    match resolve(host) {
        Ok((addresses, dropped)) => {
            let list: Vec<String> = addresses.iter().map(IpAddr::to_string).collect();
            // Forbidden addresses are counted but not listed: they can describe a private network.
            Outcome::ok(json!({ "addresses": list, "filtered": dropped }))
        }
        Err(e) => Outcome::failed(e, None),
    }
}
