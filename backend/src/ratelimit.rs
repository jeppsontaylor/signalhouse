//! Per-credential token-bucket rate limiter.
//!
//! Two policies, picked by request method:
//!   * `read_per_min`  — applies to GET / HEAD / OPTIONS.
//!   * `write_per_min` — applies to POST / PUT / DELETE / PATCH.
//!
//! Real human sessions get a generous default (600 req/min) since cookie auth has
//! UI pacing baked in. API tokens are tighter (60 read / 20 write per minute) so a
//! runaway agent can't hammer the system. Both are configurable per-process via
//! env vars `RL_TOKEN_READ`, `RL_TOKEN_WRITE`, `RL_SESSION_PER_MIN`.
//!
//! The bucket is in-memory (DashMap). No Redis required for a single-node deployment;
//! switch to a centralised store if you ever go multi-node.

use axum::{
    body::Body,
    http::{HeaderValue, Method, StatusCode},
    response::{IntoResponse, Response},
};
use dashmap::DashMap;
use once_cell::sync::Lazy;
use std::time::Instant;
use uuid::Uuid;

/// One bucket per (credential id, kind). Capacity replenishes linearly toward `capacity`
/// at rate `capacity / window_secs` per second.
#[derive(Clone, Copy)]
struct Bucket {
    /// Tokens currently available. Floats so we can replenish smoothly.
    tokens: f64,
    /// Maximum tokens the bucket can hold.
    capacity: f64,
    /// Seconds it takes to refill from 0 -> capacity.
    refill_secs: f64,
    /// Last time we touched the bucket.
    last_refill: Instant,
}

impl Bucket {
    fn new(capacity: u32, refill_secs: u64) -> Self {
        Self {
            tokens: capacity as f64,
            capacity: capacity as f64,
            refill_secs: refill_secs as f64,
            last_refill: Instant::now(),
        }
    }

    /// Try to take one token. Returns the remaining count on success, or
    /// the wall-clock seconds until the next token if rejected.
    fn try_take(&mut self) -> Result<f64, f64> {
        let now = Instant::now();
        let dt = now.duration_since(self.last_refill).as_secs_f64();
        let refill_per_sec = self.capacity / self.refill_secs;
        self.tokens = (self.tokens + dt * refill_per_sec).min(self.capacity);
        self.last_refill = now;

        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            Ok(self.tokens)
        } else {
            // 1 - tokens worth of seconds until we'd next have a full token.
            let needed = 1.0 - self.tokens;
            Err(needed / refill_per_sec)
        }
    }
}

#[derive(Hash, Eq, PartialEq, Clone, Copy)]
enum BucketKind {
    Read,
    Write,
}

#[derive(Hash, Eq, PartialEq, Clone, Copy)]
struct BucketKey {
    cred_id: Uuid,
    kind: BucketKind,
}

/// Singleton store. Cheap: one entry per active credential.
static BUCKETS: Lazy<DashMap<BucketKey, Bucket>> = Lazy::new(DashMap::new);

/// Defaults read once at process start.
static LIMITS: Lazy<Limits> = Lazy::new(|| Limits {
    token_read_per_min: env_u32("RL_TOKEN_READ", 60),
    token_write_per_min: env_u32("RL_TOKEN_WRITE", 20),
    session_per_min: env_u32("RL_SESSION_PER_MIN", 600),
});

struct Limits {
    token_read_per_min: u32,
    token_write_per_min: u32,
    session_per_min: u32,
}

fn env_u32(key: &str, default: u32) -> u32 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Public entry point used directly by the AuthUser extractor before returning.
/// Returns `Ok(remaining)` if the request is allowed, `Err((retry_secs, limit))` otherwise.
pub fn check(cred_id: Uuid, is_session: bool, method: &Method) -> Result<RateState, RetryAfter> {
    let kind = if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        BucketKind::Read
    } else {
        BucketKind::Write
    };

    let (capacity, refill_secs) = if is_session {
        (LIMITS.session_per_min, 60)
    } else {
        match kind {
            BucketKind::Read => (LIMITS.token_read_per_min, 60),
            BucketKind::Write => (LIMITS.token_write_per_min, 60),
        }
    };

    let key = BucketKey { cred_id, kind };
    let mut entry = BUCKETS
        .entry(key)
        .or_insert_with(|| Bucket::new(capacity, refill_secs));

    match entry.try_take() {
        Ok(remaining) => Ok(RateState {
            limit: capacity,
            remaining: remaining as u32,
            reset_secs: refill_secs as u32,
        }),
        Err(retry) => Err(RetryAfter {
            limit: capacity,
            retry_secs: retry.ceil() as u32,
        }),
    }
}

