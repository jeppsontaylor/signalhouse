use axum::{extract::State, http::StatusCode, Json};
use sqlx::PgPool;

use crate::auth::{create_token, JwtSecret};
use crate::models::*;

/// POST /api/auth/login — mock LinkedIn login (returns JWT if user exists)
pub async fn login(
    State(pool): State<PgPool>,
    State(secret): State<JwtSecret>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, StatusCode> {
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE linkedin_id = $1")
        .bind(&req.linkedin_id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    if user.status == "removed" || user.status == "suspended" {
        return Err(StatusCode::FORBIDDEN);
    }

    let token = create_token(user.id, &secret.0);
    Ok(Json(AuthResponse {
        token,
        user: PublicUser::from(user),
    }))
}

/// POST /api/auth/signup — create account via invite code
pub async fn signup(
    State(pool): State<PgPool>,
    State(secret): State<JwtSecret>,
    Json(req): Json<SignupRequest>,
) -> Result<Json<AuthResponse>, StatusCode> {
    // 1. Validate invite code
    let invite = sqlx::query_as::<_, Invitation>(
        "SELECT * FROM invitations WHERE code = $1 AND status = 'pending'",
    )
    .bind(&req.invite_code)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::BAD_REQUEST)?;

    // 2. Check LinkedIn not already registered
    let existing = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM users WHERE linkedin_id = $1",
    )
    .bind(&req.linkedin_id)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if existing > 0 {
        return Err(StatusCode::CONFLICT);
    }

    // 3. Create user
    let user = sqlx::query_as::<_, User>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, invited_by)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
           RETURNING *"#,
    )
    .bind(&req.linkedin_id)
    .bind(&req.linkedin_url)
    .bind(&req.full_name)
    .bind(&req.display_name)
    .bind(&req.title)
    .bind(&req.company)
    .bind(&req.city)
    .bind(&req.bio)
    .bind(invite.inviter_id)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // 4. Claim the invite
    sqlx::query(
        "UPDATE invitations SET status = 'claimed', claimed_by = $1, claimed_at = NOW() WHERE id = $2",
    )
    .bind(user.id)
    .bind(invite.id)
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // 5. Increment inviter's invite count
    sqlx::query("UPDATE users SET invite_count = invite_count + 1 WHERE id = $1")
        .bind(invite.inviter_id)
        .execute(&pool)
        .await
        .ok();

    let token = create_token(user.id, &secret.0);
    Ok(Json(AuthResponse {
        token,
        user: PublicUser::from(user),
    }))
}

/// POST /api/auth/sign-nda — record NDA signature
pub async fn sign_nda(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<StatusCode, StatusCode> {
    sqlx::query("UPDATE users SET nda_signed_at = NOW() WHERE id = $1")
        .bind(auth.user_id)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::OK)
}

/// GET /api/auth/me — get current user
pub async fn me(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<User>, StatusCode> {
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(user))
}
