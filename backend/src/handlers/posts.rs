use crate::models::*;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use sqlx::PgPool;

#[derive(Deserialize)]
pub struct PostListParams {
    /// 1-based page number. Defaults to 1.
    pub page: Option<i64>,
    /// Page size, clamped to [1, 200]. Defaults to 100.
    pub limit: Option<i64>,
}

/// GET /api/threads/:id/posts — list posts in a thread.
///
/// Single round trip: posts are joined to their authors and to the caller's vote (if any).
/// Replaces the prior two-query + merge-in-Rust implementation. Uses runtime SQL (no
/// compile-time DB requirement) and a flat row struct that we fold into PostWithAuthor.
pub async fn list_posts(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(thread_id): Path<uuid::Uuid>,
    Query(params): Query<PostListParams>,
) -> Result<Json<Vec<PostWithAuthor>>, AppError> {
    let limit = params.limit.unwrap_or(100).clamp(1, 200);
    let page = params.page.unwrap_or(1).max(1);
    let offset = (page - 1) * limit;

    // Vault gate: confirm the thread exists AND (isn't vault OR caller has signed).
    // 404 on either miss — never reveal the existence of a vault thread to a non-signer.
    let signer = crate::vault_nda::is_signer(&pool, auth.user_id).await;
    let thread_ok = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM threads WHERE id = $1 AND (is_vault_only = FALSE OR $2::BOOL)",
    )
    .bind(thread_id)
    .bind(signer)
    .fetch_one(&pool)
    .await
    .map_err(AppError::from)?;
    if thread_ok == 0 {
        return Err(AppError::NotFound);
    }

    // Synthetic-author filter: when the global toggle is OFF, hide posts whose
    // author is a synthetic account (even within an otherwise-real thread). This is
    // applied at the SQL level so a misbehaving client can't bypass it client-side.
    let synth_visible = crate::settings::is_synthetic_visible(&pool).await;

    let rows = sqlx::query_as::<_, PostJoinRow>(
        r#"
        SELECT
            p.id, p.thread_id, p.author_id, p.content, p.image_url,
            p.upvote_count, p.downvote_count, p.changed_my_mind_count, p.created_at,
            p.posted_via_token_id,
            (SELECT vote_type FROM post_feedback WHERE post_id = p.id AND voter_id = $2) AS user_vote,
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
        FROM posts p
        JOIN users u ON u.id = p.author_id
        WHERE p.thread_id = $1
          AND ($5::BOOL OR u.is_synthetic = FALSE)
        ORDER BY p.created_at
        LIMIT $3 OFFSET $4
        "#,
    )
    .bind(thread_id)
    .bind(auth.user_id)
    .bind(limit)
    .bind(offset)
    .bind(synth_visible)
    .fetch_all(&pool)
    .await
    .map_err(AppError::from)?;

    let result = rows
        .into_iter()
        .map(PostJoinRow::into_post_with_author)
        .collect();
    Ok(Json(result))
}

