//! Request-id / trace-id middleware.
//!
//! For every request:
//!   1. Read `x-trace-id` (preferred) or `x-request-id` from the inbound
//!      headers, falling back to a fresh UUIDv4.
//!   2. Store the id in the request extensions as [`TraceId`] so handlers
//!      can read it via `Extension<TraceId>` if they want it on the body.
//!   3. Open a tracing span carrying `trace_id` so EVERY log line emitted
//!      while the request is in flight is correlated.
//!   4. Set `x-trace-id` on the response so clients can quote it when
//!      reporting bugs.
//!
//! Why two header names? `x-request-id` is the older convention (Heroku, AWS
//! ALB). `x-trace-id` is what most observability vendors emit today. We accept
//! either inbound and always emit `x-trace-id` outbound.
//!
//! The trace id is opaque to us — we don't validate format strictly. If a
//! client sends garbage we still propagate it back; if you don't want to
//! trust client-supplied ids, set `TRACE_ID_TRUST_INBOUND=0` in the
//! environment.

use axum::{
    extract::Request,
    http::{HeaderName, HeaderValue},
    middleware::Next,
    response::Response,
};
use std::sync::OnceLock;
use tracing::Instrument;

pub const TRACE_ID_HEADER: &str = "x-trace-id";
pub const REQUEST_ID_HEADER: &str = "x-request-id";

/// Newtype the handlers can pull out of extensions.
#[derive(Debug, Clone)]
pub struct TraceId(pub String);

impl AsRef<str> for TraceId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for TraceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn trust_inbound() -> bool {
    static CACHED: OnceLock<bool> = OnceLock::new();
    *CACHED.get_or_init(|| {
        std::env::var("TRACE_ID_TRUST_INBOUND")
            .map(|v| !(v == "0" || v.eq_ignore_ascii_case("false")))
            .unwrap_or(true)
    })
}

/// Bound the size of an inbound trace id so a malicious client can't blow up
/// every log line. UUIDv4 hex is 36 bytes; W3C traceparent is 55. 128 is room
/// to grow without risk.
const MAX_INBOUND_LEN: usize = 128;

fn inbound_id(req: &Request) -> Option<String> {
    if !trust_inbound() {
        return None;
    }
    let headers = req.headers();
    let raw = headers
        .get(TRACE_ID_HEADER)
        .or_else(|| headers.get(REQUEST_ID_HEADER))?;
    let s = raw.to_str().ok()?;
    if s.is_empty() || s.len() > MAX_INBOUND_LEN {
        return None;
    }
    // Allow only printable ASCII (no whitespace, no control chars) so logs stay safe.
    if !s.bytes().all(|b| (0x21..=0x7e).contains(&b)) {
        return None;
    }
    Some(s.to_string())
}

fn mint_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Axum middleware. Wire with `app.layer(middleware::from_fn(trace_id_layer))`.
pub async fn trace_id_layer(mut req: Request, next: Next) -> Response {
    let id = inbound_id(&req).unwrap_or_else(mint_id);
    let trace_id = TraceId(id.clone());
    req.extensions_mut().insert(trace_id);

    let span = tracing::info_span!(
        "http_request",
        trace_id = %id,
        method = %req.method(),
        path = %req.uri().path(),
    );

    let mut response = next.run(req).instrument(span).await;

    // Echo the trace id back so the client can correlate.
    if let Ok(value) = HeaderValue::from_str(&id) {
        response
            .headers_mut()
            .insert(HeaderName::from_static(TRACE_ID_HEADER), value);
    }
    response
}

// ─── tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, body::Body, http::Request as HttpRequest, routing::get};
    use tower::ServiceExt;

    async fn ok_handler() -> &'static str {
        "ok"
    }

    fn app() -> Router {
        Router::new()
            .route("/", get(ok_handler))
            .layer(axum::middleware::from_fn(trace_id_layer))
    }

    #[tokio::test]
    async fn mints_trace_id_when_absent() {
        let res = app()
            .oneshot(HttpRequest::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let id = res
            .headers()
            .get(TRACE_ID_HEADER)
            .expect("x-trace-id missing")
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            uuid::Uuid::parse_str(&id).is_ok(),
            "minted id should be a uuid: {id}"
        );
    }

    #[tokio::test]
    async fn propagates_inbound_trace_id() {
        let res = app()
            .oneshot(
                HttpRequest::builder()
                    .uri("/")
                    .header(TRACE_ID_HEADER, "test-id-12345")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let id = res
            .headers()
            .get(TRACE_ID_HEADER)
            .unwrap()
            .to_str()
            .unwrap();
        assert_eq!(id, "test-id-12345");
    }

    #[tokio::test]
    async fn falls_back_for_garbage_inbound() {
        let res = app()
            .oneshot(
                HttpRequest::builder()
                    .uri("/")
                    .header(TRACE_ID_HEADER, "with space")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let id = res
            .headers()
            .get(TRACE_ID_HEADER)
            .unwrap()
            .to_str()
            .unwrap();
        // Space is rejected by the printable-ASCII check; we mint a uuid.
        assert!(uuid::Uuid::parse_str(id).is_ok());
    }

    #[tokio::test]
    async fn accepts_request_id_alias() {
        let res = app()
            .oneshot(
                HttpRequest::builder()
                    .uri("/")
                    .header(REQUEST_ID_HEADER, "alias-abcd")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let id = res
            .headers()
            .get(TRACE_ID_HEADER)
            .unwrap()
            .to_str()
            .unwrap();
        assert_eq!(id, "alias-abcd");
    }
}
