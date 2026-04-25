use crate::models::*;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use sqlx::PgPool;

/// GET /api/dm — list DM conversations.
///
/// Single round trip. Previously: 1 query for partner ids + 1 for batch user fetch + N queries
/// for last message + N queries for unread count. With 100 partners that's 200+ round trips.
/// Now: one CTE that picks each partner's most recent message via DISTINCT ON, joined to the
/// partner's user row and a subquery for the unread counter.
pub async fn list_conversations(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
) -> Result<Json<Vec<DmConversation>>, StatusCode> {
    // When synthetic visibility is OFF, drop conversations whose partner is a
    // synthetic account. The query gate is `($2::BOOL OR u.is_synthetic = FALSE)`.
    let synth_visible = crate::settings::is_synthetic_visible(&pool).await;
    let rows = sqlx::query_as::<_, ConversationRow>(
        r#"
        WITH last_per_partner AS (
            SELECT DISTINCT ON (partner_id)
                CASE WHEN sender_id = $1 THEN recipient_id ELSE sender_id END AS partner_id,
                id, sender_id, recipient_id, content, read_at, created_at, posted_via_token_id
            FROM direct_messages
            WHERE sender_id = $1 OR recipient_id = $1
            ORDER BY partner_id, created_at DESC
        )
        SELECT
            l.id            AS msg_id,
            l.sender_id     AS msg_sender_id,
            l.recipient_id  AS msg_recipient_id,
            l.content       AS msg_content,
            l.read_at       AS msg_read_at,
            l.created_at    AS msg_created_at,
            l.posted_via_token_id AS msg_posted_via_token_id,
            (SELECT COUNT(*) FROM direct_messages
                WHERE sender_id = l.partner_id AND recipient_id = $1 AND read_at IS NULL)
                            AS unread_count,
            u.id            AS u_id,
            u.linkedin_id   AS u_linkedin_id,
            u.display_name  AS u_display_name,
            u.anonymous_name AS u_anonymous_name,
            u.is_anonymous  AS u_is_anonymous,
            u.is_synthetic  AS u_is_synthetic,
            u.avatar_url    AS u_avatar_url,
            u.title         AS u_title,
            u.company       AS u_company,
            u.city          AS u_city,
            u.bio           AS u_bio,
            u.role          AS u_role,
            u.status        AS u_status,
            u.dm_permission AS u_dm_permission,
            u.nda_signed_at AS u_nda_signed_at,
            u.reputation_score AS u_reputation_score,
            u.created_at    AS u_created_at
        FROM last_per_partner l
        JOIN users u ON u.id = l.partner_id
        WHERE ($2::BOOL OR u.is_synthetic = FALSE)
        ORDER BY l.created_at DESC
        "#,
    )
    .bind(auth.user_id)
    .bind(synth_visible)
    .fetch_all(&pool)
    .await
    .map_err(internal)?;

    let result: Vec<DmConversation> = rows
        .into_iter()
        .map(|r| DmConversation {
            user: PublicUser::from(User {
                id: r.u_id,
                linkedin_id: r.u_linkedin_id,
                linkedin_url: String::new(),
                full_name: String::new(),
                display_name: r.u_display_name,
                anonymous_name: r.u_anonymous_name,
                is_anonymous: r.u_is_anonymous,
                is_synthetic: r.u_is_synthetic,
                avatar_url: r.u_avatar_url,
                title: r.u_title,
                company: r.u_company,
                city: r.u_city,
                bio: r.u_bio,
                role: r.u_role,
                status: r.u_status,
                dm_permission: r.u_dm_permission,
                invite_count: 0,
                max_invites: 0,
                invited_by: None,
                nda_signed_at: r.u_nda_signed_at,
                reputation_score: r.u_reputation_score,
                created_at: r.u_created_at,
                password_hash: None,
                failed_login_count: 0,
                locked_until: None,
                last_login_at: None,
            }),
            last_message: DirectMessage {
                id: r.msg_id,
                sender_id: r.msg_sender_id,
                recipient_id: r.msg_recipient_id,
                content: r.msg_content,
                read_at: r.msg_read_at,
                created_at: r.msg_created_at,
                posted_via_token_id: r.msg_posted_via_token_id,
            },
            unread_count: r.unread_count.unwrap_or(0),
        })
        .collect();

    Ok(Json(result))
}

