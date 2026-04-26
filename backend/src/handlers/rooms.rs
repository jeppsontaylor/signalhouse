use crate::models::*;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use sqlx::PgPool;

/// GET /api/rooms — list rooms the caller is allowed to see
pub async fn list_rooms(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<Vec<Room>>, StatusCode> {
    let signer = crate::vault_nda::is_signer(&pool, auth.user_id).await;
    let role: String = sqlx::query_scalar("SELECT role FROM users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .unwrap_or_default();
    let is_cxo = role == "cxo" || role == "steward";

    let rooms = sqlx::query_as::<_, Room>(
        "SELECT * FROM rooms WHERE is_private = false
         AND (access_level = 'public'
              OR (access_level = 'vault' AND $1)
              OR (access_level = 'cxo' AND $2))
         ORDER BY sort_order, name",
    )
    .bind(signer)
    .bind(is_cxo)
    .fetch_all(&pool)
    .await
    .map_err(|e| {
        tracing::error!("DB error listing rooms: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    Ok(Json(rooms))
}

/// GET /api/rooms/:slug — get room by slug
pub async fn get_room(
    State(pool): State<PgPool>,
    _auth: crate::auth::AuthUser,
    Path(slug): Path<String>,
) -> Result<Json<Room>, StatusCode> {
    let room = sqlx::query_as::<_, Room>("SELECT * FROM rooms WHERE slug = $1")
        .bind(&slug)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(room))
}

#[derive(Deserialize)]
pub struct CommonsParams {
    pub limit: Option<i64>,
    /// Cursor: return threads older than this thread's last_activity_at.
    pub before: Option<uuid::Uuid>,
    /// `all` (default), `public`, `vault_only`. Non-signers never see vault rows
    /// regardless of request.
    pub vault_filter: Option<String>,
}

/// GET /api/commons — global recent threads, joined to author + room in one round trip.
///
/// Vault filter is applied SERVER-SIDE: non-signers never see vault rows. The SQL
/// pattern `($X::BOOL OR col = Y)` acts as a conditional gate — true when the param
/// allows all, the column predicate otherwise.
pub async fn get_commons(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Query(params): Query<CommonsParams>,
) -> Result<Json<Vec<CommonsThreadResponse>>, AppError> {
    let limit = params.limit.unwrap_or(10).clamp(1, 100);
    let signer = crate::vault_nda::is_signer(&pool, auth.user_id).await;
    let mode = crate::handlers::threads::parse_vault_filter(params.vault_filter.as_deref(), signer);
    // When the global synthetic-visibility toggle is OFF, exclude any thread
    // whose author is a synthetic account. The same predicate is mirrored on
    // every list endpoint so the user-facing experience is consistent.
    let synth_visible = crate::settings::is_synthetic_visible(&pool).await;

    let rows = sqlx::query_as::<_, CommonsRow>(
        r#"
        SELECT
            t.id, t.room_id, t.author_id, t.title, t.pinned, t.reply_count,
            t.last_activity_at, t.status, t.git_export_path, t.created_at, t.posted_via_token_id, t.is_vault_only,
            r.name AS room_name, r.slug AS room_slug,
            u.id AS u_id, u.linkedin_id AS u_linkedin_id, u.display_name AS u_display_name,
            u.anonymous_name AS u_anonymous_name, u.is_anonymous AS u_is_anonymous,
            u.is_synthetic AS u_is_synthetic, u.avatar_url AS u_avatar_url,
            u.title AS u_title, u.company AS u_company, u.city AS u_city, u.bio AS u_bio,
            u.role AS u_role, u.status AS u_status, u.dm_permission AS u_dm_permission,
            u.nda_signed_at AS u_nda_signed_at, u.reputation_score AS u_reputation_score,
            u.created_at AS u_created_at
        FROM threads t
        JOIN rooms r ON r.id = t.room_id AND r.is_private = false
        JOIN users u ON u.id = t.author_id
        WHERE t.status != 'completed'
          AND ($2::BOOL OR t.is_vault_only = FALSE)
          AND ($3::BOOL OR t.is_vault_only = TRUE)
          AND ($4::BOOL OR u.is_synthetic = FALSE)
          AND ($5::UUID IS NULL OR t.last_activity_at < (SELECT last_activity_at FROM threads WHERE id = $5))
        ORDER BY t.last_activity_at DESC
        LIMIT $1
        "#,
    )
    .bind(limit)
    .bind(mode.include_vault)
    .bind(mode.include_public)
    .bind(synth_visible)
    .bind(params.before)
    .fetch_all(&pool)
    .await
    .map_err(AppError::from)?;

    let result: Vec<CommonsThreadResponse> = rows
        .into_iter()
        .map(|r| {
            let author = PublicUser::from(User {
                id: r.u_id,
                linkedin_id: r.u_linkedin_id,
                linkedin_url: String::new(),
                full_name: String::new(),
                display_name: r.u_display_name,
                anonymous_name: r.u_anonymous_name,
                is_anonymous: r.u_is_anonymous,
                is_synthetic: r.u_is_synthetic,
                avatar_url: r.u_avatar_url,
                title: r.u_title,
                company: r.u_company,
                city: r.u_city,
                bio: r.u_bio,
                role: r.u_role,
                status: r.u_status,
                dm_permission: r.u_dm_permission,
                invite_count: 0,
                max_invites: 0,
                invited_by: None,
                nda_signed_at: r.u_nda_signed_at,
                reputation_score: r.u_reputation_score,
                created_at: r.u_created_at,
                password_hash: None,
                failed_login_count: 0,
                locked_until: None,
                last_login_at: None,
            });
            CommonsThreadResponse {
                thread: Thread {
                    id: r.id,
                    room_id: r.room_id,
                    author_id: r.author_id,
                    title: r.title,
                    pinned: r.pinned,
                    reply_count: r.reply_count,
                    last_activity_at: r.last_activity_at,
                    status: r.status,
                    git_export_path: r.git_export_path,
                    created_at: r.created_at,
                    posted_via_token_id: r.posted_via_token_id,
                    is_vault_only: r.is_vault_only,
                },
                author,
                room_name: r.room_name,
                room_slug: r.room_slug,
            }
        })
        .collect();

    Ok(Json(result))
}

#[derive(sqlx::FromRow)]
struct CommonsRow {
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
    room_name: String,
    room_slug: String,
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
