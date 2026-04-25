//! Token management endpoints.
//!
//! All endpoints require a *real session* (cookie or JWT-Bearer). API tokens cannot
//! mint other API tokens — that would be a privilege-escalation pit.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::{AuthSource, AuthUser};
use crate::tokens::{Scope, mint_token};

/// Disk shape returned by GET /api/tokens. Plaintext is intentionally absent.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct ApiTokenView {
    pub id: Uuid,
    pub name: String,
    pub token_prefix: String,
    pub scopes: Vec<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct CreateTokenRequest {
    pub name: String,
    /// Subset of {"read", "write", "admin"}. Defaults to ["read"] if empty.
    #[serde(default)]
    pub scopes: Vec<String>,
    /// If set, the token will reject auth attempts after this many days.
    pub expires_in_days: Option<i64>,
}

/// Returned exactly once at creation. The `token` field is the plaintext that the user
/// must save now — it can never be re-derived.
#[derive(Debug, Serialize)]
pub struct CreateTokenResponse {
    #[serde(flatten)]
    pub view: ApiTokenView,
    pub token: String,
}

/// POST /api/tokens — mint a new API token.
pub async fn create(
    State(pool): State<PgPool>,
    auth: AuthUser,
    Json(req): Json<CreateTokenRequest>,
) -> Result<(StatusCode, Json<CreateTokenResponse>), StatusCode> {
    // Real-session-only. An agent shouldn't be able to mint more agents.
    auth.require_session()?;

    if req.name.trim().is_empty() || req.name.len() > 100 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let requested: Vec<Scope> = if req.scopes.is_empty() {
        vec![Scope::Read]
    } else {
        req.scopes
            .iter()
            .map(|s| s.parse::<Scope>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| StatusCode::BAD_REQUEST)?
    };

    // Admin scope is steward-only.
    if requested.contains(&Scope::Admin) {
        crate::auth::require_steward_session(&auth, &pool).await?;
    }

    let scope_strings: Vec<String> = requested.iter().map(|s| s.as_str().to_string()).collect();
    let expires_at = req
        .expires_in_days
        .map(|d| Utc::now() + chrono::Duration::days(d));

    let minted = mint_token();

    let view = sqlx::query_as::<_, ApiTokenView>(
        r#"INSERT INTO api_tokens (user_id, name, token_hash, token_prefix, scopes, expires_at)
           VALUES ($1, $2, $3, $4, $5, $6)
           RETURNING id, name, token_prefix, scopes, expires_at, last_used_at, revoked_at, created_at"#,
    )
    .bind(auth.user_id)
    .bind(req.name.trim())
    .bind(&minted.hash)
    .bind(&minted.prefix)
    .bind(&scope_strings)
    .bind(expires_at)
    .fetch_one(&pool)
    .await
    .map_err(internal)?;

    Ok((
        StatusCode::CREATED,
        Json(CreateTokenResponse {
            view,
            token: minted.plaintext,
        }),
    ))
}

/// GET /api/tokens — list this user's non-revoked tokens.
pub async fn list(
    State(pool): State<PgPool>,
    auth: AuthUser,
) -> Result<Json<Vec<ApiTokenView>>, StatusCode> {
    let rows = sqlx::query_as::<_, ApiTokenView>(
        r#"SELECT id, name, token_prefix, scopes, expires_at, last_used_at, revoked_at, created_at
           FROM api_tokens
           WHERE user_id = $1 AND revoked_at IS NULL
           ORDER BY created_at DESC"#,
    )
    .bind(auth.user_id)
    .fetch_all(&pool)
    .await
    .map_err(internal)?;

    Ok(Json(rows))
}

