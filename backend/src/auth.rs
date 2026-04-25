use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, HeaderValue, StatusCode, request::Parts},
};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use uuid::Uuid;

/// Cookie name we use for the session JWT. HttpOnly + Secure (in prod) + SameSite=Strict.
pub const SESSION_COOKIE: &str = "signalhouse_session";
/// Per-IP/min cap for unauthenticated endpoints: login, signup, invite validation.
const IP_UNAUTH_CAPACITY: u32 = 5;

/// Build the Set-Cookie header value for issuing a session.
///
/// `secure` is wired from the COOKIE_SECURE env var so dev (http://localhost) can
/// still receive the cookie. Production deployments must run with COOKIE_SECURE=1.
pub fn session_cookie(token: &str, secure: bool) -> HeaderValue {
    // 30 days — matches our JWT exp.
    let max_age = 30 * 24 * 60 * 60;
    let secure_flag = if secure { "; Secure" } else { "" };
    let value = format!(
        "{name}={token}; HttpOnly{secure_flag}; SameSite=Strict; Path=/; Max-Age={max_age}",
        name = SESSION_COOKIE,
        token = token,
        secure_flag = secure_flag,
        max_age = max_age
    );
    HeaderValue::from_str(&value).expect("cookie value should be ASCII")
}

/// Clear the session cookie by re-issuing it with Max-Age=0.
pub fn clear_session_cookie(secure: bool) -> HeaderValue {
    let secure_flag = if secure { "; Secure" } else { "" };
    let value = format!(
        "{name}=; HttpOnly{secure_flag}; SameSite=Strict; Path=/; Max-Age=0",
        name = SESSION_COOKIE,
        secure_flag = secure_flag,
    );
    HeaderValue::from_str(&value).expect("cookie value should be ASCII")
}

/// Pull the session JWT out of the Cookie header. Returns the value of the
/// `signalhouse_session=` cookie if present, otherwise None.
fn extract_cookie_token(parts: &Parts) -> Option<String> {
    let header = parts
        .headers
        .get(axum::http::header::COOKIE)?
        .to_str()
        .ok()?;
    for cookie in header.split(';') {
        let cookie = cookie.trim();
        if let Some(rest) = cookie.strip_prefix(SESSION_COOKIE)
            && let Some(rest) = rest.strip_prefix('=')
        {
            return Some(rest.to_string());
        }
    }
    None
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub: String, // user id
    pub exp: usize,
}

pub fn create_token(user_id: Uuid, secret: &str) -> String {
    let expiration = chrono::Utc::now()
        .checked_add_signed(chrono::Duration::days(30))
        .expect("valid timestamp")
        .timestamp() as usize;

    let claims = Claims {
        sub: user_id.to_string(),
        exp: expiration,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .expect("token creation failed")
}

pub fn verify_token(token: &str, secret: &str) -> Option<Uuid> {
    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .ok()?;

    Uuid::parse_str(&token_data.claims.sub).ok()
}

/// Origin of the credential used by this request. Used by handlers that need to either
/// stamp agent attribution on writes (`Token { id, ... }`) or refuse certain operations
/// to API tokens entirely (e.g. token CRUD itself, which requires a real session).
#[derive(Debug, Clone)]
pub enum AuthSource {
    /// Browser session: JWT in the httpOnly cookie or in an Authorization: Bearer header.
    /// These never carry token-scope restrictions.
    Session,
    /// Long-lived API token (`shp_…`). Carries scopes and a token id we can stamp.
    Token {
        token_id: Uuid,
        token_name: String,
        scopes: Vec<crate::tokens::Scope>,
    },
}

/// Extractor that resolves a user_id and the origin of the credential.
///
/// Three credential paths, tried in order:
///   1. Session JWT in the `signalhouse_session` cookie.
///   2. `Authorization: Bearer shp_…` — long-lived API token (DB-backed lookup).
///   3. `Authorization: Bearer <jwt>` — fallback for CLI tooling and existing tests.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: Uuid,
    pub source: AuthSource,
}

impl AuthUser {
    /// True if this request is coming from an API-token-authenticated agent.
    pub fn is_agent(&self) -> bool {
        matches!(self.source, AuthSource::Token { .. })
    }

    /// True if the request used a browser/user session rather than a long-lived API token.
    pub fn is_session(&self) -> bool {
        matches!(self.source, AuthSource::Session)
    }

    /// The api_tokens.id, if any. Used to stamp `posted_via_token_id` on writes.
    pub fn token_id(&self) -> Option<Uuid> {
        match &self.source {
            AuthSource::Token { token_id, .. } => Some(*token_id),
            _ => None,
        }
    }

