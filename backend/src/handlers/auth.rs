//! Authentication handlers.
//!
//! Auth model: username (stored in `users.linkedin_id`) + argon2id password hash.
//! Invite-code gated at signup. Account lockout after 5 failures in 15 minutes.
//! Per-IP rate limit on login/signup/invites via `enforce_unauth_ip_limit`.
//!
//! When the user has no email (MVP constraint), password reset goes through the
//! Steward console (`PUT /api/admin/users/:id/reset-password`), not a self-serve
//! email-link flow.
//!
//! ## SECURITY — known production gaps before user-facing deploy
//!
//! This module is the strongest part of the auth surface; it is **not** the
//! mock that earlier docs described. But before onboarding real users:
//!
//!   1. **No email column on `users`.** Signup collects `linkedin_url` +
//!      `full_name` only — there is no proof the signer owns either. A user
//!      can claim "Elon Musk" with a real LinkedIn URL and the system will
//!      accept it. Add an email column + verification flow.
//!   2. **No self-serve password reset.** Recovery requires Steward action.
//!      Once email is added, wire a `POST /api/auth/password-reset` flow.
//!   3. **No OAuth / passkey / magic-link.** All three are deferred to the
//!      consuming team. The `LoginRequest` schema is intentionally minimal
//!      so a future `auth_provider` field can be added without breaking
//!      existing browser sessions.
//!
//! See [`LAUNCH_CHECKLIST.md`](../../LAUNCH_CHECKLIST.md) for the full list.

use axum::{
    Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode, header::SET_COOKIE},
    response::IntoResponse,
};
use chrono::Utc;
use serde::Deserialize;
use sqlx::PgPool;
use std::net::SocketAddr;

use crate::auth::{
    JwtSecret, clear_session_cookie, create_token, enforce_unauth_ip_limit, session_cookie,
};
use crate::models::*;
use crate::password::{VerifyOutcome, hash_password, meets_password_policy, verify_password};

/// Total failed attempts allowed inside the sliding window before lockout fires.
const LOCKOUT_THRESHOLD: i32 = 5;
/// How long a lockout lasts once triggered.
const LOCKOUT_DURATION_MINUTES: i64 = 15;
fn cookies_secure() -> bool {
    std::env::var("COOKIE_SECURE")
        .ok()
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

fn auth_response(token: &str, user: PublicUser) -> impl IntoResponse {
    let mut headers = HeaderMap::new();
    headers.insert(SET_COOKIE, session_cookie(token, cookies_secure()));
    (StatusCode::OK, headers, Json(AuthResponse { user }))
}

// ── Login ─────────────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct LoginRequest {
    /// Username. We keep the column name `linkedin_id` for schema continuity but the
    /// wire field is now `username` (aliased so older clients sending `linkedin_id`
    /// still work during the transition).
    #[serde(alias = "linkedin_id")]
    pub username: String,
    pub password: String,
}