/// DELETE /api/tokens/:id — revoke. Soft delete (preserves audit trail).
pub async fn revoke(
    State(pool): State<PgPool>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, StatusCode> {
    // Real-session-only — same reasoning as `create`.
    auth.require_session()?;

    let res = sqlx::query(
        r#"UPDATE api_tokens
           SET revoked_at = NOW()
           WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL"#,
    )
    .bind(id)
    .bind(auth.user_id)
    .execute(&pool)
    .await
    .map_err(internal)?;

    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct WhoamiResponse {
    pub user_id: Uuid,
    pub display_name: String,
    pub linkedin_id: Option<String>,
    pub is_agent: bool,
    pub token_id: Option<Uuid>,
    pub token_name: Option<String>,
    pub scopes: Vec<&'static str>,
    pub rate_limit: WhoamiLimits,
}

#[derive(Serialize)]
pub struct WhoamiLimits {
    pub note: &'static str,
    pub reads_per_min: u32,
    pub writes_per_min: u32,
}

/// GET /api/agent/whoami — diagnostic endpoint for agents to verify connection /
/// confirm scope. Returns who they are, what they can do, and the rate-limit budget.
pub async fn whoami(
    State(pool): State<PgPool>,
    auth: AuthUser,
) -> Result<Json<WhoamiResponse>, StatusCode> {
    let user = sqlx::query_as::<_, (String, Option<String>)>(
        "SELECT display_name, linkedin_id::TEXT FROM users WHERE id = $1",
    )
    .bind(auth.user_id)
    .fetch_one(&pool)
    .await
    .map_err(internal)?;

    let (token_id, token_name) = match &auth.source {
        AuthSource::Token {
            token_id,
            token_name,
            ..
        } => (Some(*token_id), Some(token_name.clone())),
        AuthSource::Session => (None, None),
    };

    let scopes: Vec<&'static str> = auth.scopes().iter().map(|s| s.as_str()).collect();

    let rate_limit = if matches!(auth.source, AuthSource::Session) {
        WhoamiLimits {
            note: "Browser sessions get a generous shared budget across all tabs.",
            reads_per_min: env_or("RL_SESSION_PER_MIN", 600),
            writes_per_min: env_or("RL_SESSION_PER_MIN", 600),
        }
    } else {
        WhoamiLimits {
            note: "API tokens are limited per token, separately for reads and writes.",
            reads_per_min: env_or("RL_TOKEN_READ", 60),
            writes_per_min: env_or("RL_TOKEN_WRITE", 20),
        }
    };

    Ok(Json(WhoamiResponse {
        user_id: auth.user_id,
        display_name: user.0,
        linkedin_id: user.1,
        is_agent: auth.is_agent(),
        token_id,
        token_name,
        scopes,
        rate_limit,
    }))
}

fn env_or(key: &str, default: u32) -> u32 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn internal(e: sqlx::Error) -> StatusCode {
    tracing::error!("tokens handler db error: {}", e);
    StatusCode::INTERNAL_SERVER_ERROR
}

#[derive(serde::Deserialize)]
pub struct UsageQuery {
    /// Hours back to include. Defaults to 24, max 168 (7 days).
    pub hours: Option<i64>,
}

#[derive(Serialize)]
pub struct UsageResponse {
    pub token_id: Uuid,
    pub hours: i64,
    pub buckets: Vec<crate::usage::UsageBucket>,
}

/// GET /api/tokens/:id/usage — per-hour, per-endpoint counts for a token.
///
/// Owner-only. API tokens themselves can read their own usage (handy for an agent that
/// wants to self-throttle), but cannot peek at sibling tokens.
pub async fn usage(
    State(pool): State<PgPool>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    axum::extract::Query(q): axum::extract::Query<UsageQuery>,
) -> Result<Json<UsageResponse>, StatusCode> {
    // Confirm the token belongs to the caller. If the caller IS this token, that's
    // also fine — it's a self-introspection call.
    let owner_id = sqlx::query_scalar::<_, Uuid>("SELECT user_id FROM api_tokens WHERE id = $1")
        .bind(id)
        .fetch_optional(&pool)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;

    if owner_id != auth.user_id {
        return Err(StatusCode::FORBIDDEN);
    }

    let hours = q.hours.unwrap_or(24).clamp(1, 168);
    let buckets = crate::usage::fetch(&pool, id, hours)
        .await
        .map_err(internal)?;

    Ok(Json(UsageResponse {
        token_id: id,
        hours,
        buckets,
    }))
}
