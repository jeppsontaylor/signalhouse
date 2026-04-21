use axum::{extract::{Path, State}, http::StatusCode, Json};
use sqlx::PgPool;
use crate::models::*;

/// GET /api/users — member directory
pub async fn list_users(
    State(pool): State<PgPool>,
    _auth: crate::auth::AuthUser,
) -> Result<Json<Vec<PublicUser>>, StatusCode> {
    let users = sqlx::query_as::<_, User>(
        "SELECT * FROM users WHERE status = 'active' ORDER BY created_at DESC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(users.into_iter().map(PublicUser::from).collect()))
}

/// GET /api/users/:id — get user profile
pub async fn get_user(
    State(pool): State<PgPool>,
    _auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<Json<PublicUser>, StatusCode> {
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(PublicUser::from(user)))
}

/// PUT /api/users/me — update own profile
pub async fn update_profile(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Json(req): Json<UpdateProfileRequest>,
) -> Result<Json<User>, StatusCode> {
    let user = sqlx::query_as::<_, User>(
        r#"UPDATE users SET
            display_name = COALESCE($2, display_name),
            anonymous_name = COALESCE($3, anonymous_name),
            is_anonymous = COALESCE($4, is_anonymous),
            title = COALESCE($5, title),
            company = COALESCE($6, company),
            city = COALESCE($7, city),
            bio = COALESCE($8, bio),
            dm_permission = COALESCE($9, dm_permission),
            avatar_url = COALESCE($10, avatar_url)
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
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(user))
}

// ── Admin Sentinel Architecture ──────────────────────────────────────────

/// Helper to ensure the caller is Jepson / Steward
async fn is_admin(auth: &crate::auth::AuthUser, pool: &PgPool) -> bool {
    let linkedin_id = sqlx::query_scalar::<_, String>("SELECT linkedin_id FROM users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_optional(pool)
        .await
        .unwrap_or(None);
    
    linkedin_id.unwrap_or_default() == "jepson001"
}

/// GET /api/admin/users — Full directory with reputation scores
pub async fn admin_list_users(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<Vec<User>>, StatusCode> {
    if !is_admin(&auth, &pool).await {
        return Err(StatusCode::FORBIDDEN);
    }

    let users = sqlx::query_as::<_, User>(
        "SELECT * FROM users ORDER BY reputation_score ASC",
    )
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(users))
}

/// PUT /api/admin/users/:id/suspend
pub async fn admin_suspend_user(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<StatusCode, StatusCode> {
    if !is_admin(&auth, &pool).await {
        return Err(StatusCode::FORBIDDEN);
    }

    sqlx::query("UPDATE users SET status = 'suspended' WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::OK)
}

/// PUT /api/admin/users/:id/restore
pub async fn admin_restore_user(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<StatusCode, StatusCode> {
    if !is_admin(&auth, &pool).await {
        return Err(StatusCode::FORBIDDEN);
    }

    // Restore to active and reset reputation
    sqlx::query("UPDATE users SET status = 'active', reputation_score = 100 WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::OK)
}
