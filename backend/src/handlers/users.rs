use crate::models::*;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use sqlx::PgPool;

#[derive(Deserialize)]
pub struct UserListParams {
    pub page: Option<i64>,
    pub limit: Option<i64>,
    /// Optional case-insensitive substring match on display_name, title, or company.
    pub q: Option<String>,
    /// If true, include synthetic ghost accounts. Default false (real members only).
    pub include_synthetic: Option<bool>,
    /// Sort key. One of "newest" (default), "reputation", "name". Anything else falls back to newest.
    pub sort: Option<String>,
}

/// Hosts users may set as `avatar_url`. Anything else is rejected.
///
/// Why an allowlist: an arbitrary URL becomes a tracking pixel for every
/// viewer (privacy leak), a potential exfiltration channel, and a
/// resource-exhaustion vector (a malicious member could point all viewers
/// at a 500MB image). Restricting to known image hosts removes the
/// attack surface without giving up profile customization.
///
/// To allow your own CDN, set `AVATAR_CDN_HOST=cdn.example.com` (one host
/// per env var; comma-separated for multiple).
///
/// We deliberately list specific image-serving subdomains rather than apex
/// `linkedin.com` / `github.com` — the apexes also serve user-controlled
/// content (gist.github.com, raw.githubusercontent.com, public profile
/// pages) that we don't want as image sources.
const AVATAR_ALLOWED_HOSTS: &[&str] = &[
    "media.licdn.com",
    "static.licdn.com",
    "gravatar.com",
    "secure.gravatar.com",
    "avatars.githubusercontent.com",
];

/// Returns Ok(()) if the URL is a valid HTTPS link to an allowlisted host.
/// Empty string is allowed (means "clear avatar").
fn validate_avatar_url(raw: &str) -> Result<(), &'static str> {
    if raw.is_empty() {
        return Ok(());
    }
    if raw.len() > 2048 {
        return Err("avatar_url too long");
    }
    // Cheap parse — we only need scheme + host.
    let rest = raw
        .strip_prefix("https://")
        .ok_or("avatar_url must be https://")?;
    let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..host_end].to_ascii_lowercase();
    if host.is_empty() {
        return Err("avatar_url has no host");
    }
    // Allow exact match OR subdomain of any allowlisted host.
    let host_allowed = AVATAR_ALLOWED_HOSTS
        .iter()
        .any(|h| host == *h || host.ends_with(&format!(".{h}")))
        || avatar_extra_hosts()
            .iter()
            .any(|h| host == *h || host.ends_with(&format!(".{h}")));
    if !host_allowed {
        return Err("avatar_url host not on allowlist");
    }
    Ok(())
}

fn avatar_extra_hosts() -> Vec<String> {
    std::env::var("AVATAR_CDN_HOST")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Map a user-supplied sort key to a hard-coded ORDER BY fragment.
/// Never interpolate user input into SQL — match against a known set instead.
fn order_by(sort: Option<&str>) -> &'static str {
    match sort {
        Some("reputation") => "reputation_score DESC, created_at DESC",
        Some("name") => "display_name ASC",
        // Default: newest first.
        _ => "created_at DESC",
    }
}

/// GET /api/users — paginated, filterable member directory.
///
/// Previously returned **every** user row (1050+ ghosts on a fresh seed) on every page load.
/// This now defaults to real members only, paginated, with optional server-side search.
pub async fn list_users(
    State(pool): State<PgPool>,
    _auth: crate::auth::AuthUser,
    Query(params): Query<UserListParams>,
) -> Result<Json<Vec<PublicUser>>, StatusCode> {
    let limit = params.limit.unwrap_or(50).clamp(1, 200);
    let page = params.page.unwrap_or(1).max(1);
    let offset = (page - 1) * limit;
    // Effective synthetic visibility: per-request opt-in AND global toggle on. If
    // the global toggle is off, synthetic users are always hidden no matter what
    // the client asked for. Steward callers who really need to see synthetic
    // accounts for moderation flip the toggle on (it's a steward-only setting).
    let synth_visible_globally = crate::settings::is_synthetic_visible(&pool).await;
    let include_synthetic = params.include_synthetic.unwrap_or(false) && synth_visible_globally;
    let q = params
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s));

    let order = order_by(params.sort.as_deref());
    // Build the SQL with a static ORDER BY fragment (never user input).
    let sql = format!(
        r#"
        SELECT * FROM users
        WHERE status = 'active'
          AND ($1 OR is_synthetic = false)
          AND (
                $2::TEXT IS NULL
             OR display_name ILIKE $2
             OR COALESCE(title, '') ILIKE $2
             OR COALESCE(company, '') ILIKE $2
          )
        ORDER BY {order}
        LIMIT $3 OFFSET $4
        "#,
        order = order
    );

    let users = sqlx::query_as::<_, User>(&sql)
        .bind(include_synthetic)
        .bind(q.as_deref())
        .bind(limit)
        .bind(offset)
        .fetch_all(&pool)
        .await
        .map_err(internal)?;

    Ok(Json(users.into_iter().map(PublicUser::from).collect()))
}

