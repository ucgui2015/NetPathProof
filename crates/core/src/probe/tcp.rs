//! TCP connection timing.

use super::{dns, Outcome};
use crate::error::{codes, CoreError};
use serde_json::{json, Value};
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Attempt {
    pub address: SocketAddr,
    /// Round-trip time of the handshake in milliseconds, when it succeeded.
    pub rtt_ms: Option<f64>,
    /// Error code when it failed.
    pub error: Option<&'static str>,
}

fn classify(e: &std::io::Error) -> &'static str {
    match e.kind() {
        ErrorKind::TimedOut | ErrorKind::WouldBlock => codes::TCP_TIMEOUT,
        ErrorKind::ConnectionRefused => codes::TCP_REFUSED,
        kind => {
            // HostUnreachable and NetworkUnreachable are newer than our minimum Rust version.
            let name = format!("{:?}", kind);
            if name == "HostUnreachable" || name == "NetworkUnreachable" {
                codes::TCP_UNREACHABLE
            } else {
                codes::TCP_FAILED
            }
        }
    }
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// Connects `count` times, cycling through the addresses. Does not apply policy: callers pass allowed addresses.
pub fn measure(addresses: &[SocketAddr], count: u32, timeout: Duration) -> Vec<Attempt> {
    let mut attempts = Vec::with_capacity(count as usize);
    if addresses.is_empty() {
        return attempts;
    }
    for i in 0..count as usize {
        let address = addresses[i % addresses.len()];
        let started = Instant::now();
        let attempt = match TcpStream::connect_timeout(&address, timeout) {
            Ok(stream) => {
                let rtt = started.elapsed().as_secs_f64() * 1000.0;
                drop(stream);
                Attempt {
                    address,
                    rtt_ms: Some(round1(rtt)),
                    error: None,
                }
            }
            Err(e) => Attempt {
                address,
                rtt_ms: None,
                error: Some(classify(&e)),
            },
        };
        attempts.push(attempt);
    }
    attempts
}

/// Report data for a list of attempts. See `spec/report-v1.md` section 4.
pub fn to_data(attempts: &[Attempt]) -> Value {
    let rtts: Vec<f64> = attempts.iter().filter_map(|a| a.rtt_ms).collect();
    let (min, avg, max) = if rtts.is_empty() {
        (Value::Null, Value::Null, Value::Null)
    } else {
        let min = rtts.iter().cloned().fold(f64::INFINITY, f64::min);
        let max = rtts.iter().cloned().fold(0.0, f64::max);
        let avg = rtts.iter().sum::<f64>() / rtts.len() as f64;
        (json!(min), json!(round1(avg)), json!(max))
    };
    let list: Vec<Value> = attempts
        .iter()
        .map(|a| {
            json!({
                "address": a.address.to_string(),
                "ok": a.error.is_none(),
                "rtt_ms": a.rtt_ms,
                "error": a.error,
            })
        })
        .collect();
    json!({
        "sent": attempts.len(),
        "succeeded": rtts.len(),
        "rtt_min_ms": min,
        "rtt_avg_ms": avg,
        "rtt_max_ms": max,
        "attempts": list,
    })
}

pub fn run(host: &str, port: u16, count: u32, timeout_ms: u32) -> Outcome {
    let addresses: Vec<SocketAddr> = match dns::resolve(host) {
        Ok((ips, _dropped)) => ips
            .into_iter()
            .map(|ip| SocketAddr::new(ip, port))
            .collect(),
        Err(e) => return Outcome::failed(e, None),
    };
    let attempts = measure(&addresses, count, Duration::from_millis(timeout_ms as u64));
    let data = to_data(&attempts);
    match attempts.iter().find_map(|a| a.error) {
        None => Outcome::ok(data),
        Some(code) => Outcome::failed(CoreError::new(code), Some(data)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn connects_to_a_local_listener() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let attempts = measure(&[address], 3, Duration::from_secs(2));
        assert_eq!(attempts.len(), 3);
        assert!(attempts
            .iter()
            .all(|a| a.error.is_none() && a.rtt_ms.is_some()));
        let data = to_data(&attempts);
        assert_eq!(data["sent"], 3);
        assert_eq!(data["succeeded"], 3);
        assert!(data["rtt_avg_ms"].is_number());
    }

    #[test]
    fn reports_a_refused_connection() {
        // Bind then drop, so the port is very likely closed.
        let address = {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.local_addr().unwrap()
        };
        // Windows retries a refused connection for about two seconds before reporting it,
        // so the timeout must be longer than that. The default task timeout is five seconds.
        let attempts = measure(&[address], 1, Duration::from_secs(5));
        assert_eq!(attempts[0].error, Some(codes::TCP_REFUSED));
        let data = to_data(&attempts);
        assert_eq!(data["succeeded"], 0);
        assert!(data["rtt_avg_ms"].is_null());
    }

    #[test]
    fn loopback_is_refused_by_policy_before_any_connection() {
        let outcome = run("127.0.0.1", 80, 1, 500);
        assert_eq!(outcome.error.unwrap().code, codes::POLICY_FORBIDDEN_TARGET);
    }
}
