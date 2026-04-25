//! Client-side error reporter.
//!
//! `POST /api/client-errors` accepts JS exceptions and unhandled promise
//! rejections from the frontend. We **log** them (structured, JSON when
//! `LOG_FORMAT=json`) — we deliberately don't store them in Postgres yet.
//! Wire your log aggregator (Loki / Datadog / Honeycomb) to the backend
//! stderr stream and you'll see them.
//!
//! Why no DB persistence:
//!   * One bad release can produce millions of identical errors. Persisting
//!     turns into an outage by itself.
//!   * Errors sometimes contain PII (URLs with tokens, form values). Logs
//!     have an existing rotation/retention story; the DB does not.
//!   * Operators who want long-term retention point a real aggregator at
//!     the log stream.
//!
//! When you adopt Sentry/Honeycomb/Datadog, replace this handler with the
//! provider's drop-in (or keep this one and run both side-by-side during
//! migration). The frontend contract — what it POSTs — should not change.
//!
//! Auth: **not required**. We want to capture errors that happen before
//! login (signup form crashes, landing-page bugs). Per-IP rate-limited
//! through the same `enforce_unauth_ip_limit` used by `/auth/login`.

use axum::{Json, extract::ConnectInfo, http::HeaderMap, http::StatusCode};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::net::SocketAddr;

#[derive(Deserialize)]
pub struct ClientErrorReport {
    /// Required: the human-readable error message.
    pub message: String,
    /// Optional: full stack trace.
    pub stack: Option<String>,
    /// Optional: the URL the error happened on (router path is enough).
    pub url: Option<String>,
    /// Optional: navigator.userAgent.
    pub user_agent: Option<String>,
    /// Optional: caller-provided release/build identifier.
    pub app_version: Option<String>,
    /// Free-form key/value extra context. Capped at 32 keys; values truncated to 512 chars.
    #[serde(default)]
    pub context: BTreeMap<String, String>,
}

const MAX_MESSAGE_LEN: usize = 4096;
const MAX_STACK_LEN: usize = 16384;
const MAX_URL_LEN: usize = 2048;
const MAX_UA_LEN: usize = 512;
const MAX_VERSION_LEN: usize = 64;
const MAX_CONTEXT_KEYS: usize = 32;
const MAX_CONTEXT_VALUE_LEN: usize = 512;

pub async fn report(
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(mut req): Json<ClientErrorReport>,
) -> Result<StatusCode, StatusCode> {
    // 60/min/IP — generous enough for a real bug burst, tight enough
    // that a malicious client can't fill a log volume cheaply.
    crate::auth::enforce_unauth_ip_limit(peer, &headers, "client_errors")?;

    if req.message.trim().is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }

    truncate(&mut req.message, MAX_MESSAGE_LEN);
    if let Some(s) = req.stack.as_mut() {
        truncate(s, MAX_STACK_LEN);
    }
    if let Some(u) = req.url.as_mut() {
        truncate(u, MAX_URL_LEN);
    }
    if let Some(u) = req.user_agent.as_mut() {
        truncate(u, MAX_UA_LEN);
    }
    if let Some(v) = req.app_version.as_mut() {
        truncate(v, MAX_VERSION_LEN);
    }
    // Trim context: cap key count, truncate values.
    if req.context.len() > MAX_CONTEXT_KEYS {
        let keep: Vec<String> = req.context.keys().take(MAX_CONTEXT_KEYS).cloned().collect();
        req.context.retain(|k, _| keep.contains(k));
    }
    for v in req.context.values_mut() {
        truncate(v, MAX_CONTEXT_VALUE_LEN);
    }

    // Single structured log line. JSON-mode operators get a parse-friendly event.
    tracing::error!(
        target: "client_error",
        message = %req.message,
        stack = req.stack.as_deref().unwrap_or(""),
        url = req.url.as_deref().unwrap_or(""),
        user_agent = req.user_agent.as_deref().unwrap_or(""),
        app_version = req.app_version.as_deref().unwrap_or(""),
        context_count = req.context.len(),
        "client-side error reported",
    );

    Ok(StatusCode::NO_CONTENT)
}

fn truncate(s: &mut String, max: usize) {
    if s.len() > max {
        // Truncate at a char boundary.
        let mut end = max;
        while !s.is_char_boundary(end) && end > 0 {
            end -= 1;
        }
        s.truncate(end);
        s.push_str("…[truncated]");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_keeps_short_strings_intact() {
        let mut s = String::from("hello");
        truncate(&mut s, 100);
        assert_eq!(s, "hello");
    }

    #[test]
    fn truncate_caps_at_limit_with_marker() {
        let mut s = "x".repeat(200);
        truncate(&mut s, 50);
        assert!(s.starts_with("xxxxxxxxxx"));
        assert!(s.ends_with("…[truncated]"));
        // Original content + marker. The marker is multibyte so the byte count
        // exceeds 50; the contract is "truncate the input at the limit, then
        // append the marker", not "result is exactly N bytes".
        assert!(s.len() > 50 && s.len() < 200);
    }

    #[test]
    fn truncate_respects_utf8_char_boundary() {
        // 'é' is two bytes; truncating between them would corrupt.
        let mut s = "éééééé".to_string();
        truncate(&mut s, 5); // would land mid-é
        assert!(s.is_char_boundary(s.len() - "…[truncated]".len()));
    }
}
