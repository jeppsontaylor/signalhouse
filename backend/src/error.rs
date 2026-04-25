//! API error type with stable error codes.
//!
//! New code (and refactors of existing handlers) should return `ApiResult<T>`
//! and use `ApiError` variants. The wire format is intentionally narrow:
//!
//! ```json
//! { "error": { "code": "auth.unauthorized", "message": "..." } }
//! ```
//!
//! Stable `code` strings are the contract: agents and frontends pattern-match
//! on the code, never on the human-readable `message`. Codes are namespaced
//! `<domain>.<reason>` and live in [`code`].
//!
//! The HTTP status is derived from the variant (see [`ApiError::status`]).
//!
//! Trace correlation: callers should include the `x-trace-id` response header
//! when reporting errors. The middleware in [`crate::request_id`] sets this on
//! every response, including error responses.
//!
//! ## Migration plan
//!
//! Existing handlers return `Result<_, StatusCode>`. They keep working — this
//! module is additive. As we touch handlers we convert them one at a time. The
//! `From<StatusCode> for ApiError` impl below makes incremental adoption easy.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

/// Stable, machine-readable error codes. **Adding/changing a code is a
/// public-API change** — it MUST go through the same review as any other
/// contract change (see `agent/owner-map.json`).
///
/// Naming convention: `<domain>.<reason>`, all lowercase, dot-separated, no
/// abbreviations. Aim for a small, stable vocabulary.
//
// dead_code: handlers still return ad-hoc errors today; ApiError is the
// migration target (Phase 6). Until then these constants are reachable only
// from `ApiError::code()` and the snapshot tests, which the bin's reachability
// analysis treats as dead. Allowing keeps the public API contract intact.
#[allow(dead_code)]
pub mod code {
    // ─── auth ─────────────────────────────────────────────────────────────────
    pub const AUTH_UNAUTHORIZED: &str = "auth.unauthorized";
    pub const AUTH_FORBIDDEN: &str = "auth.forbidden";
    pub const AUTH_LOCKED_OUT: &str = "auth.locked_out";
    pub const AUTH_INVALID_CREDENTIALS: &str = "auth.invalid_credentials";
    pub const AUTH_SCOPE_INSUFFICIENT: &str = "auth.scope_insufficient";
    pub const AUTH_SESSION_REQUIRED: &str = "auth.session_required";
    pub const AUTH_CSRF: &str = "auth.csrf";

    // ─── rate limit ───────────────────────────────────────────────────────────
    pub const RATE_LIMITED: &str = "rate.limited";

    // ─── validation ───────────────────────────────────────────────────────────
    pub const VALIDATION: &str = "validation.invalid";
    pub const VALIDATION_BODY_TOO_LARGE: &str = "validation.body_too_large";

    // ─── resource ─────────────────────────────────────────────────────────────
    pub const NOT_FOUND: &str = "resource.not_found";
    pub const CONFLICT: &str = "resource.conflict";
    pub const GONE: &str = "resource.gone";

    // ─── vault / NDA ──────────────────────────────────────────────────────────
    pub const VAULT_NDA_NOT_SIGNED: &str = "vault.nda_not_signed";
    pub const VAULT_NDA_VERSION_MISMATCH: &str = "vault.nda_version_mismatch";

    // ─── infra ────────────────────────────────────────────────────────────────
    pub const INTERNAL: &str = "internal.unexpected";
    pub const DB_UNAVAILABLE: &str = "internal.db_unavailable";
    pub const TIMEOUT: &str = "internal.timeout";
    pub const NOT_IMPLEMENTED: &str = "internal.not_implemented";
}

