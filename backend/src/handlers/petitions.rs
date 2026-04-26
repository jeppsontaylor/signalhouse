use crate::models::*;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use sqlx::PgPool;
use uuid::Uuid;

/// GET /api/room-petitions
pub async fn list_petitions(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<Vec<RoomPetition>>, StatusCode> {
    let rows = sqlx::query_as::<_, RoomPetition>(
        r#"SELECT p.*,
             EXISTS(
               SELECT 1 FROM room_petition_votes v
               WHERE v.petition_id = p.id AND v.voter_id = $1
             ) AS has_voted
           FROM room_petitions p
           WHERE p.status = 'open'
           ORDER BY p.vote_count DESC, p.created_at DESC"#,
    )
    .bind(auth.user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(rows))
}

/// POST /api/room-petitions
pub async fn create_petition(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Json(req): Json<CreatePetitionRequest>,
) -> Result<Json<RoomPetition>, StatusCode> {
    auth.require_write()?;

    // Rate limit: 2 petitions per day
    let today_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM room_petitions WHERE petitioner_id = $1 AND created_at > NOW() - INTERVAL '1 day'",
    )
    .bind(auth.user_id)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if today_count >= 2 {
        return Err(StatusCode::TOO_MANY_REQUESTS);
    }

    let name = req.name.trim().to_string();
    let slug = req.slug.trim().to_lowercase().replace(' ', "-");
    let description = req.description.trim().to_string();

    if name.is_empty() || slug.is_empty() || description.is_empty() {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }

    let id: Uuid = sqlx::query_scalar(
        r#"INSERT INTO room_petitions (petitioner_id, name, slug, description, icon)
           VALUES ($1, $2, $3, $4, $5)
           RETURNING id"#,
    )
    .bind(auth.user_id)
    .bind(&name)
    .bind(&slug)
    .bind(&description)
    .bind(req.icon.as_deref().unwrap_or("💬"))
    .fetch_one(&pool)
    .await
    .map_err(|e| {
        tracing::error!("petition insert failed: {}", e);
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let petition = sqlx::query_as::<_, RoomPetition>(
        "SELECT p.*, false AS has_voted FROM room_petitions p WHERE p.id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(petition))
}

/// POST /api/room-petitions/{id}/vote — toggle vote
pub async fn vote_petition(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, StatusCode> {
    auth.require_write()?;

    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM room_petitions WHERE id = $1 AND status = 'open')",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if !exists {
        return Err(StatusCode::NOT_FOUND);
    }

    let already_voted: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM room_petition_votes WHERE petition_id = $1 AND voter_id = $2)",
    )
    .bind(id)
    .bind(auth.user_id)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if already_voted {
        sqlx::query("DELETE FROM room_petition_votes WHERE petition_id = $1 AND voter_id = $2")
            .bind(id)
            .bind(auth.user_id)
            .execute(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        sqlx::query("UPDATE room_petitions SET vote_count = GREATEST(0, vote_count - 1) WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    } else {
        sqlx::query(
            "INSERT INTO room_petition_votes (petition_id, voter_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(auth.user_id)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        sqlx::query("UPDATE room_petitions SET vote_count = vote_count + 1 WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/admin/room-petitions/{id}/approve — steward creates room from petition
pub async fn admin_approve_petition(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, StatusCode> {
    crate::auth::require_steward_or_admin_token(&auth, &pool).await?;

    let petition = sqlx::query_as::<_, RoomPetition>(
        "SELECT p.*, false AS has_voted FROM room_petitions p WHERE p.id = $1 AND p.status = 'open'",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    // Create the room
    let max_order: i32 = sqlx::query_scalar("SELECT COALESCE(MAX(sort_order), 0) FROM rooms")
        .fetch_one(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    sqlx::query(
        r#"INSERT INTO rooms (name, slug, description, icon, sort_order, access_level)
           VALUES ($1, $2, $3, $4, $5, 'public')
           ON CONFLICT (slug) DO NOTHING"#,
    )
    .bind(&petition.name)
    .bind(&petition.slug)
    .bind(&petition.description)
    .bind(petition.icon.as_deref().unwrap_or("💬"))
    .bind(max_order + 1)
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    sqlx::query("UPDATE room_petitions SET status = 'approved' WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::NO_CONTENT)
}

/// POST /api/admin/room-petitions/{id}/reject
pub async fn admin_reject_petition(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, StatusCode> {
    crate::auth::require_steward_or_admin_token(&auth, &pool).await?;

    let updated = sqlx::query(
        "UPDATE room_petitions SET status = 'rejected' WHERE id = $1 AND status = 'open'",
    )
    .bind(id)
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if updated.rows_affected() == 0 {
        return Err(StatusCode::NOT_FOUND);
    }

    Ok(StatusCode::NO_CONTENT)
}
