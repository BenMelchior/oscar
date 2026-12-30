use axum::body::Body;
use axum::http::Request;
use governor::middleware::NoOpMiddleware;
use std::net::IpAddr;
use tower_governor::{
    governor::GovernorConfigBuilder, key_extractor::KeyExtractor, GovernorError, GovernorLayer,
};

use super::client_ip::client_ip_of;

/// Keys the limiter on the client address as `client_ip_of` resolves it: forwarded headers only
/// from `TRUSTED_PROXIES`, the socket peer otherwise.
#[derive(Clone, Copy, Debug)]
pub struct ClientIpKeyExtractor;

impl KeyExtractor for ClientIpKeyExtractor {
    type Key = IpAddr;

    fn extract<T>(&self, req: &Request<T>) -> Result<Self::Key, GovernorError> {
        client_ip_of(req).ok_or(GovernorError::UnableToExtractKey)
    }
}

/// Per-client rate limit (B14).
pub fn governor_layer(
    per_second: u64,
    burst_size: u32,
) -> GovernorLayer<ClientIpKeyExtractor, NoOpMiddleware, Body> {
    let mut builder = GovernorConfigBuilder::default();
    let mut config = builder.key_extractor(ClientIpKeyExtractor);
    config.per_second(per_second).burst_size(burst_size);
    GovernorLayer::new(
        config
            .finish()
            .expect("valid governor config with ClientIpKeyExtractor"),
    )
}