    /// Scopes carried by the credential. Sessions are unrestricted (returned as
    /// "all three").
    pub fn scopes(&self) -> Vec<crate::tokens::Scope> {
        match &self.source {
            AuthSource::Token { scopes, .. } => scopes.clone(),
            AuthSource::Session => vec![
                crate::tokens::Scope::Read,
                crate::tokens::Scope::Write,
                crate::tokens::Scope::Admin,
            ],
        }
    }

    /// Convenience scope check for handlers.
    pub fn require_scope(&self, need: crate::tokens::Scope) -> Result<(), StatusCode> {
        if crate::tokens::satisfies(&self.scopes(), need) {
            Ok(())
        } else {
            Err(StatusCode::FORBIDDEN)
        }
    }

    /// Mutating routes should use this instead of spelling out token scope logic.
    pub fn require_write(&self) -> Result<(), StatusCode> {
        self.require_scope(crate::tokens::Scope::Write)
    }

    /// Operations that bind a real person (password changes, legal signatures,
    /// destructive privacy actions) must not be accessible to API tokens.
    pub fn require_session(&self) -> Result<(), StatusCode> {
        if self.is_session() {
            Ok(())
        } else {
            Err(StatusCode::FORBIDDEN)
        }
    }
}

/// Guard against IP-level bursts before we even hit the DB.
pub(crate) fn enforce_unauth_ip_limit(
    peer: SocketAddr,
    headers: &HeaderMap,
    tag: &'static str,
) -> Result<(), StatusCode> {
    let ip = crate::ratelimit::client_ip(headers, peer.ip());
    crate::ratelimit::check_ip(ip, tag, IP_UNAUTH_CAPACITY, 60)
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
    JwtSecret: axum::extract::FromRef<S>,
    sqlx::PgPool: axum::extract::FromRef<S>,
{
    type Rejection = StatusCode;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // 1) Session cookie wins.
        let resolved: AuthUser = if let Some(jwt) = extract_cookie_token(parts) {
            let secret: JwtSecret = axum::extract::FromRef::from_ref(state);
            let user_id = verify_token(&jwt, &secret.0).ok_or(StatusCode::UNAUTHORIZED)?;
            AuthUser {
                user_id,
                source: AuthSource::Session,
            }
        } else {
            // 2/3) Authorization: Bearer <something>.
            let bearer = parts
                .headers
                .get("Authorization")
                .and_then(|v| v.to_str().ok())
                .and_then(|h| h.strip_prefix("Bearer "));
            let bearer = bearer.ok_or(StatusCode::UNAUTHORIZED)?;

            if crate::tokens::looks_like_api_token(bearer) {
                let pool: sqlx::PgPool = axum::extract::FromRef::from_ref(state);
                resolve_api_token(bearer, &pool).await?
            } else {
                let secret: JwtSecret = axum::extract::FromRef::from_ref(state);
                let user_id = verify_token(bearer, &secret.0).ok_or(StatusCode::UNAUTHORIZED)?;
                AuthUser {
                    user_id,
                    source: AuthSource::Session,
                }
            }
        };

        // Rate-limit gate. Sessions get a generous quota; API tokens get a tighter one
        // split between read and write. The AuthUser extractor is the natural choke point
        // because every protected handler goes through it exactly once.
        //
        // The bucket key for sessions is the user_id (so opening 5 browser tabs shares
        // a quota). For tokens it's the token_id (so two tokens for the same user don't
        // share a quota — important for service vs. interactive agents).
        let bucket_key = match &resolved.source {
            AuthSource::Session => resolved.user_id,
            AuthSource::Token { token_id, .. } => *token_id,
        };
        let is_session = matches!(resolved.source, AuthSource::Session);
        if let Err(_retry) = crate::ratelimit::check(bucket_key, is_session, &parts.method) {
            // We can't easily attach Retry-After to the rejection here (rejections collapse
            // to a StatusCode by design), so the surface area is the bare 429. Handlers
            // that want richer info can call ratelimit::check themselves on hot paths.
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }

        // Per-token usage tracking — fire-and-forget so it doesn't sit on the request path.
        // Only fires for token-auth requests; sessions are not metered.
        if let AuthSource::Token { token_id, .. } = &resolved.source {
            let pool: sqlx::PgPool = axum::extract::FromRef::from_ref(state);
            let token_id = *token_id;
            let method = parts.method.as_str().to_string();
            let path = parts.uri.path().to_string();
            tokio::spawn(async move {
                crate::usage::record(&pool, token_id, &method, &path).await;
            });
        }

        Ok(resolved)
    }
}

