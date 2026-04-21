use axum::{extract::State, http::StatusCode, Json};
use sqlx::PgPool;
use crate::models::*;

/// POST /api/flags — flag a user
pub async fn create_flag(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Json(req): Json<FlagRequest>,
) -> Result<StatusCode, StatusCode> {
    sqlx::query(
        "INSERT INTO flags (reporter_id, target_id, reason, detail) VALUES ($1, $2, $3, $4)",
    )
    .bind(auth.user_id)
    .bind(req.target_id)
    .bind(&req.reason)
    .bind(&req.detail)
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Reduce reputation score by 10
    let current_score = sqlx::query_scalar::<_, i32>(
        "UPDATE users SET reputation_score = reputation_score - 10 WHERE id = $1 RETURNING reputation_score"
    )
    .bind(req.target_id)
    .fetch_one(&pool)
    .await
    .unwrap_or(100);

    // Auto-quarantine: if score drops to 0 or below, suspend
    if current_score <= 0 {
        sqlx::query("UPDATE users SET status = 'suspended' WHERE id = $1")
            .bind(req.target_id)
            .execute(&pool)
            .await
            .ok();

        // Penalize the inviter
        sqlx::query(
            r#"UPDATE users SET max_invites = GREATEST(max_invites - 1, 0)
               WHERE id = (SELECT invited_by FROM users WHERE id = $1)"#,
        )
        .bind(req.target_id)
        .execute(&pool)
        .await
        .ok();
    } else if current_score == 80 || current_score == 70 {
        // Send a Sentinel automated warning DM
        // First we need a system user (Sentinel). We can either look up a user or assume the Founder (u1 / jepson001) warns them.
        // For MVP, we'll assign the founder to send the warning.
        let founder_id = sqlx::query_scalar::<_, uuid::Uuid>(
            "SELECT id FROM users WHERE linkedin_id = 'jepson001'"
        )
        .fetch_one(&pool)
        .await;

        if let Ok(founder) = founder_id {
            sqlx::query(
                "INSERT INTO direct_messages (sender_id, recipient_id, content) VALUES ($1, $2, $3)",
            )
            .bind(founder)
            .bind(req.target_id)
            .bind(format!("System Notice: Your trust standing has dropped to {}. Continued flags will result in an automatic suspension.", current_score))
            .execute(&pool)
            .await
            .ok();
        }
    }

    Ok(StatusCode::CREATED)
}