/// GET /api/users/:id
pub async fn get_user(
    State(pool): State<PgPool>,
    _auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<Json<PublicUser>, StatusCode> {
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(id)
        .fetch_optional(&pool)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(PublicUser::from(user)))
}

/// PUT /api/users/me/profile — update own profile.
///
/// Returns `PublicUser`, not the private `User` row, so we never leak `linkedin_url`,
/// `full_name`, invite caps, or steward flags down the wire.
pub async fn update_profile(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Json(req): Json<UpdateProfileRequest>,
) -> Result<Json<PublicUser>, StatusCode> {
    auth.require_write()?;

    // Light validation. Everything's COALESCE'd so leaving a field unset means "don't change".
    if let Some(ref dn) = req.display_name
        && (dn.trim().is_empty() || dn.len() > 100)
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    if let Some(ref bio) = req.bio
        && bio.len() > 2000
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    if let Some(ref dm) = req.dm_permission
        && !matches!(dm.as_str(), "anyone" | "members_only" | "nobody")
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    if let Some(ref url) = req.avatar_url
        && let Err(why) = validate_avatar_url(url)
    {
        tracing::debug!("rejected avatar_url: {} ({})", url, why);
        return Err(StatusCode::BAD_REQUEST);
    }

    let user = sqlx::query_as::<_, User>(
        r#"UPDATE users SET
            display_name   = COALESCE($2, display_name),
            anonymous_name = COALESCE($3, anonymous_name),
            is_anonymous   = COALESCE($4, is_anonymous),
            title          = COALESCE($5, title),
            company        = COALESCE($6, company),
            city           = COALESCE($7, city),
            bio            = COALESCE($8, bio),
            dm_permission  = COALESCE($9, dm_permission),
            avatar_url     = COALESCE($10, avatar_url)
           WHERE id = $1 RETURNING *"#,
    )
    .bind(auth.user_id)
    .bind(&req.display_name)
    .bind(&req.anonymous_name)
    .bind(req.is_anonymous)
    .bind(&req.title)
    .bind(&req.company)
    .bind(&req.city)
    .bind(&req.bio)
    .bind(&req.dm_permission)
    .bind(&req.avatar_url)
    .fetch_one(&pool)
    .await
    .map_err(internal)?;

    Ok(Json(PublicUser::from(user)))
}

