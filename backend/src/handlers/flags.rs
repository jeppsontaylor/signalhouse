use crate::models::*;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use sqlx::PgPool;

/// POST /api/flags — flag a user. Reputation/suspension/inviter-penalty are atomic.
pub async fn create_flag(
    State(pool): State<PgPool>,
    State(events): State<crate::events::EventHub>,
    auth: crate::auth::AuthUser,
    Json(req): Json<FlagRequest>,
) -> Result<StatusCode, StatusCode> {
    auth.require_write()?;

    // Flags directly degrade another user's reputation, so cap aggressively: 5 flags/min.
    let bucket_key = auth.token_id().unwrap_or(auth.user_id);
    crate::ratelimit::check_strict(bucket_key, "flags", 5, 60)
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;

    if auth.user_id == req.target_id {
        return Err(StatusCode::BAD_REQUEST);
    }

    // Light input validation — these get displayed to admins so cap their length.
    if req.reason.trim().is_empty() || req.reason.len() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }
    if req.detail.as_ref().map(|d| d.len() > 2000).unwrap_or(false) {
        return Err(StatusCode::BAD_REQUEST);
    }

    let mut tx = pool.begin().await.map_err(internal)?;

    // Single round trip: try to insert, catch the unique-violation as "already flagged".
    // The previous COUNT(*) + INSERT was a race: two concurrent flag clicks could both succeed.
    let insert_res = sqlx::query(
        r#"INSERT INTO flags (reporter_id, target_id, reason, detail)
           VALUES ($1, $2, $3, $4)"#,
    )
    .bind(auth.user_id)
    .bind(req.target_id)
    .bind(&req.reason)
    .bind(&req.detail)
    .execute(&mut *tx)
    .await;

    match insert_res {
        Ok(_) => {}
        Err(sqlx::Error::Database(db_err)) if db_err.is_unique_violation() => {
            return Err(StatusCode::CONFLICT);
        }
        Err(e) => {
            tracing::error!("flag insert failed: {}", e);
            return Err(StatusCode::INTERNAL_SERVER_ERROR);
        }
    }

    let current_score = sqlx::query_scalar::<_, i32>(
        "UPDATE users SET reputation_score = reputation_score - 10 WHERE id = $1 RETURNING reputation_score",
    )
    .bind(req.target_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(internal)?;

    if current_score <= 0 {
        sqlx::query("UPDATE users SET status = 'suspended' WHERE id = $1")
            .bind(req.target_id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;

        sqlx::query(
            r#"UPDATE users SET max_invites = GREATEST(max_invites - 1, 0)
               WHERE id = (SELECT invited_by FROM users WHERE id = $1)"#,
        )
        .bind(req.target_id)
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
        .bind(req.target_id)
        .bind(format!(
            "System Notice: Your trust standing has dropped to {}. Continued flags will result in an automatic suspension.",
            current_score
        ))
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
    }

    tx.commit().await.map_err(internal)?;

    if let Ok(stewards) = sqlx::query_scalar::<_, uuid::Uuid>(
        "SELECT id FROM users WHERE role = 'steward' AND status = 'active'",
    )
    .fetch_all(&pool)
    .await
    {
        for steward_id in stewards {
            if let Err(e) = crate::events::notify_user(
                &pool,
                &events,
                steward_id,
                "moderation.flag",
                serde_json::json!({
                    "reporter_id": auth.user_id,
                    "target_id": req.target_id,
                    "reason": &req.reason
                }),
            )
            .await
            {
                tracing::warn!("failed to persist moderation notification: {}", e);
            }
        }
    }

    Ok(StatusCode::CREATED)
}

/// DELETE /api/admin/flags/:target_id — admin: clear all flags for a user (test cleanup hook).
pub async fn clear_flags(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(target_id): Path<uuid::Uuid>,
) -> Result<StatusCode, StatusCode> {
    crate::auth::require_steward_or_admin_token(&auth, &pool).await?;

    sqlx::query("DELETE FROM flags WHERE target_id = $1")
        .bind(target_id)
        .execute(&pool)
        .await
        .map_err(internal)?;

    Ok(StatusCode::NO_CONTENT)
}

fn internal(e: sqlx::Error) -> StatusCode {
    tracing::error!("flags handler db error: {}", e);
    StatusCode::INTERNAL_SERVER_ERROR
}