pub async fn login(
    State(pool): State<PgPool>,
    State(secret): State<JwtSecret>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Result<axum::response::Response, StatusCode> {
    enforce_unauth_ip_limit(peer, &headers, "auth.login")?;

    // Trim the username to match the unique constraint (CITEXT still needs a trim).
    let username = req.username.trim();
    if username.is_empty() || username.len() > 255 {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Fetch full row — we need the hash + lockout state + status.
    let Some(user) = sqlx::query_as::<_, User>("SELECT * FROM users WHERE linkedin_id = $1")
        .bind(username)
        .fetch_optional(&pool)
        .await
        .map_err(internal)?
    else {
        // Constant-time-ish: run a dummy verify so the response time for "no such user"
        // looks like the response time for "wrong password". Not a strict defence but
        // it raises the bar on username enumeration.
        let _ = hash_password(&req.password);
        return Err(StatusCode::UNAUTHORIZED);
    };

    // Hard rejections before we check the password.
    if user.status == "removed" || user.status == "suspended" {
        return Err(StatusCode::FORBIDDEN);
    }
    let now = Utc::now();
    if let Some(locked_until) = user.locked_until
        && locked_until > now
    {
        return Err(StatusCode::LOCKED);
    }
    let failed_login_count = match user.locked_until {
        Some(locked_until) if locked_until <= now => 0,
        _ => user.failed_login_count,
    };

    // Password check. A user created before we wired passwords (e.g. pre-launch seeds
    // without SEED_ENABLED=1) will have NULL `password_hash` — fail closed.
    let hash = user
        .password_hash
        .as_deref()
        .ok_or(StatusCode::UNAUTHORIZED)?;
    let outcome = verify_password(&req.password, hash).unwrap_or(VerifyOutcome::Mismatch);

    if outcome == VerifyOutcome::Mismatch {
        // Bump counter; apply lockout if we crossed the threshold.
        let new_count = failed_login_count + 1;
        if new_count >= LOCKOUT_THRESHOLD {
            let until = Utc::now() + chrono::Duration::minutes(LOCKOUT_DURATION_MINUTES);
            let _ = sqlx::query(
                "UPDATE users SET failed_login_count = $2, locked_until = $3 WHERE id = $1",
            )
            .bind(user.id)
            .bind(new_count)
            .bind(until)
            .execute(&pool)
            .await;
            return Err(StatusCode::LOCKED);
        }
        let _ = sqlx::query(
            "UPDATE users SET failed_login_count = $2, locked_until = NULL WHERE id = $1",
        )
        .bind(user.id)
        .bind(new_count)
        .execute(&pool)
        .await;
        return Err(StatusCode::UNAUTHORIZED);
    }

    // Success: clear counter, stamp login time, issue token + cookie.
    let _ = sqlx::query(
        "UPDATE users SET failed_login_count = 0, locked_until = NULL, last_login_at = NOW() WHERE id = $1",
    )
    .bind(user.id)
    .execute(&pool)
    .await;

    // Transparent format upgrade: legacy (pre-pepper) hashes get rehashed
    // to v2 on the next successful login, so users move to the stronger
    // format without any UX. We swallow errors here — the login already
    // succeeded; a failed rehash is logged and the user upgrades next time.
    if outcome == VerifyOutcome::OkNeedsRehash
        && let Ok(new_hash) = hash_password(&req.password)
    {
        let res = sqlx::query(
            "UPDATE users SET password_hash = $2, password_hash_version = 'argon2id_v2' WHERE id = $1",
        )
        .bind(user.id)
        .bind(&new_hash)
        .execute(&pool)
        .await;
        if let Err(e) = res {
            tracing::warn!("password rehash to v2 failed for user {}: {}", user.id, e);
        }
    }

    // Supersede any pending or approved password-reset request: a successful
    // login proves the user has the password, so any reset code in flight
    // becomes moot. Without this the reset code stays valid for 24h after
    // the user logged in normally — small window but worth closing.
    let _ = sqlx::query(
        "UPDATE password_reset_requests
         SET status = 'used', used_at = NOW()
         WHERE user_id = $1 AND status IN ('pending', 'approved')",
    )
    .bind(user.id)
    .execute(&pool)
    .await;

    let token = create_token(user.id, &secret.0);
    Ok(auth_response(&token, PublicUser::from(user)).into_response())
}

// ── Signup ────────────────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct SignupRequest {
    pub invite_code: String,
    /// Chosen username. Must be unique.
    #[serde(alias = "linkedin_id")]
    pub username: String,
    pub password: String,
    pub full_name: String,
    #[serde(default)]
    pub display_name: Option<String>,
    /// Optional — purely decorative claim on the profile.
    #[serde(default)]
    pub linkedin_url: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub company: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
}

pub async fn signup(
    State(pool): State<PgPool>,
    State(secret): State<JwtSecret>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<SignupRequest>,
) -> Result<axum::response::Response, StatusCode> {
    enforce_unauth_ip_limit(peer, &headers, "auth.signup")?;

    // Input validation — fail fast before we hit the DB. Backend bounds deliberately
    // mirror the frontend regex so a malicious client can't bypass the UI check.
    let username = req.username.trim();
    if username.len() < 3 || username.len() > 40 {
        return Err(StatusCode::BAD_REQUEST);
    }
    // Usernames must look like a handle: no slashes / spaces / at-signs. Prevents
    // pasting a URL into the username field as well as a range of injection vectors.
    if !username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    if req.full_name.trim().is_empty() || req.full_name.len() > 255 {
        return Err(StatusCode::BAD_REQUEST);
    }
    if meets_password_policy(&req.password).is_err() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let display_name = req
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(req.full_name.trim());
    let linkedin_url = req.linkedin_url.as_deref().map(str::trim).unwrap_or("");

    let password_hash = hash_password(&req.password).map_err(|e| {
        tracing::error!("password hash failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let mut tx = pool.begin().await.map_err(internal)?;

    // Lock the invite row for the duration of the transaction so two parallel signups
    // can't both claim the same code.
    let invite = sqlx::query_as::<_, Invitation>(
        "SELECT * FROM invitations WHERE code = $1 AND status = 'pending' FOR UPDATE",
    )
    .bind(&req.invite_code)
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal)?
    .ok_or(StatusCode::BAD_REQUEST)?;
    let inviter_id = invite.inviter_id.ok_or(StatusCode::BAD_REQUEST)?;

    let user_res = sqlx::query_as::<_, User>(
        r#"INSERT INTO users
            (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio,
             invited_by, password_hash)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
           RETURNING *"#,
    )
    .bind(username)
    .bind(linkedin_url)
    .bind(req.full_name.trim())
    .bind(display_name)
    .bind(&req.title)
    .bind(&req.company)
    .bind(&req.city)
    .bind(&req.bio)
    .bind(inviter_id)
    .bind(&password_hash)
    .fetch_one(&mut *tx)
    .await;

    let user = match user_res {
        Ok(u) => u,
        Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => {
            return Err(StatusCode::CONFLICT);
        }
        Err(e) => {
            tracing::error!("signup user insert failed: {}", e);
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
    };

    sqlx::query(
        "UPDATE invitations SET status = 'claimed', claimed_by = $1, claimed_at = NOW() WHERE id = $2",
    )
    .bind(user.id)
    .bind(invite.id)
    .execute(&mut *tx)
    .await
        .map_err(internal)?;

    sqlx::query("UPDATE users SET invite_count = invite_count + 1 WHERE id = $1")
        .bind(inviter_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    let token = create_token(user.id, &secret.0);
    Ok(auth_response(&token, PublicUser::from(user)).into_response())
}

// ── The rest (unchanged from round 5) ─────────────────────────────────────────────

fn internal(e: sqlx::Error) -> StatusCode {
    tracing::error!("auth handler db error: {}", e);
    StatusCode::INTERNAL_SERVER_ERROR
}

pub async fn sign_nda(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<StatusCode, StatusCode> {
    auth.require_session()?;
    auth.require_write()?;
    sqlx::query("UPDATE users SET nda_signed_at = NOW() WHERE id = $1")
        .bind(auth.user_id)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::OK)
}

pub async fn me(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<User>, StatusCode> {
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(user))
}

pub async fn logout() -> impl IntoResponse {
    let mut headers = HeaderMap::new();
    headers.insert(SET_COOKIE, clear_session_cookie(cookies_secure()));
    (StatusCode::NO_CONTENT, headers)
}

// ── Self-service password change ──────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

/// PUT /api/auth/change-password — authenticated user rotates their own password.
///
/// Requires a valid session (not an API token — tokens shouldn't be able to mutate
/// credentials). Verifies the current password before accepting the new one; clears
/// any stale lockout state. Re-issues the session cookie with a fresh JWT so the
/// user's current tab stays signed in; other open tabs will fall out of sync on
/// their next call (acceptable — password change should be a rare event).
pub async fn change_password(
    State(pool): State<PgPool>,
    State(secret): State<JwtSecret>,
    auth: crate::auth::AuthUser,
    Json(req): Json<ChangePasswordRequest>,
) -> Result<axum::response::Response, StatusCode> {
    // Token-auth'd agents can't touch their owner's password. This is the same
    // no-privilege-escalation fence we have on /api/tokens.
    auth.require_session()?;

    if crate::password::meets_password_policy(&req.new_password).is_err() {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Pull the user so we can verify the current password before touching anything.
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_optional(&pool)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;

    let current_hash = user.password_hash.as_deref().ok_or(StatusCode::FORBIDDEN)?;
    let outcome = crate::password::verify_password(&req.current_password, current_hash)
        .unwrap_or(crate::password::VerifyOutcome::Mismatch);
    if outcome == crate::password::VerifyOutcome::Mismatch {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let new_hash = crate::password::hash_password(&req.new_password).map_err(|e| {
        tracing::error!("password hash failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    sqlx::query(
        r#"UPDATE users
           SET password_hash = $2,
               password_hash_version = 'argon2id_v2',
               failed_login_count = 0,
               locked_until = NULL
           WHERE id = $1"#,
    )
    .bind(user.id)
    .bind(new_hash)
    .execute(&pool)
    .await
    .map_err(internal)?;

    // Refresh the cookie so the current tab doesn't have to re-login immediately.
    let token = create_token(user.id, &secret.0);
    Ok(auth_response(&token, PublicUser::from(user)).into_response())
}
