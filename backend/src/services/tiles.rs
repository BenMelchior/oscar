//! Map tile proxy. Browsers load tiles through the backend instead of from OpenStreetMap or
//! geoportail.lu, so those providers see this server and not every user's IP address together
//! with the location of an incident. Only two fixed upstreams exist; the client chooses a kind
//! and tile numbers, never a URL.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use axum::{
    body::{Body, Bytes},
    extract::Path,
    http::{header, StatusCode},
    response::Response,
};

use crate::error::{AppError, AppResult};

const MAX_ZOOM: u32 = 19;
const MAX_TILE_BYTES: usize = 512 * 1024;
const CACHE_ENTRIES: usize = 1500;
const CACHE_TTL: Duration = Duration::from_secs(24 * 3600);
const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TileKind {
    Street,
    Aerial,
}

impl TileKind {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "street" => Some(Self::Street),
            "aerial" => Some(Self::Aerial),
            _ => None,
        }
    }

    fn upstream(self, z: u32, x: u32, y: u32) -> String {
        match self {
            Self::Street => format!("https://tile.openstreetmap.org/{z}/{x}/{y}.png"),
            Self::Aerial => format!(
                "https://wms.geoportail.lu/mapproxy_4_v3/wmts/ortho_2023/GLOBAL_WEBMERCATOR_4_V3/{z}/{x}/{y}.jpeg"
            ),
        }
    }

    fn content_type(self) -> &'static str {
        match self {
            Self::Street => "image/png",
            Self::Aerial => "image/jpeg",
        }
    }
}

type CacheKey = (TileKind, u32, u32, u32);

struct Cache {
    entries: HashMap<CacheKey, (Instant, Bytes)>,
}

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(Cache {
            entries: HashMap::new(),
        })
    })
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(UPSTREAM_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            // OSM's tile usage policy asks for an identifying User-Agent.
            .user_agent("Oscar-TileProxy/1.0")
            .build()
            .unwrap_or_default()
    })
}

fn cached(key: &CacheKey) -> Option<Bytes> {
    let guard = cache().lock().ok()?;
    let (stored_at, bytes) = guard.entries.get(key)?;
    (stored_at.elapsed() < CACHE_TTL).then(|| bytes.clone())
}

fn store(key: CacheKey, bytes: Bytes) {
    let Ok(mut guard) = cache().lock() else {
        return;
    };
    if guard.entries.len() >= CACHE_ENTRIES {
        // Drop expired entries first, then the oldest quarter.
        guard.entries.retain(|_, (at, _)| at.elapsed() < CACHE_TTL);
        if guard.entries.len() >= CACHE_ENTRIES {
            let mut ages: Vec<_> = guard.entries.iter().map(|(k, (at, _))| (*at, *k)).collect();
            ages.sort();
            for (_, k) in ages.into_iter().take(CACHE_ENTRIES / 4) {
                guard.entries.remove(&k);
            }
        }
    }
    guard.entries.insert(key, (Instant::now(), bytes));
}

/// True when `x` and `y` are tile numbers that exist at zoom `z`.
fn valid_tile(z: u32, x: u32, y: u32) -> bool {
    z <= MAX_ZOOM && x < (1u32 << z) && y < (1u32 << z)
}

pub async fn fetch_tile(kind: &str, z: u32, x: u32, y: u32) -> AppResult<(TileKind, Bytes)> {
    let kind =
        TileKind::parse(kind).ok_or_else(|| AppError::NotFound("Unknown tile set".into()))?;
    if !valid_tile(z, x, y) {
        return Err(AppError::Validation("Invalid tile coordinates".into()));
    }
    let key = (kind, z, x, y);
    if let Some(bytes) = cached(&key) {
        return Ok((kind, bytes));
    }
    let res = client()
        .get(kind.upstream(z, x, y))
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("tile upstream: {e}")))?;
    if !res.status().is_success() {
        return Err(AppError::NotFound("Tile not available".into()));
    }
    let bytes = res
        .bytes()
        .await
        .map_err(|e| AppError::Internal(format!("tile body: {e}")))?;
    if bytes.len() > MAX_TILE_BYTES {
        return Err(AppError::Internal("tile too large".into()));
    }
    store(key, bytes.clone());
    Ok((kind, bytes))
}

pub fn tile_response(kind: TileKind, bytes: Bytes) -> AppResult<Response> {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, kind.content_type())
        .header(header::CACHE_CONTROL, "private, max-age=86400")
        .body(Body::from(bytes))
        .map_err(|e| AppError::Internal(format!("tile response: {e}")))
}

/// `{z}/{x}/{y}` path of the tile routes; the file extension is part of `y` and ignored.
pub fn parse_tile_path(path: &Path<(String, u32, u32, String)>) -> Option<(u32, u32, u32)> {
    let (_, z, x, y) = &path.0;
    let y: u32 = y.split('.').next()?.parse().ok()?;
    Some((*z, *x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_numbers_must_exist_at_the_zoom_level() {
        assert!(valid_tile(0, 0, 0));
        assert!(!valid_tile(0, 1, 0));
        assert!(valid_tile(16, 33000, 22000));
        assert!(!valid_tile(16, 65536, 0));
        assert!(!valid_tile(20, 0, 0));
    }

    #[test]
    fn only_known_tile_sets_exist() {
        assert!(TileKind::parse("street").is_some());
        assert!(TileKind::parse("aerial").is_some());
        assert!(TileKind::parse("https://evil.example").is_none());
    }

    #[test]
    fn y_accepts_an_extension() {
        let p = Path(("street".to_string(), 16, 33000, "22000.png".to_string()));
        assert_eq!(parse_tile_path(&p), Some((16, 33000, 22000)));
    }
}
