use axum::{extract::{Path, State}, http::StatusCode, Json};
use rand::Rng;
use sqlx::PgPool;
use crate::models::*;

/// POST /api/invites — generate a new invite link
pub async fn generate_invite(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<InviteResponse>, StatusCode> {
    // Check user invite capacity
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(auth.user_id)
        .fetch_one(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let active_invites = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM invitations WHERE inviter_id = $1 AND status = 'pending'",
    )
    .bind(auth.user_id)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if user.invite_count + (active_invites as i32) >= user.max_invites {
        return Err(StatusCode::FORBIDDEN);
    }

    // Generate unique code
    let code: String = (0..8)
        .map(|_| {
            let idx = rand::thread_rng().gen_range(0..36);
            if idx < 10 {
                (b'0' + idx) as char
            } else {
                (b'a' + idx - 10) as char
            }
        })
        .collect();

    sqlx::query("INSERT INTO invitations (inviter_id, code) VALUES ($1, $2)")
        .bind(auth.user_id)
        .bind(&code)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(InviteResponse {
        url: format!("/invite/{}", code),
        code,
    }))
}

/// GET /api/invites/:code — validate an invite code
pub async fn validate_invite(
    State(pool): State<PgPool>,
    Path(code): Path<String>,
) -> Result<Json<Invitation>, StatusCode> {
    let invite = sqlx::query_as::<_, Invitation>(
        "SELECT * FROM invitations WHERE code = $1 AND status = 'pending'",
    )
    .bind(&code)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(invite))
}

/// GET /api/invites — list my invites
pub async fn my_invites(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<Vec<Invitation>>, StatusCode> {
    let invites = sqlx::query_as::<_, Invitation>(
        "SELECT * FROM invitations WHERE inviter_id = $1 ORDER BY created_at DESC",
    )
    .bind(auth.user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(invites))
}
