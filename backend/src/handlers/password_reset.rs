//! Scrappy out-of-band password reset.
//!
//! No email — the platform is invite-only via LinkedIn so we use a LinkedIn
//! DM as the second factor:
//!
//! 1. User submits username via `POST /api/auth/request-password-reset`
//!    → row inserted with status='pending'.
//! 2. User contacts a steward via LinkedIn DM out-of-band.
//! 3. Steward verifies identity, then approves via Sentinel Hub:
//!    `POST /api/admin/password-reset-requests/:id/approve`
//!    → backend generates a 32-byte random reset code, returns it ONCE
//!    to the steward (also recorded as a sha256 hash in the row), and
//!    sets status='approved' + a 24h expiry.
//! 4. Steward sends the plaintext code to the user via the same LinkedIn DM.
//! 5. User submits username + code + new password via
//!    `POST /api/auth/reset-password`. Backend hashes the submitted code
//!    with sha256, looks up the matching approved row, validates expiry,
//!    re-hashes the new password, marks the row used.
//!
//! The plaintext code is **never** persisted, **never** logged. Only the
//! sha256 fingerprint goes to the DB. A successful login on the same
//! account also supersedes any pending/approved request (in `auth::login`).

use axum::{
    Json,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode},
};
use chrono::{DateTime, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::net::SocketAddr;
use uuid::Uuid;

const CODE_LIFETIME_HOURS: i64 = 24;

/// `POST /api/auth/request-password-reset` — public, IP-rate-limited.
///
/// Always returns 202 Accepted regardless of whether the username exists,
/// to prevent username enumeration. The actual queue insert happens only
/// for real users.
#[derive(Deserialize)]
pub struct RequestRequest {
    pub username: String,
}

pub async fn request_reset(
    State(pool): State<PgPool>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<RequestRequest>,
) -> Result<StatusCode, StatusCode> {
    crate::auth::enforce_unauth_ip_limit(peer, &headers, "auth.request_password_reset")?;

    let username = req.username.trim();
    if username.is_empty() || username.len() > 255 {
        // Behave like the no-such-user branch — opaque success to keep
        // enumeration cost equal across all inputs.
        return Ok(StatusCode::ACCEPTED);
    }

    let user_id: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE linkedin_id = $1 AND status = 'active'")
            .bind(username)
            .fetch_optional(&pool)
            .await
            .map_err(|e| {
                tracing::error!("password reset user lookup failed: {}", e);
                StatusCode::INTERNAL_SERVER_ERROR
            })?;

    let Some(user_id) = user_id else {
        return Ok(StatusCode::ACCEPTED);
    };

    let user_agent = headers
        .get(axum::http::header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.chars().take(512).collect::<String>());
    let ip = client_ip(&headers, peer);

    // Insert OR no-op (one pending per user is enforced by the unique partial
    // index from migration 0012). On conflict we swallow — the user already
    // has a request waiting.
    let _ = sqlx::query(
        r#"INSERT INTO password_reset_requests
            (user_id, status, requester_ip, requester_user_agent)
           VALUES ($1, 'pending', $2, $3)
           ON CONFLICT DO NOTHING"#,
    )
    .bind(user_id)
    .bind(ip.map(|i| i.to_string()))
    .bind(user_agent)
    .execute(&pool)
    .await
    .map_err(|e| {
        tracing::error!("password reset request insert failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    tracing::info!(
        target: "password_reset",
        user_id = %user_id,
        "password reset requested",
    );

    Ok(StatusCode::ACCEPTED)
}

fn client_ip(headers: &HeaderMap, peer: SocketAddr) -> Option<std::net::IpAddr> {
    Some(crate::ratelimit::client_ip(headers, peer.ip()))
}

/// `POST /api/auth/reset-password` — public, IP-rate-limited.
#[derive(Deserialize)]
pub struct ResetRequest {
    pub username: String,
    pub code: String,
    pub new_password: String,
}

pub async fn reset_password(
    State(pool): State<PgPool>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<ResetRequest>,
) -> Result<StatusCode, StatusCode> {
    crate::auth::enforce_unauth_ip_limit(peer, &headers, "auth.reset_password")?;

    let username = req.username.trim();
    if username.is_empty() || username.len() > 255 {
        return Err(StatusCode::BAD_REQUEST);
    }
    if crate::password::meets_password_policy(&req.new_password).is_err() {
        return Err(StatusCode::BAD_REQUEST);
    }
    if req.code.is_empty() || req.code.len() > 256 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let code_hash = sha256_hex(req.code.as_bytes());

    // Atomic claim: find the matching approved row, mark it used, return
    // the user_id in one statement so two concurrent submits can't both
    // succeed. The row only matches if the username + code + status +
    // expiry all align.
    let row: Option<(Uuid, DateTime<Utc>)> = sqlx::query_as(
        r#"
        UPDATE password_reset_requests
           SET status = 'used', used_at = NOW()
         WHERE id = (
            SELECT prr.id
              FROM password_reset_requests prr
              JOIN users u ON u.id = prr.user_id
             WHERE u.linkedin_id = $1
               AND prr.code_hash = $2
               AND prr.status = 'approved'
               AND prr.code_expires_at > NOW()
             ORDER BY prr.requested_at DESC
             LIMIT 1
         )
        RETURNING user_id, used_at
        "#,
    )
    .bind(username)
    .bind(&code_hash)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        tracing::error!("password reset claim failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let (user_id, _used_at) = row.ok_or(StatusCode::UNAUTHORIZED)?;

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
    .bind(user_id)
    .bind(&new_hash)
    .execute(&pool)
    .await
    .map_err(|e| {
        tracing::error!("password reset apply failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    tracing::info!(
        target: "password_reset",
        user_id = %user_id,
        "password reset completed",
    );

    Ok(StatusCode::NO_CONTENT)
}

// ─── steward / admin queue ─────────────────────────────────────────────

#[derive(Serialize)]
pub struct PendingResetRequest {
    pub id: Uuid,
    pub user_id: Uuid,
    pub username: String,
    pub display_name: String,
    pub linkedin_url: Option<String>,
    pub requested_at: DateTime<Utc>,
    pub status: String,
}

/// `GET /api/admin/password-reset-requests` — steward-only. Lists pending
/// requests so the steward knows who to expect a LinkedIn DM from.
pub async fn admin_list_pending(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<Vec<PendingResetRequest>>, StatusCode> {
    crate::auth::require_steward_or_admin_token(&auth, &pool).await?;

    let rows = sqlx::query_as::<
        _,
        (
            Uuid,
            Uuid,
            String,
            String,
            Option<String>,
            DateTime<Utc>,
            String,
        ),
    >(
        r#"
        SELECT prr.id, prr.user_id, u.linkedin_id, u.display_name, u.linkedin_url,
               prr.requested_at, prr.status
          FROM password_reset_requests prr
          JOIN users u ON u.id = prr.user_id
         WHERE prr.status = 'pending'
         ORDER BY prr.requested_at ASC
         LIMIT 200
        "#,
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| {
        tracing::error!("password reset list failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let out = rows
        .into_iter()
        .map(
            |(id, user_id, username, display_name, linkedin_url, requested_at, status)| {
                PendingResetRequest {
                    id,
                    user_id,
                    username,
                    display_name,
                    linkedin_url,
                    requested_at,
                    status,
                }
            },
        )
        .collect();

    Ok(Json(out))
}

#[derive(Serialize)]
pub struct ApproveResponse {
    /// The single-use plaintext code. **Show this to the steward exactly
    /// once** — they should send it via the LinkedIn DM. The server never
    /// returns it again, never logs it, and only stores its sha256 hash.
    pub code: String,
    pub expires_at: DateTime<Utc>,
}

/// `POST /api/admin/password-reset-requests/:id/approve` — steward-only,
/// session-required (no API token can approve).
pub async fn admin_approve(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(request_id): Path<Uuid>,
) -> Result<Json<ApproveResponse>, StatusCode> {
    crate::auth::require_steward_session(&auth, &pool).await?;

    // Generate a 32-byte cryptographically random code, base64url-encoded
    // for friendly LinkedIn-message paste-ability.
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    let code = base64url_no_pad(&bytes);
    let code_hash = sha256_hex(code.as_bytes());
    let expires_at = Utc::now() + chrono::Duration::hours(CODE_LIFETIME_HOURS);

    let updated: Option<(Uuid,)> = sqlx::query_as(
        r#"UPDATE password_reset_requests
              SET status = 'approved',
                  code_hash = $2,
                  code_expires_at = $3,
                  approved_at = NOW(),
                  approved_by_user_id = $4
            WHERE id = $1 AND status = 'pending'
        RETURNING id"#,
    )
    .bind(request_id)
    .bind(&code_hash)
    .bind(expires_at)
    .bind(auth.user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        tracing::error!("password reset approve failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    if updated.is_none() {
        // Not pending — either already approved, used, rejected, or doesn't exist.
        return Err(StatusCode::CONFLICT);
    }

    tracing::info!(
        target: "password_reset",
        request_id = %request_id,
        approved_by = %auth.user_id,
        "password reset approved",
    );

    Ok(Json(ApproveResponse { code, expires_at }))
}

/// `POST /api/admin/password-reset-requests/:id/reject` — steward-only,
/// session-required.
pub async fn admin_reject(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(request_id): Path<Uuid>,
) -> Result<StatusCode, StatusCode> {
    crate::auth::require_steward_session(&auth, &pool).await?;

    let updated: Option<(Uuid,)> = sqlx::query_as(
        r#"UPDATE password_reset_requests
              SET status = 'rejected',
                  rejected_at = NOW(),
                  rejected_by_user_id = $2
            WHERE id = $1 AND status = 'pending'
        RETURNING id"#,
    )
    .bind(request_id)
    .bind(auth.user_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        tracing::error!("password reset reject failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    if updated.is_none() {
        return Err(StatusCode::CONFLICT);
    }

    tracing::info!(
        target: "password_reset",
        request_id = %request_id,
        rejected_by = %auth.user_id,
        "password reset rejected",
    );

    Ok(StatusCode::NO_CONTENT)
}

// ─── helpers ───────────────────────────────────────────────────────────

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{:02x}", b)).collect()
}

/// URL-safe base64 without padding. Avoids the `/`/`+` chars that
/// LinkedIn's link auto-detection sometimes mangles.
fn base64url_no_pad(bytes: &[u8]) -> String {
    use std::fmt::Write;
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((bytes.len() * 4).div_ceil(3));
    let chunks = bytes.chunks_exact(3);
    let remainder = chunks.remainder();
    for c in chunks {
        let n = ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32);
        write!(
            out,
            "{}{}{}{}",
            ALPHABET[((n >> 18) & 0x3f) as usize] as char,
            ALPHABET[((n >> 12) & 0x3f) as usize] as char,
            ALPHABET[((n >> 6) & 0x3f) as usize] as char,
            ALPHABET[(n & 0x3f) as usize] as char,
        )
        .unwrap();
    }
    match remainder.len() {
        1 => {
            let n = (remainder[0] as u32) << 16;
            out.push(ALPHABET[((n >> 18) & 0x3f) as usize] as char);
            out.push(ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        }
        2 => {
            let n = ((remainder[0] as u32) << 16) | ((remainder[1] as u32) << 8);
            out.push(ALPHABET[((n >> 18) & 0x3f) as usize] as char);
            out.push(ALPHABET[((n >> 12) & 0x3f) as usize] as char);
            out.push(ALPHABET[((n >> 6) & 0x3f) as usize] as char);
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_hex_is_64_lowercase_hex() {
        let h = sha256_hex(b"hello");
        assert_eq!(h.len(), 64);
        assert!(
            h.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        // Known vector for "hello".
        assert_eq!(
            h,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
        );
    }

    #[test]
    fn base64url_round_trip_basic_lengths() {
        // Length checks — output should be ceil(len * 4 / 3) without padding.
        assert_eq!(base64url_no_pad(b"").len(), 0);
        assert_eq!(base64url_no_pad(b"f").len(), 2);
        assert_eq!(base64url_no_pad(b"fo").len(), 3);
        assert_eq!(base64url_no_pad(b"foo").len(), 4);
        assert_eq!(base64url_no_pad(b"foob").len(), 6);
        assert_eq!(base64url_no_pad(b"fooba").len(), 7);
        assert_eq!(base64url_no_pad(b"foobar").len(), 8);
    }

    #[test]
    fn base64url_uses_url_safe_alphabet() {
        // 32 zero bytes encode to 'A's only. 32 0xFF bytes use both -/_.
        let zeros = base64url_no_pad(&[0u8; 32]);
        assert!(zeros.chars().all(|c| c == 'A'));
        let ones = base64url_no_pad(&[0xFFu8; 32]);
        // No `+` or `/` ever.
        assert!(!ones.contains('+'));
        assert!(!ones.contains('/'));
        // No `=` padding.
        assert!(!ones.contains('='));
    }

    #[test]
    fn base64url_distinct_inputs_produce_distinct_outputs() {
        let a = base64url_no_pad(&[1u8; 32]);
        let b = base64url_no_pad(&[2u8; 32]);
        assert_ne!(a, b);
    }
}
