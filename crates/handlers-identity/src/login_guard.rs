use axum::http::HeaderMap;
use bochi_ai_oidc::Provider;
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const DISCOVERY_TTL: Duration = Duration::from_secs(600);
const DISCOVERY_MAX_ENTRIES: usize = 16;
const LOGIN_WINDOW: Duration = Duration::from_secs(60);
const LOGIN_PER_IP_LIMIT: u32 = 30;
const LOGIN_GLOBAL_LIMIT: u32 = 200;
const LOGIN_MAX_KEYS: usize = 4096;

#[derive(Clone, Eq, Hash, PartialEq)]
pub(crate) struct DiscoveryKey {
    pub issuer: String,
    pub client_id: String,
    pub redirect: String,
    pub ca_pem: Option<String>,
}

struct CachedProvider {
    provider: Provider,
    fetched_at: Instant,
}

#[derive(Default)]
struct DiscoveryCache {
    entries: HashMap<DiscoveryKey, CachedProvider>,
}

impl DiscoveryCache {
    fn get(&mut self, key: &DiscoveryKey, now: Instant) -> Option<Provider> {
        let entry = self.entries.get(key)?;
        if now.saturating_duration_since(entry.fetched_at) < DISCOVERY_TTL {
            return Some(entry.provider.clone());
        }
        self.entries.remove(key);
        None
    }

    fn insert(&mut self, key: DiscoveryKey, provider: Provider, now: Instant) {
        self.entries
            .retain(|_, v| now.saturating_duration_since(v.fetched_at) < DISCOVERY_TTL);
        if self.entries.len() >= DISCOVERY_MAX_ENTRIES && !self.entries.contains_key(&key) {
            self.entries.clear();
        }
        self.entries.insert(
            key,
            CachedProvider {
                provider,
                fetched_at: now,
            },
        );
    }

    fn clear(&mut self) {
        self.entries.clear();
    }
}

static DISCOVERY_CACHE: OnceLock<Mutex<DiscoveryCache>> = OnceLock::new();

fn discovery_cache() -> &'static Mutex<DiscoveryCache> {
    DISCOVERY_CACHE.get_or_init(|| Mutex::new(DiscoveryCache::default()))
}

pub(crate) fn cached_provider(key: &DiscoveryKey) -> Option<Provider> {
    discovery_cache().lock().ok()?.get(key, Instant::now())
}

pub(crate) fn store_provider(key: DiscoveryKey, provider: Provider) {
    if let Ok(mut cache) = discovery_cache().lock() {
        cache.insert(key, provider, Instant::now());
    }
}

pub(crate) fn invalidate_discovery_cache() {
    if let Ok(mut cache) = discovery_cache().lock() {
        cache.clear();
    }
}

struct Bucket {
    window_start: Instant,
    count: u32,
}

struct LoginLimiter {
    global: Option<Bucket>,
    per_ip: HashMap<String, Bucket>,
}

impl LoginLimiter {
    fn new() -> Self {
        Self {
            global: None,
            per_ip: HashMap::new(),
        }
    }

    fn is_allowed(&mut self, key: &str, now: Instant) -> bool {
        let global = self.global.get_or_insert(Bucket {
            window_start: now,
            count: 0,
        });
        if now.saturating_duration_since(global.window_start) >= LOGIN_WINDOW {
            global.window_start = now;
            global.count = 0;
        }
        if global.count >= LOGIN_GLOBAL_LIMIT {
            return false;
        }
        if self.per_ip.len() >= LOGIN_MAX_KEYS && !self.per_ip.contains_key(key) {
            self.per_ip
                .retain(|_, b| now.saturating_duration_since(b.window_start) < LOGIN_WINDOW);
            if self.per_ip.len() >= LOGIN_MAX_KEYS {
                return false;
            }
        }
        let bucket = self.per_ip.entry(key.to_owned()).or_insert(Bucket {
            window_start: now,
            count: 0,
        });
        if now.saturating_duration_since(bucket.window_start) >= LOGIN_WINDOW {
            bucket.window_start = now;
            bucket.count = 0;
        }
        if bucket.count >= LOGIN_PER_IP_LIMIT {
            return false;
        }
        bucket.count += 1;
        global.count += 1;
        true
    }
}

static LOGIN_LIMITER: OnceLock<Mutex<LoginLimiter>> = OnceLock::new();

pub(crate) fn is_login_allowed(peer: Option<SocketAddr>, headers: &HeaderMap) -> bool {
    let key = client_key(peer, headers);
    let limiter = LOGIN_LIMITER.get_or_init(|| Mutex::new(LoginLimiter::new()));
    limiter
        .lock()
        .map(|mut guard| guard.is_allowed(&key, Instant::now()))
        .unwrap_or(true)
}

fn forwarded_ip(headers: &HeaderMap) -> Option<String> {
    if let Some(ip) = headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<IpAddr>().ok())
    {
        return Some(ip.to_string());
    }
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|raw| raw.split(',').next())
        .and_then(|s| s.trim().parse::<IpAddr>().ok())
        .map(|ip| ip.to_string())
}

fn client_key(peer: Option<SocketAddr>, headers: &HeaderMap) -> String {
    match peer {
        Some(addr) if !addr.ip().is_loopback() => addr.ip().to_string(),
        Some(addr) => forwarded_ip(headers).unwrap_or_else(|| addr.ip().to_string()),
        None => forwarded_ip(headers).unwrap_or_else(|| "unknown".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_limiter_enforces_per_ip_and_global_bounds_and_resets_after_window() {
        let mut limiter = LoginLimiter::new();
        let start = Instant::now();
        for _ in 0..LOGIN_PER_IP_LIMIT {
            assert!(limiter.is_allowed("203.0.113.1", start));
        }
        assert!(!limiter.is_allowed("203.0.113.1", start));
        assert!(limiter.is_allowed("203.0.113.2", start));

        let after = start + LOGIN_WINDOW + Duration::from_secs(1);
        assert!(limiter.is_allowed("203.0.113.1", after));

        let mut global_limiter = LoginLimiter::new();
        for i in 0..LOGIN_GLOBAL_LIMIT {
            assert!(global_limiter.is_allowed(&format!("198.51.100.{}", i % 250), start));
        }
        assert!(!global_limiter.is_allowed("198.51.100.251", start));
    }

    #[test]
    fn client_key_prefers_non_loopback_peer_and_falls_back_to_forwarded_header() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", "198.51.100.9, 10.0.0.1".parse().unwrap());
        let direct: SocketAddr = "203.0.113.7:44321".parse().unwrap();
        assert_eq!(client_key(Some(direct), &headers), "203.0.113.7");
        let loopback: SocketAddr = "127.0.0.1:44321".parse().unwrap();
        assert_eq!(client_key(Some(loopback), &headers), "198.51.100.9");
        assert_eq!(client_key(None, &HeaderMap::new()), "unknown");
    }
}
