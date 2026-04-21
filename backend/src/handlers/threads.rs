use axum::{extract::{Path, State}, http::StatusCode, Json};
use sqlx::PgPool;
use crate::models::*;

/// GET /api/rooms/:slug/threads — list threads in a room
pub async fn list_threads(
    State(pool): State<PgPool>,
    _auth: crate::auth::AuthUser,
    Path(slug): Path<String>,
) -> Result<Json<Vec<ThreadWithAuthor>>, StatusCode> {
    // Get room
    let room = sqlx::query_as::<_, Room>("SELECT * FROM rooms WHERE slug = $1")
        .bind(&slug)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    let threads = sqlx::query_as::<_, Thread>(
        "SELECT * FROM threads WHERE room_id = $1 ORDER BY pinned DESC, last_activity_at DESC",
    )
    .bind(room.id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut result = Vec::new();
    for thread in threads {
        let author = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
            .bind(thread.author_id)
            .fetch_one(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        result.push(ThreadWithAuthor {
            thread,
            author: PublicUser::from(author),
        });
    }

    Ok(Json(result))
}

/// POST /api/rooms/:slug/threads — create a new thread
pub async fn create_thread(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(slug): Path<String>,
    Json(req): Json<CreateThreadRequest>,
) -> Result<Json<Thread>, StatusCode> {
    let room = sqlx::query_as::<_, Room>("SELECT * FROM rooms WHERE slug = $1")
        .bind(&slug)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    // Create thread
    let thread = sqlx::query_as::<_, Thread>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count)
           VALUES ($1, $2, $3, 1)
           RETURNING *"#,
    )
    .bind(room.id)
    .bind(auth.user_id)
    .bind(&req.title)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Create first post (the body of the thread)
    sqlx::query(
        "INSERT INTO posts (thread_id, author_id, content, image_url) VALUES ($1, $2, $3, $4)",
    )
    .bind(thread.id)
    .bind(auth.user_id)
    .bind(&req.content)
    .bind(&req.image_url)
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(thread))
}

/// GET /api/threads/:id — get thread detail
pub async fn get_thread(
    State(pool): State<PgPool>,
    _auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<Json<ThreadWithAuthor>, StatusCode> {
    let thread = sqlx::query_as::<_, Thread>("SELECT * FROM threads WHERE id = $1")
        .bind(id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    let author = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(thread.author_id)
        .fetch_one(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(ThreadWithAuthor {
        thread,
        author: PublicUser::from(author),
    }))
}

/// DELETE /api/threads/:id
pub async fn delete_thread(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<StatusCode, StatusCode> {
    let thread = sqlx::query_as::<_, Thread>("SELECT * FROM threads WHERE id = $1")
        .bind(id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    // Only allow author to delete
    if thread.author_id != auth.user_id {
        return Err(StatusCode::FORBIDDEN);
    }

    // Rely on CASCADE to eliminate posts and feedbacks
    sqlx::query("DELETE FROM threads WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::NO_CONTENT)
}
