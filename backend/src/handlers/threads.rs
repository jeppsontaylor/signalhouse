use crate::models::*;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use sqlx::PgPool;

#[derive(Deserialize)]
pub struct ThreadListParams {
    pub page: Option<i64>,
    pub limit: Option<i64>,
    /// Cursor: return threads older than this thread's last_activity_at.
    pub before: Option<uuid::Uuid>,
    /// `all` (default), `public`, `vault_only`. Non-signers asking for `vault_only`
    /// or `all` transparently get public-only — we never surface vault threads to
    /// non-signers regardless of what they request.
    pub vault_filter: Option<String>,
}

/// GET /api/rooms/:slug/threads — list threads in a room. Single round-trip JOIN,
/// paginated. Server-side filtering enforces vault visibility:
///   * Non-signers: vault threads never returned, regardless of `vault_filter`.
///   * Signers: filter by `vault_filter` param.
pub async fn list_threads(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(slug): Path<String>,
    Query(params): Query<ThreadListParams>,
) -> Result<Json<Vec<ThreadWithAuthor>>, AppError> {
    let limit = params.limit.unwrap_or(50).clamp(1, 200);
    let page = params.page.unwrap_or(1).max(1);
    let offset = (page - 1) * limit;

    let room_id = sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM rooms WHERE slug = $1")
        .bind(&slug)
        .fetch_optional(&pool)
        .await
        .map_err(AppError::from)?
        .ok_or(AppError::NotFound)?;

    let signer = crate::vault_nda::is_signer(&pool, auth.user_id).await;
    let mode = parse_vault_filter(params.vault_filter.as_deref(), signer);
    let synth_visible = crate::settings::is_synthetic_visible(&pool).await;

    let rows = sqlx::query_as::<_, ThreadJoinRow>(
        r#"
        SELECT
            t.id, t.room_id, t.author_id, t.title, t.pinned, t.reply_count,
            t.last_activity_at, t.status, t.git_export_path, t.created_at, t.posted_via_token_id, t.is_vault_only,
            u.id              AS u_id,
            u.linkedin_id     AS u_linkedin_id,
            u.display_name    AS u_display_name,
            u.anonymous_name  AS u_anonymous_name,
            u.is_anonymous    AS u_is_anonymous,
            u.is_synthetic    AS u_is_synthetic,
            u.avatar_url      AS u_avatar_url,
            u.title           AS u_title,
            u.company         AS u_company,
            u.city            AS u_city,
            u.bio             AS u_bio,
            u.role            AS u_role,
            u.status          AS u_status,
            u.dm_permission   AS u_dm_permission,
            u.nda_signed_at   AS u_nda_signed_at,
            u.reputation_score AS u_reputation_score,
            u.created_at      AS u_created_at
        FROM threads t
        JOIN users u ON u.id = t.author_id
        WHERE t.room_id = $1
          AND ($2::BOOL OR t.is_vault_only = FALSE)
          AND ($3::BOOL OR t.is_vault_only = TRUE)
          AND ($6::BOOL OR u.is_synthetic = FALSE)
          AND ($7::UUID IS NULL OR t.last_activity_at < (SELECT last_activity_at FROM threads WHERE id = $7))
        ORDER BY t.pinned DESC, t.last_activity_at DESC
        LIMIT $4 OFFSET $5
        "#,
    )
    .bind(room_id)
    .bind(mode.include_vault)   // $2
    .bind(mode.include_public)  // $3
    .bind(limit)                // $4
    .bind(offset)               // $5
    .bind(synth_visible)        // $6 — true to allow synthetic-authored rows
    .bind(params.before)        // $7 — cursor for infinite-scroll clients
    .fetch_all(&pool)
    .await
    .map_err(AppError::from)?;

    let result = rows
        .into_iter()
        .map(ThreadJoinRow::into_with_author)
        .collect();
    Ok(Json(result))
}

/// Resolved vault filter after applying the "non-signers can't see vault" rule.
///
/// `include_vault` and `include_public` form the WHERE-clause boolean gates —
/// the SQL pattern is `($X OR <col-matches>)` which collapses to true when the flag
/// is true and to the column predicate otherwise.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct VaultFilterMode {
    pub include_vault: bool,
    pub include_public: bool,
}