#[allow(dead_code)]
pub struct RateState {
    pub limit: u32,
    pub remaining: u32,
    pub reset_secs: u32,
}

pub struct RetryAfter {
    pub limit: u32,
    pub retry_secs: u32,
}

/// Build a 429 response with the standard headers.
pub fn too_many_requests(info: RetryAfter) -> Response {
    let mut resp = Response::new(Body::from("Rate limit exceeded"));
    *resp.status_mut() = StatusCode::TOO_MANY_REQUESTS;
    let headers = resp.headers_mut();
    headers.insert("X-RateLimit-Limit", HeaderValue::from(info.limit));
    headers.insert("X-RateLimit-Remaining", HeaderValue::from(0));
    headers.insert("Retry-After", HeaderValue::from(info.retry_secs.max(1)));
    resp
}

/// Inject the X-RateLimit-* headers on a successful response.
#[allow(dead_code)]
pub fn annotate(resp: &mut Response, state: RateState) {
    let h = resp.headers_mut();
    h.insert("X-RateLimit-Limit", HeaderValue::from(state.limit));
    h.insert("X-RateLimit-Remaining", HeaderValue::from(state.remaining));
    h.insert("X-RateLimit-Reset", HeaderValue::from(state.reset_secs));
}

// ── IP-based bucket for unauthenticated endpoints ──────────────────────────────────

/// Per-IP, per-path buckets for endpoints that run before AuthUser resolves credentials
/// (`/auth/login`, `/auth/signup`, `/invites/:code`). Separate from the auth bucket so
/// brute-forcing login can't also starve legitimate API traffic on the same IP.
static IP_BUCKETS: Lazy<DashMap<IpBucketKey, Bucket>> = Lazy::new(DashMap::new);

#[derive(Hash, Eq, PartialEq, Clone)]
struct IpBucketKey {
    ip: std::net::IpAddr,
    path_tag: &'static str,
}

/// Check an IP-based bucket. `path_tag` is a static string so a login attempt and a
/// signup attempt don't share a budget.
pub fn check_ip(
    ip: std::net::IpAddr,
    path_tag: &'static str,
    capacity: u32,
    window_secs: u64,
) -> Result<(), RetryAfter> {
    let key = IpBucketKey { ip, path_tag };
    let mut entry = IP_BUCKETS
        .entry(key)
        .or_insert_with(|| Bucket::new(capacity, window_secs));
    match entry.try_take() {
        Ok(_) => Ok(()),
        Err(retry) => Err(RetryAfter {
            limit: capacity,
            retry_secs: retry.ceil() as u32,
        }),
    }
}

/// Extract the remote IP for rate-limiting.
///
/// Prefers the first entry in `X-Forwarded-For` when the request came through a known
/// load balancer (`TRUST_FORWARDED_FOR=1`), otherwise falls back to the caller-supplied
/// direct peer. Unknown-shape headers are ignored; we never trust a user-supplied
/// X-Forwarded-For unless we've been told we're behind a proxy.
pub fn client_ip(headers: &axum::http::HeaderMap, peer: std::net::IpAddr) -> std::net::IpAddr {
    let trust = std::env::var("TRUST_FORWARDED_FOR")
        .ok()
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if !trust {
        return peer;
    }
    if let Some(v) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok())
        && let Some(first) = v.split(',').next()
        && let Ok(parsed) = first.trim().parse::<std::net::IpAddr>()
    {
        return parsed;
    }
    peer
}

/// Strict per-credential override for endpoints that need tighter-than-default budgets.
///
/// Keyed by the tag string so multiple strict buckets per credential don't stomp each
/// other — e.g. one for `/dm/send`, one for `/flags`. Used by handlers that can be
/// especially abusive even within the standard write budget.
static STRICT_BUCKETS: Lazy<DashMap<StrictKey, Bucket>> = Lazy::new(DashMap::new);

#[derive(Hash, Eq, PartialEq, Clone)]
struct StrictKey {
    cred_id: Uuid,
    tag: &'static str,
}