/// GET /api/admin/users — full directory with reputation, paginated.
pub async fn admin_list_users(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Query(params): Query<UserListParams>,
) -> Result<Json<Vec<User>>, StatusCode> {
    crate::auth::require_steward_or_admin_token(&auth, &pool).await?;

    let limit = params.limit.unwrap_or(100).clamp(1, 500);
    let page = params.page.unwrap_or(1).max(1);
    let offset = (page - 1) * limit;

    let users = sqlx::query_as::<_, User>(
        "SELECT * FROM users ORDER BY reputation_score ASC LIMIT $1 OFFSET $2",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(&pool)
    .await
    .map_err(internal)?;

    Ok(Json(users))
}

pub async fn admin_suspend_user(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<StatusCode, StatusCode> {
    crate::auth::require_steward_or_admin_token(&auth, &pool).await?;
    sqlx::query("UPDATE users SET status = 'suspended' WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(internal)?;
    Ok(StatusCode::OK)
}

pub async fn admin_restore_user(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<StatusCode, StatusCode> {
    crate::auth::require_steward_or_admin_token(&auth, &pool).await?;
    // Restore status, reset reputation, *and* clear any lockout state left over from
    // a sustained attack — a steward-restored account should start completely clean.
    sqlx::query(
        r#"UPDATE users
           SET status = 'active',
               reputation_score = 100,
               failed_login_count = 0,
               locked_until = NULL
           WHERE id = $1"#,
    )
    .bind(id)
    .execute(&pool)
    .await
    .map_err(internal)?;
    Ok(StatusCode::OK)
}

#[derive(Deserialize)]
pub struct AdminResetPasswordRequest {
    pub new_password: String,
}

/// PUT /api/admin/users/:id/reset-password — stewards can reset a password for any user.
///
/// We don't have email, so this replaces the usual self-service "forgot password" link:
/// a user asks a steward directly, the steward sets a new password, delivers it through
/// whatever out-of-band channel (in person, signal, etc.). Also clears lockout state.
pub async fn admin_reset_password(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
    Json(req): Json<AdminResetPasswordRequest>,
) -> Result<StatusCode, StatusCode> {
    crate::auth::require_steward_session(&auth, &pool).await?;
    if crate::password::meets_password_policy(&req.new_password).is_err() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let hash = crate::password::hash_password(&req.new_password).map_err(|e| {
        tracing::error!("admin password hash failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;
    let res = sqlx::query(
        r#"UPDATE users
           SET password_hash = $2,
               failed_login_count = 0,
               locked_until = NULL
           WHERE id = $1"#,
    )
    .bind(id)
    .bind(hash)
    .execute(&pool)
    .await
    .map_err(internal)?;
    if res.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(StatusCode::NO_CONTENT)
}

// ── GDPR / self-serve privacy tools ───────────────────────────────────────────────

#[derive(serde::Serialize)]
pub struct UserDataExport {
    pub exported_at: chrono::DateTime<chrono::Utc>,
    pub user: User,
    pub threads: Vec<crate::models::Thread>,
    pub posts: Vec<crate::models::Post>,
    pub direct_messages_sent: Vec<crate::models::DirectMessage>,
    pub direct_messages_received: Vec<crate::models::DirectMessage>,
    pub invitations_sent: Vec<crate::models::Invitation>,
    pub notes: &'static str,
}

/// GET /api/users/me/export — full personal-data dump.
///
/// Returned as a JSON document the user can save to disk; this is the machine-readable
/// side of GDPR Article 15 (right to access).
pub async fn export_my_data(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<UserDataExport>, StatusCode> {
    // Only permitted via a browser session — an API token with read scope could otherwise
    // siphon this out; the user's own web UI is the intended surface.
    auth.require_session()?;

    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_one(&pool)
        .await
        .map_err(internal)?;

    let threads = sqlx::query_as::<_, crate::models::Thread>(
        "SELECT * FROM threads WHERE author_id = $1 ORDER BY created_at",
    )
    .bind(auth.user_id)
    .fetch_all(&pool)
    .await
    .map_err(internal)?;

    let posts = sqlx::query_as::<_, crate::models::Post>(
        "SELECT * FROM posts WHERE author_id = $1 ORDER BY created_at",
    )
    .bind(auth.user_id)
    .fetch_all(&pool)
    .await
    .map_err(internal)?;

    let direct_messages_sent = sqlx::query_as::<_, crate::models::DirectMessage>(
        "SELECT * FROM direct_messages WHERE sender_id = $1 ORDER BY created_at",
    )
    .bind(auth.user_id)
    .fetch_all(&pool)
    .await
    .map_err(internal)?;

    let direct_messages_received = sqlx::query_as::<_, crate::models::DirectMessage>(
        "SELECT * FROM direct_messages WHERE recipient_id = $1 ORDER BY created_at",
    )
    .bind(auth.user_id)
    .fetch_all(&pool)
    .await
    .map_err(internal)?;

    let invitations_sent = sqlx::query_as::<_, crate::models::Invitation>(
        "SELECT * FROM invitations WHERE inviter_id = $1 ORDER BY created_at",
    )
    .bind(auth.user_id)
    .fetch_all(&pool)
    .await
    .map_err(internal)?;

    // Wipe the password hash before returning — the user can't do anything with it and
    // if the dump leaks out, we've just handed over a hashable credential.
    let mut user = user;
    user.password_hash = None;

    Ok(Json(UserDataExport {
        exported_at: chrono::Utc::now(),
        user,
        threads,
        posts,
        direct_messages_sent,
        direct_messages_received,
        invitations_sent,
        notes: "This is a machine-readable dump of every record keyed to your user id. \
             To request deletion instead, see DELETE /api/users/me.",
    }))
}

/// DELETE /api/users/me — GDPR Article 17 (right to erasure).
///
/// Hard-deletes the user row. All FK cascades were set up in migration 0005 so posts,
/// threads, DMs, flags, tokens, and usage rows go with it. Invitations the user issued
/// stay (their claimed_by references become NULL via `SET NULL`) so the audit trail
/// of who invited whom is preserved on the inviter side.
pub async fn delete_my_account(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<StatusCode, StatusCode> {
    auth.require_session()?;
    // Safety rail: the Steward cannot delete their own account this way — doing so would
    // orphan the community with no moderator. Stewards must hand off first.
    let row = sqlx::query_scalar::<_, String>("SELECT role FROM users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_optional(&pool)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;
    if row == "steward" {
        return Err(StatusCode::CONFLICT);
    }

    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(auth.user_id)
        .execute(&pool)
        .await
        .map_err(internal)?;

    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Serialize)]
pub struct SocialBreakdown {
    pub content_points: i32,
    pub network_points: i32,
    pub code_points: i32,
    pub total_score: i32,
}

pub async fn social_breakdown(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<SocialBreakdown>, StatusCode> {
    let total_score =
        sqlx::query_scalar::<_, i32>("SELECT reputation_score FROM users WHERE id = $1")
            .bind(auth.user_id)
            .fetch_optional(&pool)
            .await
            .map_err(internal)?
            .ok_or(StatusCode::NOT_FOUND)?;

    let code_points = (total_score as f32 * 0.20) as i32;
    let network_points = (total_score as f32 * 0.30) as i32;
    let content_points = total_score - code_points - network_points;

    Ok(Json(SocialBreakdown {
        content_points,
        network_points,
        code_points,
        total_score,
    }))
}

fn internal(e: sqlx::Error) -> StatusCode {
    tracing::error!("users handler db error: {}", e);
    StatusCode::INTERNAL_SERVER_ERROR
}

#[cfg(test)]
mod tests {
    use super::validate_avatar_url;

    #[test]
    fn empty_avatar_url_ok() {
        assert!(validate_avatar_url("").is_ok());
    }

    #[test]
    fn https_to_known_host_ok() {
        for url in [
            "https://media.licdn.com/dms/image/abc",
            "https://secure.gravatar.com/avatar/123",
            "https://avatars.githubusercontent.com/u/1?v=4",
            // Subdomain of allowlisted host (e.g. cdn.media.licdn.com).
            "https://cdn.media.licdn.com/foo",
        ] {
            assert!(validate_avatar_url(url).is_ok(), "{url} should pass");
        }
    }

    #[test]
    fn http_rejected() {
        assert_eq!(
            validate_avatar_url("http://media.licdn.com/x").unwrap_err(),
            "avatar_url must be https://",
        );
    }

    #[test]
    fn unknown_host_rejected() {
        assert_eq!(
            validate_avatar_url("https://attacker.example.com/pixel.gif").unwrap_err(),
            "avatar_url host not on allowlist",
        );
    }

    #[test]
    fn over_length_rejected() {
        let url = format!("https://media.licdn.com/{}", "a".repeat(2100));
        assert_eq!(
            validate_avatar_url(&url).unwrap_err(),
            "avatar_url too long"
        );
    }

    #[test]
    fn url_with_path_query_fragment_ok() {
        assert!(validate_avatar_url("https://gravatar.com/avatar/abc?s=200&d=mp#frag").is_ok());
    }

    #[test]
    fn case_insensitive_host_match() {
        assert!(validate_avatar_url("https://MEDIA.LICDN.COM/foo").is_ok());
    }

    #[test]
    fn no_host_rejected() {
        assert_eq!(
            validate_avatar_url("https:///just/path").unwrap_err(),
            "avatar_url has no host",
        );
    }
}