#[derive(sqlx::FromRow)]
struct PostJoinRow {
    id: uuid::Uuid,
    thread_id: uuid::Uuid,
    author_id: uuid::Uuid,
    content: String,
    image_url: Option<String>,
    upvote_count: i32,
    downvote_count: i32,
    changed_my_mind_count: i32,
    created_at: Option<chrono::DateTime<chrono::Utc>>,
    posted_via_token_id: Option<uuid::Uuid>,
    user_vote: Option<i32>,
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

impl PostJoinRow {
    fn into_post_with_author(self) -> PostWithAuthor {
        PostWithAuthor {
            post: Post {
                id: self.id,
                thread_id: self.thread_id,
                author_id: self.author_id,
                content: self.content,
                image_url: self.image_url,
                upvote_count: self.upvote_count,
                downvote_count: self.downvote_count,
                changed_my_mind_count: self.changed_my_mind_count,
                user_vote: self.user_vote,
                created_at: self.created_at,
                posted_via_token_id: self.posted_via_token_id,
            },
            author: PublicUser::from(User {
                id: self.u_id,
                linkedin_id: self.u_linkedin_id,
                // We don't need these fields for the public projection; PublicUser::from doesn't read them.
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
                // Auth fields are intentionally empty — we never project private
                // credential state through the public-user transform.
                password_hash: None,
                failed_login_count: 0,
                locked_until: None,
                last_login_at: None,
            }),
        }
    }
}

/// POST /api/threads/:id/posts — reply to a thread.
///
/// Performs the post insert and the thread bookkeeping update inside one transaction
/// so a network blip can't leave `reply_count` and the actual post count desynced.
/// Stamps `posted_via_token_id` when an API token was used so the UI can render an agent badge.
pub async fn create_post(
    State(pool): State<PgPool>,
    State(events): State<crate::events::EventHub>,
    auth: crate::auth::AuthUser,
    Path(thread_id): Path<uuid::Uuid>,
    Json(req): Json<CreatePostRequest>,
) -> Result<Json<Post>, StatusCode> {
    auth.require_write()?;

    if req.content.trim().is_empty() || req.content.len() > 50_000 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(internal)?;

    // Vault gate: to reply we need (thread exists) AND (thread is public OR we've
    // signed the Vault NDA). Fetch both bits in one query so we can answer 404 vs 403
    // distinctly: 404 = thread doesn't exist OR is vault and you're not a signer;
    // 403 = thread exists and is vault AND you're not a signer — which we *also*
    // collapse to 404 deliberately to avoid confirming existence.
    let signer = crate::vault_nda::is_signer(&pool, auth.user_id).await;
    let thread_author_id = sqlx::query_scalar::<_, uuid::Uuid>(
        "SELECT author_id FROM threads WHERE id = $1 AND (is_vault_only = FALSE OR $2::BOOL)",
    )
    .bind(thread_id)
    .bind(signer)
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal)?;
    let thread_author_id = thread_author_id.ok_or(StatusCode::NOT_FOUND)?;

