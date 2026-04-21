use axum::{extract::{Path, State}, http::StatusCode, Json};
use sqlx::PgPool;
use crate::models::*;

/// GET /api/rooms — list all non-private rooms
pub async fn list_rooms(
    State(pool): State<PgPool>,
    _auth: crate::auth::AuthUser,
) -> Result<Json<Vec<Room>>, StatusCode> {
    let rooms = sqlx::query_as::<_, Room>(
        "SELECT * FROM rooms WHERE is_private = false ORDER BY sort_order, name",
    )
    .fetch_all(&pool)
    .await
    .map_err(|e| {
        tracing::error!("DB error: {}", e);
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
