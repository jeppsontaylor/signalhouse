use axum::{extract::{Path, State}, http::StatusCode, Json};
use sqlx::PgPool;
use crate::models::*;

/// GET /api/threads/:id/posts — list posts in a thread
pub async fn list_posts(
    State(pool): State<PgPool>,
    _auth: crate::auth::AuthUser,
    Path(thread_id): Path<uuid::Uuid>,
) -> Result<Json<Vec<PostWithAuthor>>, StatusCode> {
    let posts = sqlx::query_as::<_, Post>(
        r#"SELECT p.*,
                  (SELECT vote_type FROM post_feedback WHERE post_id = p.id AND voter_id = $2) as user_vote
           FROM posts p WHERE thread_id = $1 ORDER BY created_at"#
    )
    .bind(thread_id)
    .bind(_auth.user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut result = Vec::new();
    for post in posts {
        let author = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
            .bind(post.author_id)
            .fetch_one(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        result.push(PostWithAuthor {
            post,
            author: PublicUser::from(author),
        });
    }

    Ok(Json(result))
}

/// POST /api/threads/:id/posts — reply to a thread
pub async fn create_post(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(thread_id): Path<uuid::Uuid>,
    Json(req): Json<CreatePostRequest>,
) -> Result<Json<Post>, StatusCode> {
    // Verify thread exists
    sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM threads WHERE id = $1")
        .bind(thread_id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    let post = sqlx::query_as::<_, Post>(
        r#"INSERT INTO posts (thread_id, author_id, content, image_url)
           VALUES ($1, $2, $3, $4) RETURNING *, NULL as user_vote"#,
    )
    .bind(thread_id)
    .bind(auth.user_id)
    .bind(&req.content)
    .bind(&req.image_url)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Update thread reply_count + last_activity_at
    sqlx::query(
        "UPDATE threads SET reply_count = reply_count + 1, last_activity_at = NOW() WHERE id = $1",
    )
    .bind(thread_id)
    .execute(&pool)
    .await
    .ok();

    Ok(Json(post))
}

/// POST /api/posts/:id/feedback — anonymous feedback
pub async fn create_feedback(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(post_id): Path<uuid::Uuid>,
    Json(req): Json<PostFeedbackRequest>,
) -> Result<StatusCode, StatusCode> {
    // 1. Get the post to find the author
    let post_author_id = sqlx::query_scalar::<_, uuid::Uuid>("SELECT author_id FROM posts WHERE id = $1")
        .bind(post_id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;
        
    if post_author_id == auth.user_id {
        return Err(StatusCode::BAD_REQUEST); // Cannot vote on own post
    }

    // 2. Upsert the vote
    let previous_vote: Option<i32> = sqlx::query_scalar(
        "SELECT vote_type FROM post_feedback WHERE post_id = $1 AND voter_id = $2"
    )
    .bind(post_id)
    .bind(auth.user_id)
    .fetch_optional(&pool)
    .await
    .unwrap_or(None);

    let vote_val = if req.vote_type > 0 { 1 } else { -1 };

    if let Some(prev) = previous_vote {
        if prev == vote_val {
            return Ok(StatusCode::OK); // No change
        }
        
        sqlx::query("UPDATE post_feedback SET vote_type = $3 WHERE post_id = $1 AND voter_id = $2")
            .bind(post_id)
            .bind(auth.user_id)
            .bind(vote_val)
            .execute(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            
        // Fix aggregate
        if vote_val == 1 {
            sqlx::query("UPDATE posts SET upvote_count = upvote_count + 1, downvote_count = GREATEST(downvote_count - 1, 0) WHERE id = $1").bind(post_id).execute(&pool).await.ok();
        } else {
            sqlx::query("UPDATE posts SET downvote_count = downvote_count + 1, upvote_count = GREATEST(upvote_count - 1, 0) WHERE id = $1").bind(post_id).execute(&pool).await.ok();
        }
    } else {
        sqlx::query("INSERT INTO post_feedback (post_id, voter_id, vote_type) VALUES ($1, $2, $3)")
            .bind(post_id)
            .bind(auth.user_id)
            .bind(vote_val)
            .execute(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            
        if vote_val == 1 {
            sqlx::query("UPDATE posts SET upvote_count = upvote_count + 1 WHERE id = $1").bind(post_id).execute(&pool).await.ok();
        } else {
            sqlx::query("UPDATE posts SET downvote_count = downvote_count + 1 WHERE id = $1").bind(post_id).execute(&pool).await.ok();
        }
    }

    // 3. Adjust Reputation
    // Instead of waiting for a post to hit 3 bad votes, we simply +1 or -1 on every vote
    // This provides organic fluidity to standing. Clamped to 100 limit implicitly for upvotes.
    
    let mut modifier_query = if vote_val == 1 {
        // If they switched from bad to good, they give +2 back to restore the previous damage, 
        // else just +1. For MVP simplicity: +1 for good, -1 for bad.
        "UPDATE users SET reputation_score = LEAST(reputation_score + 1, 100) WHERE id = $1 RETURNING reputation_score"
    } else {
        "UPDATE users SET reputation_score = reputation_score - 1 WHERE id = $1 RETURNING reputation_score"
    };

    let current_score = sqlx::query_scalar::<_, i32>(modifier_query)
        .bind(post_author_id)
        .fetch_one(&pool)
        .await
        .unwrap_or(100);

    // 4. Threshold Warnings (Sentinel rules apply natively from flagging system)
    if current_score <= 0 {
        sqlx::query("UPDATE users SET status = 'suspended' WHERE id = $1").bind(post_author_id).execute(&pool).await.ok();
    } else if current_score == 80 || current_score == 70 {
        let founder_id = sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM users WHERE linkedin_id = 'jepson001'")
            .fetch_one(&pool)
            .await;

        if let Ok(founder) = founder_id {
            sqlx::query(
                "INSERT INTO direct_messages (sender_id, recipient_id, content) VALUES ($1, $2, $3)",
            )
            .bind(founder)
            .bind(post_author_id)
            .bind(format!("System Notice: Your trust standing has dropped to {}. Continued negative post feedback will result in an automatic suspension.", current_score))
            .execute(&pool)
            .await
            .ok();
        }
    }

    Ok(StatusCode::OK)
}

/// DELETE /api/posts/:id
pub async fn delete_post(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<StatusCode, StatusCode> {
    let post = sqlx::query_as::<_, Post>("SELECT * FROM posts WHERE id = $1")
        .bind(id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    if post.author_id != auth.user_id {
        return Err(StatusCode::FORBIDDEN);
    }

    // Rely on CASCADE if there are dependent elements
    sqlx::query("DELETE FROM posts WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // We must decrement reply_count on the Thread for UI consistency
    sqlx::query("UPDATE threads SET reply_count = reply_count - 1 WHERE id = $1")
        .bind(post.thread_id)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/posts/:id/changed_mind
pub async fn changed_mind(
    State(pool): State<PgPool>,
    _auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<StatusCode, StatusCode> {
    sqlx::query("UPDATE posts SET changed_my_mind_count = changed_my_mind_count + 1 WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::OK)
}