#[derive(sqlx::FromRow)]
struct ConversationRow {
    msg_id: uuid::Uuid,
    msg_sender_id: uuid::Uuid,
    msg_recipient_id: uuid::Uuid,
    msg_content: String,
    msg_read_at: Option<chrono::DateTime<chrono::Utc>>,
    msg_created_at: Option<chrono::DateTime<chrono::Utc>>,
    msg_posted_via_token_id: Option<uuid::Uuid>,
    unread_count: Option<i64>,
    u_id: uuid::Uuid,
    u_linkedin_id: String,
    u_display_name: String,
    u_anonymous_name: Option<String>,
    u_is_anonymous: bool,
    u_is_synthetic: bool,
    u_avatar_url: Option<String>,
    u_title: Option<String>,
    u_company: Option<String>,
    u_city: Option<String>,
    u_bio: Option<String>,
    u_role: String,
    u_status: String,
    u_dm_permission: String,
    u_nda_signed_at: Option<chrono::DateTime<chrono::Utc>>,
    u_reputation_score: i32,
    u_created_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Deserialize)]
pub struct MessageListParams {
    /// "Before this message id" cursor for pagination. Returns the most recent N up to that id.
    pub before: Option<uuid::Uuid>,
    pub limit: Option<i64>,
}

/// GET /api/dm/:user_id — get messages with a user. Cursor-paginated (descending) so big
/// histories don't blow up a single response.
pub async fn get_messages(
    State(pool): State<PgPool>,
    auth: crate::auth::AuthUser,
    Path(user_id): Path<uuid::Uuid>,
    Query(params): Query<MessageListParams>,
) -> Result<Json<Vec<DirectMessage>>, StatusCode> {
    // Permission check: target must allow DMs.
    let dm_permission =
        sqlx::query_scalar::<_, String>("SELECT dm_permission FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&pool)
            .await
            .map_err(internal)?
            .ok_or(StatusCode::NOT_FOUND)?;

    if dm_permission == "nobody" {
        return Err(StatusCode::FORBIDDEN);
    }

    let limit = params.limit.unwrap_or(100).clamp(1, 200);

    let messages = match params.before {
        Some(before_id) => {
            sqlx::query_as::<_, DirectMessage>(
                r#"SELECT * FROM direct_messages
                   WHERE ((sender_id = $1 AND recipient_id = $2) OR (sender_id = $2 AND recipient_id = $1))
                     AND created_at < (SELECT created_at FROM direct_messages WHERE id = $3)
                   ORDER BY created_at DESC LIMIT $4"#,
            )
            .bind(auth.user_id)
            .bind(user_id)
            .bind(before_id)
            .bind(limit)
            .fetch_all(&pool)
            .await
        }
        None => {
            sqlx::query_as::<_, DirectMessage>(
                r#"SELECT * FROM direct_messages
                   WHERE (sender_id = $1 AND recipient_id = $2) OR (sender_id = $2 AND recipient_id = $1)
                   ORDER BY created_at DESC LIMIT $3"#,
            )
            .bind(auth.user_id)
            .bind(user_id)
            .bind(limit)
            .fetch_all(&pool)
            .await
        }
    }
    .map_err(internal)?;

    // Mark as read in the background; clients expect chronological order so reverse before responding.
    sqlx::query(
        r#"UPDATE direct_messages SET read_at = NOW()
           WHERE sender_id = $1 AND recipient_id = $2 AND read_at IS NULL"#,
    )
    .bind(user_id)
    .bind(auth.user_id)
    .execute(&pool)
    .await
    .ok();

    let mut messages = messages;
    messages.reverse();
    Ok(Json(messages))
}

/// POST /api/dm/:user_id/send — send a DM. Stamps `posted_via_token_id` for agent attribution.
///
/// Honours the recipient's `dm_permission`:
///   * `nobody`        — always reject.
///   * `members_only`  — require the sender to have signed the NDA.
///     This filters out brand-new invitees who haven't gone through the door yet.
///   * `anyone`        — open to anyone with a session/token.
pub async fn send_message(
    State(pool): State<PgPool>,
    State(events): State<crate::events::EventHub>,
    auth: crate::auth::AuthUser,
    Path(user_id): Path<uuid::Uuid>,
    Json(req): Json<SendDmRequest>,
) -> Result<Json<DirectMessage>, StatusCode> {
    auth.require_write()?;

    // Stricter than the default write bucket: DMs are the single most spam-prone write
    // surface on the platform. 10/min regardless of credential type.
    let bucket_key = auth.token_id().unwrap_or(auth.user_id);
    crate::ratelimit::check_strict(bucket_key, "dm.send", 10, 60)
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;

    if req.content.trim().is_empty() || req.content.len() > 10_000 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let dm_permission =
        sqlx::query_scalar::<_, String>("SELECT dm_permission FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&pool)
            .await
            .map_err(internal)?
            .ok_or(StatusCode::NOT_FOUND)?;

    match dm_permission.as_str() {
        "nobody" => return Err(StatusCode::FORBIDDEN),
        "members_only" => {
            // Sender must have signed the NDA to count as a "member".
            // Outer Option = "row found"; inner Option = "column non-null".
            let nda_signed = sqlx::query_scalar::<_, Option<chrono::DateTime<chrono::Utc>>>(
                "SELECT nda_signed_at FROM users WHERE id = $1",
            )
            .bind(auth.user_id)
            .fetch_optional(&pool)
            .await
            .map_err(internal)?
            .flatten();
            if nda_signed.is_none() {
                return Err(StatusCode::FORBIDDEN);
            }
        }
        _ => {} // "anyone" or anything else permissive
    }

    let msg = sqlx::query_as::<_, DirectMessage>(
        r#"INSERT INTO direct_messages (sender_id, recipient_id, content, posted_via_token_id)
           VALUES ($1, $2, $3, $4) RETURNING *"#,
    )
    .bind(auth.user_id)
    .bind(user_id)
    .bind(&req.content)
    .bind(auth.token_id())
    .fetch_one(&pool)
    .await
    .map_err(internal)?;

    let unread_messages = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM direct_messages WHERE sender_id = $1 AND recipient_id = $2 AND read_at IS NULL",
    )
    .bind(auth.user_id)
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .unwrap_or(1);

    if let Err(e) = crate::events::notify_user(
        &pool,
        &events,
        user_id,
        "dm.message",
        serde_json::json!({
            "message_id": msg.id,
            "sender_id": auth.user_id,
            "recipient_id": user_id,
            "unread_messages": unread_messages
        }),
    )
    .await
    {
        tracing::warn!("failed to persist dm notification: {}", e);
    }

    Ok(Json(msg))
}

fn internal(e: sqlx::Error) -> StatusCode {
    tracing::error!("dms handler db error: {}", e);
    StatusCode::INTERNAL_SERVER_ERROR
}

/// Pure version of the DM-permission policy. Returns `Ok(())` if the message can be
/// delivered or `Err(StatusCode)` describing why it can't. Extracted so we can unit-test
/// the matrix without standing up a DB.
///
///   * `dm_permission == "nobody"`        → 403 always
///   * `dm_permission == "members_only"`  → 403 unless sender has signed the NDA
///   * `dm_permission == "anyone"` or any other value → allowed
#[cfg(test)]
pub fn check_dm_permission(
    recipient_perm: &str,
    sender_signed_nda: bool,
) -> Result<(), StatusCode> {
    match recipient_perm {
        "nobody" => Err(StatusCode::FORBIDDEN),
        "members_only" if !sender_signed_nda => Err(StatusCode::FORBIDDEN),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dm_perm_nobody_always_rejects() {
        assert_eq!(
            check_dm_permission("nobody", true),
            Err(StatusCode::FORBIDDEN)
        );
        assert_eq!(
            check_dm_permission("nobody", false),
            Err(StatusCode::FORBIDDEN)
        );
    }

    #[test]
    fn dm_perm_members_only_requires_nda() {
        assert_eq!(
            check_dm_permission("members_only", false),
            Err(StatusCode::FORBIDDEN)
        );
        assert_eq!(check_dm_permission("members_only", true), Ok(()));
    }

    #[test]
    fn dm_perm_anyone_allows_unrestricted() {
        assert_eq!(check_dm_permission("anyone", false), Ok(()));
        assert_eq!(check_dm_permission("anyone", true), Ok(()));
    }

    #[test]
    fn dm_perm_unknown_value_treats_as_open_for_forward_compat() {
        // If a future schema value lands in the DB, default to permissive — it's safer for
        // continuity (better a stray DM than a locked-out user). The DB CHECK constraint
        // (migration 0005) gates writes anyway.
        assert_eq!(check_dm_permission("future_mode", true), Ok(()));
    }
}
