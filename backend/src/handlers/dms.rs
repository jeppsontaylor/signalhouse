use axum::{extract::{Path, State}, http::StatusCode, Json};
use sqlx::PgPool;
use crate::models::*;

/// GET /api/dm — list DM conversations
pub async fn list_conversations(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<Vec<DmConversation>>, StatusCode> {
    // Get distinct conversation partners
    let partners = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"SELECT DISTINCT
            CASE WHEN sender_id = $1 THEN recipient_id ELSE sender_id END
           FROM direct_messages
           WHERE sender_id = $1 OR recipient_id = $1
           ORDER BY 1"#,
    )
    .bind(auth.user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut conversations = Vec::new();
    for partner_id in partners {
        let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
            .bind(partner_id)
            .fetch_one(&pool)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let last_msg = sqlx::query_as::<_, DirectMessage>(
            r#"SELECT * FROM direct_messages
               WHERE (sender_id = $1 AND recipient_id = $2)
                  OR (sender_id = $2 AND recipient_id = $1)
               ORDER BY created_at DESC LIMIT 1"#,
        )
        .bind(auth.user_id)
        .bind(partner_id)
        .fetch_one(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let unread = sqlx::query_scalar::<_, i64>(
            r#"SELECT COUNT(*) FROM direct_messages
               WHERE sender_id = $1 AND recipient_id = $2 AND read_at IS NULL"#,
        )
        .bind(partner_id)
        .bind(auth.user_id)
        .fetch_one(&pool)
        .await
        .unwrap_or(0);

        conversations.push(DmConversation {
            user: PublicUser::from(user),
            last_message: last_msg,
            unread_count: unread,
        });
    }

    Ok(Json(conversations))
}

/// GET /api/dm/:user_id — get messages with a user
pub async fn get_messages(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(user_id): Path<uuid::Uuid>,
) -> Result<Json<Vec<DirectMessage>>, StatusCode> {
    // Check DM permission
    let recipient = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    if recipient.dm_permission == "nobody" {
        return Err(StatusCode::FORBIDDEN);
    }

    let messages = sqlx::query_as::<_, DirectMessage>(
        r#"SELECT * FROM direct_messages
           WHERE (sender_id = $1 AND recipient_id = $2)
              OR (sender_id = $2 AND recipient_id = $1)
           ORDER BY created_at"#,
    )
    .bind(auth.user_id)
    .bind(user_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // Mark as read
    sqlx::query(
        r#"UPDATE direct_messages SET read_at = NOW()
           WHERE sender_id = $1 AND recipient_id = $2 AND read_at IS NULL"#,
    )
    .bind(user_id)
    .bind(auth.user_id)
    .execute(&pool)
    .await
    .ok();

    Ok(Json(messages))
}

/// POST /api/dm/:user_id — send a DM
pub async fn send_message(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(user_id): Path<uuid::Uuid>,
    Json(req): Json<SendDmRequest>,
) -> Result<Json<DirectMessage>, StatusCode> {
    // Check DM permission
    let recipient = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;

    if recipient.dm_permission == "nobody" {
        return Err(StatusCode::FORBIDDEN);
    }

    let msg = sqlx::query_as::<_, DirectMessage>(
        r#"INSERT INTO direct_messages (sender_id, recipient_id, content)
           VALUES ($1, $2, $3) RETURNING *"#,
    )
    .bind(auth.user_id)
    .bind(user_id)
    .bind(&req.content)
    .fetch_one(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(msg))
}