/// Parse the client-supplied `vault_filter` param, enforcing that non-signers can
/// never see vault threads regardless of what they asked for.
pub fn parse_vault_filter(raw: Option<&str>, is_signer: bool) -> VaultFilterMode {
    match raw.unwrap_or("all") {
        "vault_only" if is_signer => VaultFilterMode {
            include_vault: true,
            include_public: false,
        },
        "public" => VaultFilterMode {
            include_vault: false,
            include_public: true,
        },
        // "all" is the default. For non-signers this still excludes vault — the SQL
        // gate below enforces it by dropping include_vault to false.
        _ if is_signer => VaultFilterMode {
            include_vault: true,
            include_public: true,
        },
        _ => VaultFilterMode {
            include_vault: false,
            include_public: true,
        },
    }
}

#[derive(sqlx::FromRow)]
struct ThreadJoinRow {
    id: uuid::Uuid,
    room_id: uuid::Uuid,
    author_id: uuid::Uuid,
    title: String,
    pinned: bool,
    reply_count: i32,
    last_activity_at: Option<chrono::DateTime<chrono::Utc>>,
    status: String,
    git_export_path: Option<String>,
    created_at: Option<chrono::DateTime<chrono::Utc>>,
    posted_via_token_id: Option<uuid::Uuid>,
    is_vault_only: bool,
    u_id: uuid::Uuid,
    u_linkedin_id: String,
    u_display_name: String,
    u_anonymous_name: Option<String>,
    u_is_anonymous: bool,
    u_is_synthetic: bool,
    u_avatar_url: Option<String>,
    u_title: Option<String>,
    u_company: Option<String>,
    u_city: Option<String>,
    u_bio: Option<String>,
    u_role: String,
    u_status: String,
    u_dm_permission: String,
    u_nda_signed_at: Option<chrono::DateTime<chrono::Utc>>,
    u_reputation_score: i32,
    u_created_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl ThreadJoinRow {
    fn into_with_author(self) -> ThreadWithAuthor {
        let author = PublicUser::from(User {
            id: self.u_id,
            linkedin_id: self.u_linkedin_id,
            linkedin_url: String::new(),
            full_name: String::new(),
            display_name: self.u_display_name,
            anonymous_name: self.u_anonymous_name,
            is_anonymous: self.u_is_anonymous,
            is_synthetic: self.u_is_synthetic,
            avatar_url: self.u_avatar_url,
            title: self.u_title,
            company: self.u_company,
            city: self.u_city,
            bio: self.u_bio,
            role: self.u_role,
            status: self.u_status,
            dm_permission: self.u_dm_permission,
            invite_count: 0,
            max_invites: 0,
            invited_by: None,
            nda_signed_at: self.u_nda_signed_at,
            reputation_score: self.u_reputation_score,
            created_at: self.u_created_at,
            password_hash: None,
            failed_login_count: 0,
            locked_until: None,
            last_login_at: None,
        });
        ThreadWithAuthor {
            thread: Thread {
                id: self.id,
                room_id: self.room_id,
                author_id: self.author_id,
                title: self.title,
                pinned: self.pinned,
                reply_count: self.reply_count,
                last_activity_at: self.last_activity_at,
                status: self.status,
                git_export_path: self.git_export_path,
                created_at: self.created_at,
                posted_via_token_id: self.posted_via_token_id,
                is_vault_only: self.is_vault_only,
            },
            author,
        }
    }
}

/// POST /api/rooms/:slug/threads — create a new thread (and its first post) in one transaction.
pub async fn create_thread(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(slug): Path<String>,
    Json(req): Json<CreateThreadRequest>,
) -> Result<Json<Thread>, StatusCode> {
    auth.require_write()?;

    if req.title.trim().is_empty() || req.title.len() > 300 {
        return Err(StatusCode::BAD_REQUEST);
    }
    if req.content.trim().is_empty() || req.content.len() > 50_000 {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Vault-only threads can only be created by Vault NDA signers. Enforce BEFORE
    // opening the transaction so a non-signer doesn't even waste a tx slot.
    if req.is_vault_only && !crate::vault_nda::is_signer(&pool, auth.user_id).await {
        return Err(StatusCode::FORBIDDEN);
    }

    let mut tx = pool.begin().await.map_err(internal)?;

    let room_id = sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM rooms WHERE slug = $1")
        .bind(&slug)
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;

    let token_id = auth.token_id();
    let thread = sqlx::query_as::<_, Thread>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count, posted_via_token_id, is_vault_only)
           VALUES ($1, $2, $3, 1, $4, $5) RETURNING *"#,
    )
    .bind(room_id)
    .bind(auth.user_id)
    .bind(&req.title)
    .bind(token_id)
    .bind(req.is_vault_only)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    sqlx::query(
        "INSERT INTO posts (thread_id, author_id, content, image_url, posted_via_token_id) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(thread.id)
    .bind(auth.user_id)
    .bind(&req.content)
    .bind(&req.image_url)
    .bind(token_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(Json(thread))
}

/// GET /api/threads/:id — get thread detail with author in one round trip.
///
/// Vault gate: non-signers asking for a vault thread get **404**, not 403 — we never
/// confirm the existence of vault content to anyone outside the pool. The backend
/// query pattern is "match by id AND (not vault OR caller is signer)".
pub async fn get_thread(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<Json<ThreadWithAuthor>, StatusCode> {
    let signer = crate::vault_nda::is_signer(&pool, auth.user_id).await;
    let row = sqlx::query_as::<_, ThreadJoinRow>(
        r#"
        SELECT
            t.id, t.room_id, t.author_id, t.title, t.pinned, t.reply_count,
            t.last_activity_at, t.status, t.git_export_path, t.created_at, t.posted_via_token_id, t.is_vault_only,
            u.id AS u_id, u.linkedin_id AS u_linkedin_id, u.display_name AS u_display_name,
            u.anonymous_name AS u_anonymous_name, u.is_anonymous AS u_is_anonymous,
            u.is_synthetic AS u_is_synthetic, u.avatar_url AS u_avatar_url,
            u.title AS u_title, u.company AS u_company, u.city AS u_city, u.bio AS u_bio,
            u.role AS u_role, u.status AS u_status, u.dm_permission AS u_dm_permission,
            u.nda_signed_at AS u_nda_signed_at, u.reputation_score AS u_reputation_score,
            u.created_at AS u_created_at
        FROM threads t JOIN users u ON u.id = t.author_id
        WHERE t.id = $1 AND (t.is_vault_only = FALSE OR $2::BOOL)
        "#,
    )
    .bind(id)
    .bind(signer)
    .fetch_optional(&pool)
    .await
    .map_err(internal)?
    .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(row.into_with_author()))
}

/// DELETE /api/threads/:id — author-only.
pub async fn delete_thread(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<StatusCode, StatusCode> {
    auth.require_write()?;

    let author_id =
        sqlx::query_scalar::<_, uuid::Uuid>("SELECT author_id FROM threads WHERE id = $1")
            .bind(id)
            .fetch_optional(&pool)
            .await
            .map_err(internal)?
            .ok_or(StatusCode::NOT_FOUND)?;

    if author_id != auth.user_id {
        return Err(StatusCode::FORBIDDEN);
    }

    // posts cascade via FK; post_feedback now cascades via migration 0004.
    sqlx::query("DELETE FROM threads WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/threads/:id/export — admin-only markdown download.
///
/// Deliberately does not write into `../product_threads` at request time. Production
/// exports should either be downloaded by the steward or handed to a configured job/volume.
pub async fn export_thread(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<Response, StatusCode> {
    crate::auth::require_steward_or_admin_token(&auth, &pool).await?;

    let thread = sqlx::query_as::<_, Thread>("SELECT * FROM threads WHERE id = $1")
        .bind(id)
        .fetch_optional(&pool)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;

    let posts = sqlx::query_as::<_, Post>(
        "SELECT * FROM posts WHERE thread_id = $1 ORDER BY created_at ASC",
    )
    .bind(id)
    .fetch_all(&pool)
    .await
    .map_err(internal)?;

    let mut content = format!("# {}\n\n", thread.title);
    for post in posts {
        content.push_str(&format!(
            "### Author: {}\n{}\n\n",
            post.author_id, post.content
        ));
    }

    let slug = sanitize_slug(&thread.title);
    if slug.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    sqlx::query("UPDATE threads SET status = 'building', git_export_path = NULL WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(internal)?;

    let filename = format!("{}.md", slug);
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/markdown; charset=utf-8"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename=\"{}\"", filename)).map_err(|e| {
            tracing::error!("invalid export filename header: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?,
    );

    Ok((headers, content).into_response())
}

/// POST /api/threads/:id/complete
pub async fn complete_thread(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<Json<Thread>, StatusCode> {
    crate::auth::require_steward_or_admin_token(&auth, &pool).await?;
    let updated = sqlx::query_as::<_, Thread>(
        "UPDATE threads SET status = 'completed' WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .map_err(internal)?;
    Ok(Json(updated))
}

/// PUT /api/admin/threads/:id/reset
pub async fn reset_thread(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<Json<Thread>, StatusCode> {
    crate::auth::require_steward_or_admin_token(&auth, &pool).await?;
    let updated = sqlx::query_as::<_, Thread>(
        "UPDATE threads SET status = 'open', git_export_path = NULL WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .map_err(internal)?;
    Ok(Json(updated))
}

/// Slugify a thread title for file export. ASCII alphanumeric + hyphens only,
/// trimmed and capped at 80 chars to avoid filesystem path length issues.
pub fn sanitize_slug(title: &str) -> String {
    let mut s: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    // Collapse runs of '-' into a single '-'.
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    s.trim_matches('-').chars().take(80).collect()
}

fn internal(e: sqlx::Error) -> StatusCode {
    tracing::error!("threads handler db error: {}", e);
    StatusCode::INTERNAL_SERVER_ERROR
}

#[cfg(test)]
mod tests {
    use super::sanitize_slug;

    #[test]
    fn slug_preserves_alphanumerics() {
        assert_eq!(sanitize_slug("Hello World 42"), "hello-world-42");
    }

    #[test]
    fn slug_strips_path_traversal_attempts() {
        assert_eq!(sanitize_slug("../../etc/passwd"), "etc-passwd");
        assert_eq!(sanitize_slug("foo/../bar"), "foo-bar");
        assert!(!sanitize_slug("Anything").contains('/'));
    }

    #[test]
    fn slug_collapses_separators() {
        assert_eq!(sanitize_slug("a--b   c"), "a-b-c");
    }

    #[test]
    fn slug_strips_leading_and_trailing_separators() {
        assert_eq!(sanitize_slug("---hello---"), "hello");
    }

    #[test]
    fn slug_handles_pure_punctuation() {
        assert_eq!(sanitize_slug("!!!"), "");
        assert_eq!(sanitize_slug("    "), "");
    }

    #[test]
    fn slug_enforces_length_cap() {
        let long_title = "a".repeat(500);
        assert_eq!(sanitize_slug(&long_title).len(), 80);
    }

    #[test]
    fn slug_normalizes_unicode_to_separators() {
        // Non-ASCII chars become separators (then collapsed/trimmed).
        assert_eq!(sanitize_slug("Café résumé"), "caf-r-sum");
    }

    // ── Vault filter policy ──────────────────────────────────────────────────

    #[test]
    fn vault_filter_non_signer_can_never_see_vault() {
        // No matter what they ask for, non-signers get public-only.
        for raw in [
            None,
            Some("all"),
            Some("vault_only"),
            Some("public"),
            Some("garbage"),
        ] {
            let m = super::parse_vault_filter(raw, false);
            assert!(!m.include_vault, "non-signer leaked vault for {raw:?}");
            assert!(m.include_public, "non-signer missed public for {raw:?}");
        }
    }

    #[test]
    fn vault_filter_signer_all_includes_both() {
        let m = super::parse_vault_filter(Some("all"), true);
        assert!(m.include_vault);
        assert!(m.include_public);
    }

    #[test]
    fn vault_filter_signer_public_excludes_vault() {
        let m = super::parse_vault_filter(Some("public"), true);
        assert!(!m.include_vault);
        assert!(m.include_public);
    }

    #[test]
    fn vault_filter_signer_vault_only_excludes_public() {
        let m = super::parse_vault_filter(Some("vault_only"), true);
        assert!(m.include_vault);
        assert!(!m.include_public);
    }

    #[test]
    fn vault_filter_unknown_values_behave_like_all_for_signers() {
        // Forward-compat: a new enum value we don't recognise should not lock
        // people out — fall back to the safest permissive mode for their role.
        let m = super::parse_vault_filter(Some("future-mode"), true);
        assert!(m.include_vault);
        assert!(m.include_public);
    }
}
