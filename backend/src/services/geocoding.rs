use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::config::GeocodingConfig;

/// Server-side geocoding proxy.
///
/// Clients never talk to the upstream provider directly: intervention addresses
/// are fire-department incident data, and geocoding them from each browser would
/// leak them to a third party from every user's device, send no identifying
/// User-Agent, and fan out well past Nominatim's 1 req/s policy.
///
/// Every upstream call therefore goes through this service, which serialises
/// requests behind a mutex and spaces them by `min_interval`. Callers are
/// expected to cache the result (`AlarmService::ensure_coordinates` persists it
/// onto the alarm row), so a given address is looked up at most once.
#[derive(Clone)]
pub struct GeocodingService {
    config: GeocodingConfig,
    client: Option<reqwest::Client>,
    /// Timestamp of the last upstream request, shared across all callers.
    last_request: Arc<Mutex<Option<Instant>>>,
}

#[derive(Debug, Deserialize)]
struct NominatimHit {
    lat: String,
    lon: String,
}

impl GeocodingService {
    pub fn new(config: GeocodingConfig) -> Self {
        let client = if config.enabled {
            match reqwest::Client::builder()
                .user_agent(config.user_agent.clone())
                .timeout(Duration::from_secs(config.timeout_secs))
                .build()
            {
                Ok(client) => Some(client),
                Err(e) => {
                    tracing::error!(
                        "Failed to build geocoding HTTP client: {e}. Geocoding disabled."
                    );
                    None
                }
            }
        } else {
            tracing::info!("Geocoding disabled (GEOCODING_ENABLED=false)");
            None
        };

        Self {
            config,
            client,
            last_request: Arc::new(Mutex::new(None)),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.client.is_some()
    }

    /// How long to wait before re-attempting a lookup that produced no result.
    pub fn retry_after_hours(&self) -> i64 {
        self.config.retry_after_hours
    }

    /// Resolve a free-form address to (latitude, longitude).
    ///
    /// Returns `None` for "no result" and for every failure mode — a map that
    /// cannot be centred is not worth failing a request over.
    pub async fn geocode(&self, query: &str) -> Option<(f64, f64)> {
        let client = self.client.as_ref()?;
        let query = query.trim();
        if query.is_empty() {
            return None;
        }

        // Hold the lock across the request so only one upstream call is in
        // flight at a time and consecutive calls stay `min_interval` apart.
        let mut last = self.last_request.lock().await;
        if let Some(previous) = *last {
            let min_interval = Duration::from_millis(self.config.min_interval_ms);
            let elapsed = previous.elapsed();
            if elapsed < min_interval {
                tokio::time::sleep(min_interval - elapsed).await;
            }
        }

        let mut params: Vec<(&str, &str)> = vec![("q", query), ("format", "json"), ("limit", "1")];
        if !self.config.country_codes.trim().is_empty() {
            params.push(("countrycodes", self.config.country_codes.as_str()));
        }

        let result = client
            .get(&self.config.nominatim_url)
            .query(&params)
            .send()
            .await;
        *last = Some(Instant::now());
        drop(last);

        let response = match result {
            Ok(response) => response,
            Err(e) => {
                tracing::warn!("Geocoding request failed: {e}");
                return None;
            }
        };

        if !response.status().is_success() {
            tracing::warn!("Geocoding provider returned {}", response.status());
            return None;
        }

        let hits = match response.json::<Vec<NominatimHit>>().await {
            Ok(hits) => hits,
            Err(e) => {
                tracing::warn!("Failed to parse geocoding response: {e}");
                return None;
            }
        };

        let hit = hits.first()?;
        let lat = hit.lat.parse::<f64>().ok()?;
        let lon = hit.lon.parse::<f64>().ok()?;
        if !lat.is_finite() || !lon.is_finite() {
            return None;
        }

        Some((lat, lon))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(enabled: bool) -> GeocodingConfig {
        GeocodingConfig {
            enabled,
            nominatim_url: "http://127.0.0.1:1/search".to_string(),
            user_agent: "Oscar-test/0.0 (+https://example.invalid)".to_string(),
            min_interval_ms: 1100,
            timeout_secs: 1,
            retry_after_hours: 24,
            country_codes: "lu".to_string(),
        }
    }

    #[test]
    fn disabled_config_builds_no_client() {
        let service = GeocodingService::new(config(false));
        assert!(!service.is_enabled());
    }

    #[test]
    fn enabled_config_builds_a_client() {
        let service = GeocodingService::new(config(true));
        assert!(service.is_enabled());
        assert_eq!(service.retry_after_hours(), 24);
    }
}
