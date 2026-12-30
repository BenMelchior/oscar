use std::cell::RefCell;
use std::net::{IpAddr, SocketAddr};
use std::sync::OnceLock;

use axum::{body::Body, extract::ConnectInfo, http::Request, middleware::Next, response::Response};

tokio::task_local! {
    /// Set for the duration of each HTTP request by `client_ip_middleware`.
    static CURRENT_CLIENT_IP: RefCell<Option<String>>;
}

/// Returns the client IP captured for the current request, if any.
/// Background tasks (IMAP, cron) are outside the middleware scope and get `None`.
pub fn client_ip_for_audit() -> Option<String> {
    CURRENT_CLIENT_IP
        .try_with(|cell| cell.borrow().clone())
        .ok()
        .flatten()
}

pub async fn client_ip_middleware(request: Request<Body>, next: Next) -> Response {
    let ip = extract_client_ip(&request);
    CURRENT_CLIENT_IP
        .scope(RefCell::new(ip), async { next.run(request).await })
        .await
}

/// Networks whose `X-Forwarded-For` / `X-Real-IP` headers are believed (`TRUSTED_PROXIES`,
/// comma-separated IPs or CIDRs). Anything else connecting directly is identified by its socket
/// address, so a client cannot choose its own IP in the audit log or dodge the rate limits.
static TRUSTED_PROXIES: OnceLock<Vec<(IpAddr, u8)>> = OnceLock::new();

const DEFAULT_TRUSTED_PROXIES: &str =
    "127.0.0.0/8,::1/128,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,fc00::/7";

pub fn init_trusted_proxies(spec: Option<&str>) -> Result<(), String> {
    let spec = spec
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(DEFAULT_TRUSTED_PROXIES);
    let mut nets = Vec::new();
    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        nets.push(
            parse_cidr(part).ok_or_else(|| format!("invalid TRUSTED_PROXIES entry: {part}"))?,
        );
    }
    let _ = TRUSTED_PROXIES.set(nets);
    Ok(())
}

fn parse_cidr(s: &str) -> Option<(IpAddr, u8)> {
    let (ip, bits) = match s.split_once('/') {
        Some((ip, bits)) => (ip.parse::<IpAddr>().ok()?, Some(bits.parse::<u8>().ok()?)),
        None => (s.parse::<IpAddr>().ok()?, None),
    };
    let max = if ip.is_ipv4() { 32 } else { 128 };
    let bits = bits.unwrap_or(max);
    (bits <= max).then_some((ip, bits))
}

fn in_net(ip: IpAddr, net: (IpAddr, u8)) -> bool {
    match (ip, net.0) {
        (IpAddr::V4(a), IpAddr::V4(b)) => {
            let mask = if net.1 == 0 {
                0
            } else {
                u32::MAX << (32 - net.1)
            };
            u32::from(a) & mask == u32::from(b) & mask
        }
        (IpAddr::V6(a), IpAddr::V6(b)) => {
            let mask = if net.1 == 0 {
                0
            } else {
                u128::MAX << (128 - net.1)
            };
            u128::from(a) & mask == u128::from(b) & mask
        }
        _ => false,
    }
}

fn is_trusted_proxy(peer: IpAddr) -> bool {
    let nets = TRUSTED_PROXIES.get_or_init(|| {
        DEFAULT_TRUSTED_PROXIES
            .split(',')
            .filter_map(parse_cidr)
            .collect()
    });
    nets.iter().any(|n| in_net(peer, *n))
}

/// The client address for `request`: the forwarded one only when the socket peer is a trusted
/// proxy, otherwise the peer itself. Shared by the audit log and the rate limiter.
pub fn client_ip_of<B>(request: &Request<B>) -> Option<IpAddr> {
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0.ip());
    match peer {
        Some(peer) if !is_trusted_proxy(peer) => Some(peer),
        _ => forwarded_client_ip(request).or(peer),
    }
}

fn extract_client_ip<B>(request: &Request<B>) -> Option<String> {
    client_ip_of(request).map(|ip| ip.to_string())
}

/// First hop in X-Forwarded-For, then X-Real-IP.
fn forwarded_client_ip<B>(request: &Request<B>) -> Option<IpAddr> {
    if let Some(value) = request
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
    {
        if let Some(ip) = value.split(',').next().and_then(|f| f.trim().parse().ok()) {
            return Some(ip);
        }
    }
    request
        .headers()
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(peer: &str, xff: Option<&str>) -> Request<()> {
        let mut b = Request::builder();
        if let Some(x) = xff {
            b = b.header("x-forwarded-for", x);
        }
        let mut r = b.body(()).unwrap();
        r.extensions_mut()
            .insert(ConnectInfo(SocketAddr::new(peer.parse().unwrap(), 1234)));
        r
    }

    #[test]
    fn forwarded_header_only_counts_from_trusted_peers() {
        assert_eq!(
            client_ip_of(&req("172.18.0.2", Some("203.0.113.9, 10.0.0.1"))),
            Some("203.0.113.9".parse().unwrap())
        );
        assert_eq!(
            client_ip_of(&req("198.51.100.4", Some("203.0.113.9"))),
            Some("198.51.100.4".parse().unwrap())
        );
        assert_eq!(
            client_ip_of(&req("172.18.0.2", Some("garbage"))),
            Some("172.18.0.2".parse().unwrap())
        );
    }

    #[test]
    fn cidr_parsing_and_matching() {
        assert!(parse_cidr("10.0.0.0/33").is_none());
        assert!(in_net(
            "10.1.2.3".parse().unwrap(),
            parse_cidr("10.0.0.0/8").unwrap()
        ));
        assert!(!in_net(
            "11.1.2.3".parse().unwrap(),
            parse_cidr("10.0.0.0/8").unwrap()
        ));
        assert!(in_net(
            "fd00::1".parse().unwrap(),
            parse_cidr("fc00::/7").unwrap()
        ));
    }
}