    let post = sqlx::query_as::<_, Post>(
        r#"INSERT INTO posts (thread_id, author_id, content, image_url, posted_via_token_id)
           VALUES ($1, $2, $3, $4, $5) RETURNING *, NULL::INTEGER as user_vote"#,
    )
    .bind(thread_id)
    .bind(auth.user_id)
    .bind(&req.content)
    .bind(&req.image_url)
    .bind(auth.token_id())
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    sqlx::query(
        "UPDATE threads SET reply_count = reply_count + 1, last_activity_at = NOW() WHERE id = $1",
    )
    .bind(thread_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    tx.commit().await.map_err(internal)?;

    if thread_author_id != auth.user_id {
        match crate::events::notify_user(
            &pool,
            &events,
            thread_author_id,
            "thread.reply",
            serde_json::json!({
                "thread_id": thread_id,
                "post_id": post.id,
                "author_id": auth.user_id
            }),
        )
        .await
        {
            Ok(_) => {}
            Err(e) => tracing::warn!("failed to persist reply notification: {}", e),
        }
    }

    Ok(Json(post))
}

/// POST /api/posts/:id/feedback — anonymous up/down vote.
///
/// All four mutations (vote upsert, post counter delta, author reputation, optional suspension/DM)
/// run inside one transaction. If the post is gone or the caller votes their own post we abort
/// before doing any writes.
pub async fn create_feedback(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(post_id): Path<uuid::Uuid>,
    Json(req): Json<PostFeedbackRequest>,
) -> Result<StatusCode, StatusCode> {
    auth.require_write()?;

    let vote_val: i32 = if req.vote_type > 0 { 1 } else { -1 };

    let mut tx = pool.begin().await.map_err(internal)?;

    let post_author_id =
        sqlx::query_scalar::<_, uuid::Uuid>("SELECT author_id FROM posts WHERE id = $1")
            .bind(post_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(internal)?
            .ok_or(StatusCode::NOT_FOUND)?;

    if post_author_id == auth.user_id {
        return Err(StatusCode::BAD_REQUEST);
    }

    let previous_vote: Option<i32> = sqlx::query_scalar(
        "SELECT vote_type FROM post_feedback WHERE post_id = $1 AND voter_id = $2",
    )
    .bind(post_id)
    .bind(auth.user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal)?;

    if previous_vote == Some(vote_val) {
        return Ok(StatusCode::OK);
    }

    // Reputation delta: +1 for a fresh upvote, -1 for a downvote, +/-2 to reverse a previous vote.
    let (up_delta, down_delta, rep_delta) = match (previous_vote, vote_val) {
        (None, 1) => (1, 0, 1),
        (None, -1) => (0, 1, -1),
        (Some(-1), 1) => (1, -1, 2),
        (Some(1), -1) => (-1, 1, -2),
        // Caller previously cast something exotic (e.g. vote_type = 99 "changed mind"); treat as new.
        (Some(_), 1) => (1, 0, 1),
        (Some(_), -1) => (0, 1, -1),
        _ => (0, 0, 0),
    };

    sqlx::query(
        r#"INSERT INTO post_feedback (post_id, voter_id, vote_type)
           VALUES ($1, $2, $3)
           ON CONFLICT (post_id, voter_id) DO UPDATE SET vote_type = EXCLUDED.vote_type"#,
    )
    .bind(post_id)
    .bind(auth.user_id)
    .bind(vote_val)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    sqlx::query(
        r#"UPDATE posts
           SET upvote_count   = GREATEST(upvote_count + $2, 0),
               downvote_count = GREATEST(downvote_count + $3, 0)
           WHERE id = $1"#,
    )
    .bind(post_id)
    .bind(up_delta)
    .bind(down_delta)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    let current_score = sqlx::query_scalar::<_, i32>(
        "UPDATE users SET reputation_score = LEAST(reputation_score + $2, 100) WHERE id = $1 RETURNING reputation_score",
    )
    .bind(post_author_id)
    .bind(rep_delta)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    if current_score <= 0 {
        sqlx::query("UPDATE users SET status = 'suspended' WHERE id = $1")
            .bind(post_author_id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
    } else if (current_score == 80 || current_score == 70)
        && let Ok(steward_id) = sqlx::query_scalar::<_, uuid::Uuid>(
            "SELECT id FROM users WHERE role = 'steward' ORDER BY created_at LIMIT 1",
        )
        .fetch_one(&mut *tx)
        .await
    {
        sqlx::query(
            "INSERT INTO direct_messages (sender_id, recipient_id, content) VALUES ($1, $2, $3)",
        )
        .bind(steward_id)
        .bind(post_author_id)
        .bind(format!(
            "System Notice: Your trust standing has dropped to {}. Continued negative post feedback will result in an automatic suspension.",
            current_score
        ))
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    }

    tx.commit().await.map_err(internal)?;
    Ok(StatusCode::OK)
}

/// DELETE /api/posts/:id — author-only. Decrements the parent thread's reply_count atomically.
pub async fn delete_post(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<StatusCode, StatusCode> {
    auth.require_write()?;

    let mut tx = pool.begin().await.map_err(internal)?;

    let post = sqlx::query_as::<_, Post>("SELECT * FROM posts WHERE id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal)?
        .ok_or(StatusCode::NOT_FOUND)?;

    if post.author_id != auth.user_id {
        return Err(StatusCode::FORBIDDEN);
    }

    sqlx::query("DELETE FROM posts WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    sqlx::query("UPDATE threads SET reply_count = GREATEST(reply_count - 1, 0) WHERE id = $1")
        .bind(post.thread_id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;

    tx.commit().await.map_err(internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/posts/:id/changed_mind — record a "this changed my mind" reaction.
pub async fn changed_mind(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<StatusCode, StatusCode> {
    auth.require_write()?;

    let mut tx = pool.begin().await.map_err(internal)?;

    // Skip if a "99" marker already exists for this voter — keeps the reaction count idempotent.
    let inserted = sqlx::query(
        r#"INSERT INTO post_feedback (post_id, voter_id, vote_type)
           VALUES ($1, $2, 99)
           ON CONFLICT (post_id, voter_id) DO NOTHING"#,
    )
    .bind(id)
    .bind(auth.user_id)
    .execute(&mut *tx)
    .await
    .map_err(internal)?;

    if inserted.rows_affected() == 1 {
        sqlx::query(
            "UPDATE posts SET changed_my_mind_count = changed_my_mind_count + 1 WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    }

    tx.commit().await.map_err(internal)?;
    Ok(StatusCode::OK)
}

fn internal(e: sqlx::Error) -> StatusCode {
    tracing::error!("posts handler db error: {}", e);
    StatusCode::INTERNAL_SERVER_ERROR
}