/// API error variants. Each variant maps to a stable [`code`] string and an
/// HTTP status. Variants carry an optional human-readable detail string for
/// the `message` field; do NOT put structured data there — add a new variant
/// (or extend the JSON shape carefully) if you need that.
// dead_code: handlers migrate to ApiError in Phase 6; until then most
// variants are constructed only by the snapshot tests in this file.
#[allow(dead_code)]
#[derive(Debug)]
pub enum ApiError {
    Unauthorized(&'static str),
    Forbidden(&'static str),
    SessionRequired(&'static str),
    ScopeInsufficient(&'static str),
    InvalidCredentials,
    LockedOut(&'static str),
    Csrf,

    RateLimited,

    Validation(String),
    BodyTooLarge,

    NotFound(&'static str),
    Conflict(&'static str),
    Gone(&'static str),

    VaultNdaNotSigned,
    VaultNdaVersionMismatch,

    NotImplemented(&'static str),
    Timeout,
    DbUnavailable,
    /// Catch-all. Avoid in new code — prefer a specific variant. The string is
    /// included in the response in debug builds and elided in release.
    Internal(String),
}

impl ApiError {
    pub fn code(&self) -> &'static str {
        match self {
            ApiError::Unauthorized(_) => code::AUTH_UNAUTHORIZED,
            ApiError::Forbidden(_) => code::AUTH_FORBIDDEN,
            ApiError::SessionRequired(_) => code::AUTH_SESSION_REQUIRED,
            ApiError::ScopeInsufficient(_) => code::AUTH_SCOPE_INSUFFICIENT,
            ApiError::InvalidCredentials => code::AUTH_INVALID_CREDENTIALS,
            ApiError::LockedOut(_) => code::AUTH_LOCKED_OUT,
            ApiError::Csrf => code::AUTH_CSRF,
            ApiError::RateLimited => code::RATE_LIMITED,
            ApiError::Validation(_) => code::VALIDATION,
            ApiError::BodyTooLarge => code::VALIDATION_BODY_TOO_LARGE,
            ApiError::NotFound(_) => code::NOT_FOUND,
            ApiError::Conflict(_) => code::CONFLICT,
            ApiError::Gone(_) => code::GONE,
            ApiError::VaultNdaNotSigned => code::VAULT_NDA_NOT_SIGNED,
            ApiError::VaultNdaVersionMismatch => code::VAULT_NDA_VERSION_MISMATCH,
            ApiError::NotImplemented(_) => code::NOT_IMPLEMENTED,
            ApiError::Timeout => code::TIMEOUT,
            ApiError::DbUnavailable => code::DB_UNAVAILABLE,
            ApiError::Internal(_) => code::INTERNAL,
        }
    }

    pub fn status(&self) -> StatusCode {
        match self {
            ApiError::Unauthorized(_) | ApiError::InvalidCredentials => StatusCode::UNAUTHORIZED,
            ApiError::Forbidden(_)
            | ApiError::SessionRequired(_)
            | ApiError::ScopeInsufficient(_)
            | ApiError::Csrf => StatusCode::FORBIDDEN,
            ApiError::LockedOut(_) => StatusCode::TOO_MANY_REQUESTS,
            ApiError::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            ApiError::Validation(_) => StatusCode::BAD_REQUEST,
            ApiError::BodyTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            ApiError::NotFound(_) => StatusCode::NOT_FOUND,
            ApiError::Conflict(_) => StatusCode::CONFLICT,
            ApiError::Gone(_) => StatusCode::GONE,
            ApiError::VaultNdaNotSigned | ApiError::VaultNdaVersionMismatch => {
                StatusCode::FORBIDDEN
            }
            ApiError::NotImplemented(_) => StatusCode::NOT_IMPLEMENTED,
            ApiError::Timeout => StatusCode::REQUEST_TIMEOUT,
            ApiError::DbUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            ApiError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// User-safe message. Sensitive details stay in tracing logs.
    pub fn message(&self) -> String {
        match self {
            ApiError::Unauthorized(m)
            | ApiError::Forbidden(m)
            | ApiError::SessionRequired(m)
            | ApiError::ScopeInsufficient(m)
            | ApiError::LockedOut(m)
            | ApiError::NotFound(m)
            | ApiError::Conflict(m)
            | ApiError::Gone(m)
            | ApiError::NotImplemented(m) => (*m).to_string(),
            ApiError::InvalidCredentials => "invalid username or password".to_string(),
            ApiError::Csrf => "request blocked by CSRF protection".to_string(),
            ApiError::RateLimited => "rate limit exceeded; slow down".to_string(),
            ApiError::Validation(m) => m.clone(),
            ApiError::BodyTooLarge => "request body too large".to_string(),
            ApiError::VaultNdaNotSigned => {
                "Vault access requires signing the current NDA".to_string()
            }
            ApiError::VaultNdaVersionMismatch => {
                "your NDA signature is for a prior version; please re-sign".to_string()
            }
            ApiError::Timeout => "request timed out".to_string(),
            ApiError::DbUnavailable => "service temporarily unavailable".to_string(),
            ApiError::Internal(m) => {
                if cfg!(debug_assertions) {
                    m.clone()
                } else {
                    "internal server error".to_string()
                }
            }
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.code(), self.message())
    }
}

impl std::error::Error for ApiError {}

#[derive(Serialize)]
struct ErrorBody<'a> {
    error: ErrorPayload<'a>,
}

#[derive(Serialize)]
struct ErrorPayload<'a> {
    code: &'a str,
    message: String,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        // Log server-side errors so they show up in the operator's tracing
        // pipeline. 4xx are user-visible and we already rate-limit, so info!
        // is enough; 5xx warrants warn!/error!.
        if status.is_server_error() {
            tracing::error!(
                error.code = self.code(),
                error.message = %self.message(),
                "api error 5xx"
            );
        } else if status == StatusCode::TOO_MANY_REQUESTS {
            tracing::warn!(error.code = self.code(), "rate-limited");
        }

        let body = ErrorBody {
            error: ErrorPayload {
                code: self.code(),
                message: self.message(),
            },
        };
        (status, Json(body)).into_response()
    }
}

/// Ergonomic conversion so `?` works on `Result<_, StatusCode>` callsites
/// during the gradual migration.
impl From<StatusCode> for ApiError {
    fn from(s: StatusCode) -> Self {
        match s {
            StatusCode::UNAUTHORIZED => ApiError::Unauthorized("unauthorized"),
            StatusCode::FORBIDDEN => ApiError::Forbidden("forbidden"),
            StatusCode::TOO_MANY_REQUESTS => ApiError::RateLimited,
            StatusCode::NOT_FOUND => ApiError::NotFound("not found"),
            StatusCode::BAD_REQUEST => ApiError::Validation("bad request".into()),
            StatusCode::CONFLICT => ApiError::Conflict("conflict"),
            StatusCode::PAYLOAD_TOO_LARGE => ApiError::BodyTooLarge,
            StatusCode::REQUEST_TIMEOUT => ApiError::Timeout,
            StatusCode::SERVICE_UNAVAILABLE => ApiError::DbUnavailable,
            StatusCode::NOT_IMPLEMENTED => ApiError::NotImplemented("not implemented"),
            other if other.is_server_error() => ApiError::Internal(format!("upstream {}", other)),
            other => ApiError::Internal(format!("status {}", other)),
        }
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        match e {
            sqlx::Error::RowNotFound => ApiError::NotFound("not found"),
            sqlx::Error::PoolTimedOut => ApiError::DbUnavailable,
            sqlx::Error::PoolClosed => ApiError::DbUnavailable,
            other => {
                // Don't leak the SQL error to clients; log it.
                tracing::error!("sqlx: {}", other);
                ApiError::Internal(format!("sqlx: {}", other))
            }
        }
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(e: serde_json::Error) -> Self {
        ApiError::Validation(format!("invalid JSON: {}", e))
    }
}

/// Sugar for handlers.
#[allow(dead_code)] // see `code` module — handler migration is Phase 6
pub type ApiResult<T> = Result<T, ApiError>;

// ─── tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use axum::http::StatusCode;

    #[tokio::test]
    async fn into_response_emits_stable_shape() {
        let err = ApiError::Unauthorized("nope");
        let res = err.into_response();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        let body = to_bytes(res.into_body(), 1024).await.unwrap();
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["error"]["code"], "auth.unauthorized");
        assert_eq!(v["error"]["message"], "nope");
    }

    #[tokio::test]
    async fn rate_limited_is_429() {
        let err = ApiError::RateLimited;
        let res = err.into_response();
        assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
        let body = to_bytes(res.into_body(), 1024).await.unwrap();
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["error"]["code"], "rate.limited");
    }

    #[tokio::test]
    async fn validation_message_is_passed_through() {
        let err = ApiError::Validation("display_name too short".into());
        let res = err.into_response();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        let body = to_bytes(res.into_body(), 1024).await.unwrap();
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["error"]["code"], "validation.invalid");
        assert_eq!(v["error"]["message"], "display_name too short");
    }

    #[test]
    fn vault_codes_round_trip() {
        assert_eq!(ApiError::VaultNdaNotSigned.code(), "vault.nda_not_signed");
        assert_eq!(
            ApiError::VaultNdaVersionMismatch.code(),
            "vault.nda_version_mismatch"
        );
        assert_eq!(ApiError::VaultNdaNotSigned.status(), StatusCode::FORBIDDEN);
    }

    #[test]
    fn statuscode_conversion_preserves_intent() {
        let e: ApiError = StatusCode::UNAUTHORIZED.into();
        assert_eq!(e.code(), "auth.unauthorized");
        let e: ApiError = StatusCode::TOO_MANY_REQUESTS.into();
        assert_eq!(e.code(), "rate.limited");
        let e: ApiError = StatusCode::NOT_FOUND.into();
        assert_eq!(e.code(), "resource.not_found");
    }

    #[test]
    fn internal_message_elided_in_release() {
        let e = ApiError::Internal("very specific db state".into());
        // The message contents depend on the build profile; check the code is stable.
        assert_eq!(e.code(), "internal.unexpected");
        assert_eq!(e.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}

// ─── snapshot tests ──────────────────────────────────────────────────────────
//
// One snapshot per variant locks the wire shape. Snapshots live in
// `backend/src/snapshots/error__snapshots__<test_name>.snap` (insta default).
// Any drift fails the build; review accepted changes with `cargo insta review`.
//
// The `code` strings here are part of the **public API contract** — renaming
// is a breaking change. Coordinate with `@api-lead` (see
// `agent/owner-map.json`).

#[cfg(test)]
mod snapshots {
    use super::*;
    use axum::body::to_bytes;
    use insta::assert_json_snapshot;
    use serde_json::Value;

    async fn render(err: ApiError) -> Value {
        let response = err.into_response();
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    #[tokio::test]
    async fn unauthorized() {
        assert_json_snapshot!(render(ApiError::Unauthorized("missing credentials")).await);
    }
    #[tokio::test]
    async fn forbidden() {
        assert_json_snapshot!(render(ApiError::Forbidden("steward only")).await);
    }
    #[tokio::test]
    async fn session_required() {
        assert_json_snapshot!(render(ApiError::SessionRequired("session cookie required")).await);
    }
    #[tokio::test]
    async fn scope_insufficient() {
        assert_json_snapshot!(
            render(ApiError::ScopeInsufficient("token lacks 'write' scope")).await
        );
    }
    #[tokio::test]
    async fn invalid_credentials() {
        assert_json_snapshot!(render(ApiError::InvalidCredentials).await);
    }
    #[tokio::test]
    async fn locked_out() {
        assert_json_snapshot!(render(ApiError::LockedOut("account locked for 15 minutes")).await);
    }
    #[tokio::test]
    async fn csrf() {
        assert_json_snapshot!(render(ApiError::Csrf).await);
    }
    #[tokio::test]
    async fn rate_limited() {
        assert_json_snapshot!(render(ApiError::RateLimited).await);
    }
    #[tokio::test]
    async fn validation() {
        assert_json_snapshot!(
            render(ApiError::Validation(
                "display_name must be 2..=40 characters".to_string()
            ))
            .await
        );
    }
    #[tokio::test]
    async fn body_too_large() {
        assert_json_snapshot!(render(ApiError::BodyTooLarge).await);
    }
    #[tokio::test]
    async fn not_found() {
        assert_json_snapshot!(render(ApiError::NotFound("thread not found")).await);
    }
    #[tokio::test]
    async fn conflict() {
        assert_json_snapshot!(render(ApiError::Conflict("username already taken")).await);
    }
    #[tokio::test]
    async fn gone() {
        assert_json_snapshot!(render(ApiError::Gone("invitation already claimed")).await);
    }
    #[tokio::test]
    async fn vault_nda_not_signed() {
        assert_json_snapshot!(render(ApiError::VaultNdaNotSigned).await);
    }
    #[tokio::test]
    async fn vault_nda_version_mismatch() {
        assert_json_snapshot!(render(ApiError::VaultNdaVersionMismatch).await);
    }
    #[tokio::test]
    async fn not_implemented() {
        assert_json_snapshot!(render(ApiError::NotImplemented("Phase 5 deliverable")).await);
    }
    #[tokio::test]
    async fn timeout() {
        assert_json_snapshot!(render(ApiError::Timeout).await);
    }
    #[tokio::test]
    async fn db_unavailable() {
        assert_json_snapshot!(render(ApiError::DbUnavailable).await);
    }
    #[tokio::test]
    async fn internal_message_redacted_in_release() {
        // Snapshot the outer JSON shape — the inner `message` string differs by
        // build profile, but the `code` is stable.
        assert_json_snapshot!(render(ApiError::Internal("very specific db state".into())).await);
    }

    /// Locks the StatusCode → ApiError code mapping table.
    #[tokio::test]
    async fn status_code_conversion_table() {
        let cases = [
            StatusCode::UNAUTHORIZED,
            StatusCode::FORBIDDEN,
            StatusCode::TOO_MANY_REQUESTS,
            StatusCode::NOT_FOUND,
            StatusCode::BAD_REQUEST,
            StatusCode::CONFLICT,
            StatusCode::PAYLOAD_TOO_LARGE,
            StatusCode::REQUEST_TIMEOUT,
            StatusCode::SERVICE_UNAVAILABLE,
            StatusCode::NOT_IMPLEMENTED,
            StatusCode::INTERNAL_SERVER_ERROR,
        ];
        let mapping: Vec<_> = cases
            .into_iter()
            .map(|sc| {
                let err: ApiError = sc.into();
                serde_json::json!({ "status": sc.as_u16(), "code": err.code() })
            })
            .collect();
        assert_json_snapshot!(mapping);
    }
}
