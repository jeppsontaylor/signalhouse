use crate::models::*;
use axum::{
    Json,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode},
};
use rand::{Rng, distributions::Alphanumeric};
use sqlx::PgPool;
use std::net::SocketAddr;

/// POST /api/invites — generate a new invite link
pub async fn generate_invite(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<InviteResponse>, StatusCode> {
    auth.require_write()?;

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

    let mut code = String::new();
    for _ in 0..8 {
        code = generate_invite_code();
        let res = sqlx::query("INSERT INTO invitations (inviter_id, code) VALUES ($1, $2)")
            .bind(auth.user_id)
            .bind(&code)
            .execute(&pool)
            .await;

        match res {
            Ok(_) => break,
            Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => {
                code.clear();
                continue;
            }
            Err(e) => {
                tracing::error!("invite insert failed: {}", e);
                return Err(StatusCode::INTERNAL_SERVER_ERROR);
            }
        }
    }
    if code.is_empty() {
        tracing::error!("invite code collision retry budget exhausted");
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }

    Ok(Json(InviteResponse {
        url: format!("/invite/{}", code),
        code,
    }))
}

/// GET /api/invites/:code — validate an invite code
pub async fn validate_invite(
    State(pool): State<PgPool>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(code): Path<String>,
) -> Result<Json<Invitation>, StatusCode> {
    crate::auth::enforce_unauth_ip_limit(peer, &headers, "invites.validate")?;

    let invite = sqlx::query_as::<_, Invitation>(
        "SELECT * FROM invitations WHERE code = $1 AND status = 'pending' AND inviter_id IS NOT NULL",
    )
    .bind(&code)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(invite))
}

/// DELETE /api/invites/:id — revoke a pending invite (owner or steward only)
pub async fn delete_invite(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(id): Path<uuid::Uuid>,
) -> Result<StatusCode, StatusCode> {
    auth.require_write()?;

    let invite = sqlx::query_as::<_, Invitation>(
        "SELECT * FROM invitations WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    // Only the inviter or a steward may delete
    let is_owner = invite.inviter_id == Some(auth.user_id);
    let is_steward = crate::auth::is_steward(&auth, &pool).await;
    if !is_owner && !is_steward {
        return Err(StatusCode::FORBIDDEN);
    }

    // Cannot revoke an already-claimed invite
    if invite.status != "pending" {
        return Err(StatusCode::CONFLICT);
    }

    sqlx::query("DELETE FROM invitations WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(StatusCode::NO_CONTENT)
}

fn generate_invite_code() -> String {
    rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(24)
        .map(char::from)
        .collect()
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