pub fn check_strict(
    cred_id: Uuid,
    tag: &'static str,
    capacity: u32,
    window_secs: u64,
) -> Result<(), RetryAfter> {
    let key = StrictKey { cred_id, tag };
    let mut entry = STRICT_BUCKETS
        .entry(key)
        .or_insert_with(|| Bucket::new(capacity, window_secs));
    match entry.try_take() {
        Ok(_) => Ok(()),
        Err(retry) => Err(RetryAfter {
            limit: capacity,
            retry_secs: retry.ceil() as u32,
        }),
    }
}

impl IntoResponse for RetryAfter {
    fn into_response(self) -> Response {
        too_many_requests(self)
    }
}

#[cfg(test)]
#[allow(unsafe_code)] // env-var mutation in tests is gated behind ENV_LOCK
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::Duration;

    // env vars are process-global; serialize every test that reads or
    // mutates `TRUST_FORWARDED_FOR` so cargo test (which parallelises by
    // default within a binary) can't race a writer against a reader.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn drain(cred_id: Uuid, m: &Method, n: usize) -> usize {
        let mut allowed = 0;
        for _ in 0..n {
            if check(cred_id, false, m).is_ok() {
                allowed += 1;
            }
        }
        allowed
    }

    #[test]
    fn separate_credentials_have_separate_buckets() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        // Each gets its own quota.
        for _ in 0..5 {
            assert!(check(a, false, &Method::GET).is_ok());
            assert!(check(b, false, &Method::GET).is_ok());
        }
    }

    #[test]
    fn write_bucket_is_separate_from_read_bucket() {
        let cred = Uuid::new_v4();
        // Burn some reads — must not affect writes.
        let _ = drain(cred, &Method::GET, 5);
        for _ in 0..5 {
            assert!(check(cred, false, &Method::POST).is_ok());
        }
    }

    #[test]
    fn token_writes_throttle_after_their_default_capacity() {
        let cred = Uuid::new_v4();
        // Default token write = 20/min. Burn 30 in a tight loop; expect ~10 to fail.
        let allowed = drain(cred, &Method::POST, 30);
        assert!(
            (18..=22).contains(&allowed),
            "expected ~20 allowed, got {}",
            allowed
        );
    }

    #[test]
    fn refilling_lets_requests_through_after_a_wait() {
        let cred = Uuid::new_v4();
        // Drain a write bucket.
        let _ = drain(cred, &Method::POST, 25);
        // Sleep just over a full refill interval (60s/20 = 3s per token).
        std::thread::sleep(Duration::from_millis(3_500));
        assert!(check(cred, false, &Method::POST).is_ok());
    }

    // ─── Phase 4 gap fills ───────────────────────────────────────────────────

    /// Capacity invariant under thread-level concurrency.
    ///
    /// Spawn 8 threads, each making `attempts` requests against the same
    /// credential. Total successful takes must equal the bucket capacity.
    /// This is a real-thread version of the loom model in
    /// `tests/loom_token_bucket.rs`.
    #[test]
    fn capacity_invariant_under_concurrent_threads() {
        let cred = Uuid::new_v4();
        let threads = 8;
        let attempts_per_thread = 10;
        let total_attempts = threads * attempts_per_thread; // 80

        let mut handles = Vec::new();
        for _ in 0..threads {
            handles.push(std::thread::spawn(move || {
                let mut allowed = 0;
                for _ in 0..attempts_per_thread {
                    if check(cred, false, &Method::POST).is_ok() {
                        allowed += 1;
                    }
                }
                allowed
            }));
        }
        let total_allowed: usize = handles.into_iter().map(|h| h.join().unwrap()).sum();
        // Default token-write capacity = 20. Bucket also refills slightly
        // during the test (~20/min). Allow a small tolerance for that drift.
        assert!(
            (18..=24).contains(&total_allowed),
            "expected ~20 allowed under concurrency, got {total_allowed} of {total_attempts}"
        );
    }

    // ─── IP-based bucket ─────────────────────────────────────────────────────

    #[test]
    fn ip_bucket_separates_distinct_ips() {
        let a: std::net::IpAddr = "10.0.0.1".parse().unwrap();
        let b: std::net::IpAddr = "10.0.0.2".parse().unwrap();
        for _ in 0..3 {
            assert!(check_ip(a, "test_separates_ips_a", 5, 60).is_ok());
            assert!(check_ip(b, "test_separates_ips_a", 5, 60).is_ok());
        }
    }

    #[test]
    fn ip_bucket_separates_distinct_path_tags() {
        let ip: std::net::IpAddr = "10.0.0.3".parse().unwrap();
        // Drain bucket for tag X.
        for _ in 0..5 {
            assert!(check_ip(ip, "ip_test_tag_x", 5, 60).is_ok());
        }
        // Tag X is now full, but tag Y has its own quota.
        assert!(check_ip(ip, "ip_test_tag_x", 5, 60).is_err());
        assert!(check_ip(ip, "ip_test_tag_y", 5, 60).is_ok());
    }

    #[test]
    fn ip_bucket_enforces_capacity() {
        let ip: std::net::IpAddr = "10.0.0.4".parse().unwrap();
        let mut allowed = 0;
        for _ in 0..10 {
            if check_ip(ip, "ip_test_capacity", 3, 60).is_ok() {
                allowed += 1;
            }
        }
        assert_eq!(allowed, 3, "capacity 3 must allow exactly 3 takes");
    }

    // ─── client_ip header parsing ────────────────────────────────────────────

    fn header_map(pairs: &[(&str, &str)]) -> axum::http::HeaderMap {
        let mut h = axum::http::HeaderMap::new();
        for (k, v) in pairs {
            let name = axum::http::HeaderName::from_bytes(k.as_bytes()).unwrap();
            h.insert(name, axum::http::HeaderValue::from_str(v).unwrap());
        }
        h
    }

    #[test]
    fn client_ip_returns_peer_when_xff_not_trusted() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: callers hold ENV_LOCK so no other test thread is reading
        // TRUST_FORWARDED_FOR while we mutate it.
        unsafe { std::env::remove_var("TRUST_FORWARDED_FOR") };
        let peer: std::net::IpAddr = "192.0.2.10".parse().unwrap();
        let h = header_map(&[("x-forwarded-for", "10.10.10.10, 192.168.1.1")]);
        assert_eq!(client_ip(&h, peer), peer);
    }

    #[test]
    fn client_ip_uses_first_xff_when_trusted() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe { std::env::set_var("TRUST_FORWARDED_FOR", "1") };
        let peer: std::net::IpAddr = "192.0.2.10".parse().unwrap();
        let h = header_map(&[("x-forwarded-for", "10.10.10.10, 192.168.1.1")]);
        let expected: std::net::IpAddr = "10.10.10.10".parse().unwrap();
        assert_eq!(client_ip(&h, peer), expected);
        unsafe { std::env::remove_var("TRUST_FORWARDED_FOR") };
    }

    #[test]
    fn client_ip_falls_back_to_peer_for_garbage_xff() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe { std::env::set_var("TRUST_FORWARDED_FOR", "1") };
        let peer: std::net::IpAddr = "192.0.2.20".parse().unwrap();
        let h = header_map(&[("x-forwarded-for", "not-an-ip, also-bad")]);
        assert_eq!(
            client_ip(&h, peer),
            peer,
            "garbage XFF must fall back to peer"
        );
        unsafe { std::env::remove_var("TRUST_FORWARDED_FOR") };
    }

    #[test]
    fn client_ip_falls_back_when_xff_absent() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        unsafe { std::env::set_var("TRUST_FORWARDED_FOR", "1") };
        let peer: std::net::IpAddr = "192.0.2.30".parse().unwrap();
        let h = axum::http::HeaderMap::new();
        assert_eq!(client_ip(&h, peer), peer);
        unsafe { std::env::remove_var("TRUST_FORWARDED_FOR") };
    }

    // ─── strict bucket ───────────────────────────────────────────────────────

    #[test]
    fn strict_bucket_separates_distinct_tags() {
        let cred = Uuid::new_v4();
        // Drain tag A.
        for _ in 0..5 {
            assert!(check_strict(cred, "strict_tag_a", 5, 60).is_ok());
        }
        assert!(check_strict(cred, "strict_tag_a", 5, 60).is_err());
        // Tag B is fresh.
        assert!(check_strict(cred, "strict_tag_b", 5, 60).is_ok());
    }

    #[test]
    fn strict_bucket_returns_retry_seconds_on_throttle() {
        let cred = Uuid::new_v4();
        for _ in 0..2 {
            assert!(check_strict(cred, "strict_retry", 2, 60).is_ok());
        }
        match check_strict(cred, "strict_retry", 2, 60) {
            Err(retry) => {
                assert_eq!(retry.limit, 2);
                assert!(retry.retry_secs >= 1);
            }
            Ok(_) => panic!("expected throttle"),
        }
    }
}