/// Look up an API token by hash, validate it, return the AuthUser. Also bumps
/// `last_used_at` (debounced — every minute at most per token) so the user can see when
/// their agent last fired.
async fn resolve_api_token(plaintext: &str, pool: &sqlx::PgPool) -> Result<AuthUser, StatusCode> {
    let hash = crate::tokens::hash_token(plaintext);
    // Single round trip; index `idx_api_tokens_hash_active` makes this O(log n).
    let row = sqlx::query_as::<_, ApiTokenRow>(
        r#"SELECT id, user_id, name, scopes, expires_at, revoked_at, last_used_at
           FROM api_tokens
           WHERE token_hash = $1"#,
    )
    .bind(&hash)
    .fetch_optional(pool)
    .await
    .map_err(|e| {
        tracing::error!("api token lookup failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?
    .ok_or(StatusCode::UNAUTHORIZED)?;

    if !is_token_active(row.revoked_at, row.expires_at, chrono::Utc::now()) {
        return Err(StatusCode::UNAUTHORIZED);
    }

    // Debounced last_used_at touch: only write if it's been > 60s since the last update.
    // This keeps a 1000-req/min agent from hammering one row.
    let stale = match row.last_used_at {
        None => true,
        Some(ts) => (chrono::Utc::now() - ts) > chrono::Duration::seconds(60),
    };
    if stale {
        // Best-effort; failure here doesn't block the request.
        let _ = sqlx::query("UPDATE api_tokens SET last_used_at = NOW() WHERE id = $1")
            .bind(row.id)
            .execute(pool)
            .await;
    }

    let scopes = crate::tokens::parse_scopes(&row.scopes);
    Ok(AuthUser {
        user_id: row.user_id,
        source: AuthSource::Token {
            token_id: row.id,
            token_name: row.name,
            scopes,
        },
    })
}

/// Pure predicate: is a token allowed to authenticate right now?
///
/// Extracted so we can unit-test the policy without standing up a DB. The rule:
///   * Revoked tokens are dead immediately.
///   * Expired tokens are dead at-and-after their `expires_at`.
///   * Otherwise active.
pub fn is_token_active(
    revoked_at: Option<chrono::DateTime<chrono::Utc>>,
    expires_at: Option<chrono::DateTime<chrono::Utc>>,
    now: chrono::DateTime<chrono::Utc>,
) -> bool {
    if revoked_at.is_some() {
        return false;
    }
    !matches!(expires_at, Some(exp) if exp <= now)
}

#[derive(sqlx::FromRow)]
struct ApiTokenRow {
    id: Uuid,
    user_id: Uuid,
    name: String,
    scopes: Vec<String>,
    expires_at: Option<chrono::DateTime<chrono::Utc>>,
    revoked_at: Option<chrono::DateTime<chrono::Utc>>,
    last_used_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Clone)]
pub struct JwtSecret(pub String);

/// Shared steward check — true if the caller's user row has `role = 'steward'`.
///
/// Previously hardcoded `linkedin_id = 'jepson001'` which broke as soon as multiple stewards
/// existed and made the test fixture impossible to portably re-seed. Role is the right axis.
pub async fn is_steward(auth: &AuthUser, pool: &sqlx::PgPool) -> bool {
    sqlx::query_scalar::<_, String>("SELECT role FROM users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .map(|r| r == "steward")
        .unwrap_or(false)
}

/// Steward-only route that also respects API-token admin scope.
///
/// Browser sessions are allowed when the user is a steward. API tokens must belong to a
/// steward AND carry the explicit `admin` scope. This keeps a read/write automation token
/// from performing moderation or global configuration mutations.
pub async fn require_steward_or_admin_token(
    auth: &AuthUser,
    pool: &sqlx::PgPool,
) -> Result<(), StatusCode> {
    if !is_steward(auth, pool).await {
        return Err(StatusCode::FORBIDDEN);
    }
    match &auth.source {
        AuthSource::Session => Ok(()),
        AuthSource::Token { scopes, .. }
            if crate::tokens::satisfies(scopes, crate::tokens::Scope::Admin) =>
        {
            Ok(())
        }
        AuthSource::Token { .. } => Err(StatusCode::FORBIDDEN),
    }
}

/// Steward-only route that must be driven by an actual browser/user session.
pub async fn require_steward_session(
    auth: &AuthUser,
    pool: &sqlx::PgPool,
) -> Result<(), StatusCode> {
    auth.require_session()?;
    if is_steward(auth, pool).await {
        Ok(())
    } else {
        Err(StatusCode::FORBIDDEN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_roundtrip_returns_original_user_id() {
        let secret = "test-secret-do-not-use-in-prod-32by";
        let user_id = Uuid::new_v4();
        let token = create_token(user_id, secret);
        let recovered = verify_token(&token, secret).expect("token should verify");
        assert_eq!(recovered, user_id);
    }

    #[test]
    fn token_with_wrong_secret_is_rejected() {
        let user_id = Uuid::new_v4();
        let token = create_token(user_id, "secret-a-secret-a-secret-a-secret");
        assert!(verify_token(&token, "secret-b-secret-b-secret-b-secret").is_none());
    }

    #[test]
    fn malformed_token_is_rejected() {
        assert!(verify_token("not.a.token", "secret-a-secret-a-secret-a-secret").is_none());
        assert!(verify_token("", "secret-a-secret-a-secret-a-secret").is_none());
    }

    #[test]
    fn session_cookie_includes_security_attrs_when_secure_set() {
        let v = session_cookie("shp_test", true)
            .to_str()
            .unwrap()
            .to_string();
        assert!(v.starts_with("signalhouse_session=shp_test;"));
        assert!(v.contains("HttpOnly"));
        assert!(v.contains("Secure"));
        assert!(v.contains("SameSite=Strict"));
        assert!(v.contains("Path=/"));
        assert!(v.contains("Max-Age=2592000")); // 30 days
    }

    #[test]
    fn session_cookie_omits_secure_attr_in_dev() {
        let v = session_cookie("shp_test", false)
            .to_str()
            .unwrap()
            .to_string();
        assert!(v.contains("HttpOnly"));
        assert!(!v.contains("; Secure"));
    }

    #[test]
    fn clear_session_cookie_zero_max_age() {
        let v = clear_session_cookie(false).to_str().unwrap().to_string();
        assert!(v.contains("Max-Age=0"));
        assert!(v.contains("signalhouse_session=;"));
    }

    /// The `extract_cookie_token` helper is module-private so we exercise it through a
    /// constructed `Parts`. We stitch a fake header into a request just for the test.
    #[test]
    fn extract_cookie_token_finds_session_among_other_cookies() {
        let req = axum::http::Request::builder()
            .header(
                "Cookie",
                "theme=dark; signalhouse_session=eyJabc.def; tz=UTC",
            )
            .body(())
            .unwrap();
        let (parts, _) = req.into_parts();
        let token = extract_cookie_token(&parts);
        assert_eq!(token.as_deref(), Some("eyJabc.def"));
    }

    #[test]
    fn extract_cookie_token_returns_none_when_missing() {
        let req = axum::http::Request::builder()
            .header("Cookie", "theme=dark; tz=UTC")
            .body(())
            .unwrap();
        let (parts, _) = req.into_parts();
        assert!(extract_cookie_token(&parts).is_none());
    }

    #[test]
    fn extract_cookie_token_returns_none_with_no_cookie_header() {
        let req = axum::http::Request::builder().body(()).unwrap();
        let (parts, _) = req.into_parts();
        assert!(extract_cookie_token(&parts).is_none());
    }

    // ── is_token_active policy ─────────────────────────────────────────────────────

    #[test]
    fn is_token_active_unrevoked_unexpired_is_active() {
        let now = chrono::Utc::now();
        assert!(is_token_active(None, None, now));
        assert!(is_token_active(
            None,
            Some(now + chrono::Duration::hours(1)),
            now
        ));
    }

    #[test]
    fn is_token_active_revoked_is_inactive_regardless_of_expiry() {
        let now = chrono::Utc::now();
        let revoked_yesterday = now - chrono::Duration::days(1);
        // Revoked yesterday, would-have-expired-far-in-the-future: still dead.
        assert!(!is_token_active(
            Some(revoked_yesterday),
            Some(now + chrono::Duration::days(30)),
            now
        ));
        // Revoked yesterday, never had an expiry: still dead.
        assert!(!is_token_active(Some(revoked_yesterday), None, now));
    }

    #[test]
    fn is_token_active_expired_is_inactive() {
        let now = chrono::Utc::now();
        let one_second_ago = now - chrono::Duration::seconds(1);
        // expires_at == now is treated as expired (exclusive lower bound for "active").
        assert!(!is_token_active(None, Some(now), now));
        assert!(!is_token_active(None, Some(one_second_ago), now));
    }

    #[test]
    fn is_token_active_handles_far_future_expiry() {
        let now = chrono::Utc::now();
        // 100 years out.
        let exp = now + chrono::Duration::days(365 * 100);
        assert!(is_token_active(None, Some(exp), now));
    }
}
