use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

// ── User ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct User {
    pub id: Uuid,
    pub linkedin_id: String,
    pub linkedin_url: String,
    pub full_name: String,
    pub display_name: String,
    pub anonymous_name: Option<String>,
    pub is_anonymous: bool,
    pub is_synthetic: bool,
    pub avatar_url: Option<String>,
    pub title: Option<String>,
    pub company: Option<String>,
    pub city: Option<String>,
    pub bio: Option<String>,
    pub role: String,
    pub status: String,
    pub dm_permission: String,
    pub invite_count: i32,
    pub max_invites: i32,
    pub invited_by: Option<Uuid>,
    pub nda_signed_at: Option<DateTime<Utc>>,
    pub reputation_score: i32,
    pub created_at: Option<DateTime<Utc>>,
    /// argon2id PHC string. NULL for rows created before the round-6 migration.
    /// **Never** surfaced over the wire — `#[serde(skip_serializing)]` below
    /// makes sure `/auth/me`, `/admin/users`, and any other `Json<User>` response
    /// can't leak the hash. `skip_deserializing` is set too so we never accept an
    /// externally-supplied hash (defence in depth against a future mistake).
    #[sqlx(default)]
    #[serde(skip_serializing, skip_deserializing)]
    pub password_hash: Option<String>,
    /// Rolling count; reset on a successful login.
    #[sqlx(default)]
    pub failed_login_count: i32,
    /// When set in the future, login attempts return 423.
    #[sqlx(default)]
    pub locked_until: Option<DateTime<Utc>>,
    /// Stamped on every successful login. Surfaced in admin views only.
    #[sqlx(default)]
    pub last_login_at: Option<DateTime<Utc>>,
}

/// Public-facing user (respects anonymity).
///
/// `linkedin_id` is now `Option<String>` so it can be omitted entirely from anonymous
/// projections — the prior version leaked the real LinkedIn handle even when the user
/// had `is_anonymous=true`, which fully de-anonymized them despite the rest of the
/// fields being correctly redacted.
#[derive(Debug, Clone, Serialize)]
pub struct PublicUser {
    pub id: Uuid,
    pub linkedin_id: Option<String>,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub title: Option<String>,
    pub company: Option<String>,
    pub city: Option<String>,
    pub bio: Option<String>,
    pub role: String,
    pub status: String,
    pub dm_permission: String,
    pub created_at: Option<DateTime<Utc>>,
    pub nda_signed_at: Option<DateTime<Utc>>,
    pub reputation_score: i32,
    pub is_synthetic: bool,
    pub anonymous_name: Option<String>,
    pub is_anonymous: bool,
}

impl From<User> for PublicUser {
    fn from(u: User) -> Self {
        // Take a borrow first so we can branch without consuming. Then move only the
        // fields we keep into the result. Avoids the prior pattern of cloning anything.
        if u.is_anonymous {
            PublicUser {
                id: u.id,
                // PRIVACY: do NOT leak the real linkedin_id under anonymity.
                linkedin_id: None,
                display_name: u.anonymous_name.unwrap_or_else(|| "Anonymous".to_string()),
                avatar_url: None,
                title: None,
                company: None,
                city: None,
                bio: u.bio,
                role: u.role,
                status: u.status,
                dm_permission: u.dm_permission,
                created_at: u.created_at,
                nda_signed_at: u.nda_signed_at,
                reputation_score: u.reputation_score,
                is_synthetic: u.is_synthetic,
                // The anonymous_name field is intentionally a literal "Anonymous" rather
                // than the user's chosen handle (which is in display_name) so external
                // consumers can't correlate sessions back to the chosen handle.
                anonymous_name: Some("Anonymous".to_string()),
                is_anonymous: true,
            }
        } else {
            PublicUser {
                id: u.id,
                linkedin_id: Some(u.linkedin_id),
                display_name: u.display_name,
                avatar_url: u.avatar_url,
                title: u.title,
                company: u.company,
                city: u.city,
                bio: u.bio,
                role: u.role,
                status: u.status,
                dm_permission: u.dm_permission,
                created_at: u.created_at,
                nda_signed_at: u.nda_signed_at,
                reputation_score: u.reputation_score,
                is_synthetic: u.is_synthetic,
                anonymous_name: u.anonymous_name,
                is_anonymous: u.is_anonymous,
            }
        }
    }
}

// ── Room ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Room {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub is_private: bool,
    pub sort_order: i32,
    pub created_at: Option<DateTime<Utc>>,
    #[sqlx(default)]
    pub access_level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct RoomPetition {
    pub id: Uuid,
    pub petitioner_id: Uuid,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub icon: Option<String>,
    pub status: String,
    pub vote_count: i32,
    pub created_at: DateTime<Utc>,
    #[sqlx(default)]
    pub has_voted: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreatePetitionRequest {
    pub name: String,
    pub slug: String,
    pub description: String,
    pub icon: Option<String>,
}

// ── Thread ────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Thread {
    pub id: Uuid,
    pub room_id: Uuid,
    pub author_id: Uuid,
    pub title: String,
    pub pinned: bool,
    pub reply_count: i32,
    pub last_activity_at: Option<DateTime<Utc>>,
    pub status: String,
    pub git_export_path: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    /// Set when an API token was used to post this thread; null for human posts.
    #[sqlx(default)]
    pub posted_via_token_id: Option<Uuid>,
    /// True if this thread is Vault-only — only Vault NDA signers may read or reply.
    /// All thread/post list endpoints server-side-filter on this column for
    /// non-signers, and every single-item fetch returns 404 (not 403) to non-signers
    /// so we don't leak the existence of the thread.
    #[sqlx(default)]
    pub is_vault_only: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ThreadWithAuthor {
    #[serde(flatten)]
    pub thread: Thread,
    pub author: PublicUser,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommonsThreadResponse {
    #[serde(flatten)]
    pub thread: Thread,
    pub author: PublicUser,
    pub room_name: String,
    pub room_slug: String,
}

// ── Post ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Post {
    pub id: Uuid,
    pub thread_id: Uuid,
    pub author_id: Uuid,
    pub content: String,
    pub image_url: Option<String>,
    pub upvote_count: i32,
    pub downvote_count: i32,
    pub changed_my_mind_count: i32,
    #[sqlx(default)]
    pub user_vote: Option<i32>,
    pub created_at: Option<DateTime<Utc>>,
    /// Set when an API token was used to post; null for human posts.
    #[sqlx(default)]
    pub posted_via_token_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PostWithAuthor {
    #[serde(flatten)]
    pub post: Post,
    pub author: PublicUser,
}

// ── Invitation ────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Invitation {
    pub id: Uuid,
    pub inviter_id: Option<Uuid>,
    pub code: String,
    pub status: String,
    pub claimed_by: Option<Uuid>,
    pub created_at: Option<DateTime<Utc>>,
    pub claimed_at: Option<DateTime<Utc>>,
}

// ── Direct Message ────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct DirectMessage {
    pub id: Uuid,
    pub sender_id: Uuid,
    pub recipient_id: Uuid,
    pub content: String,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: Option<DateTime<Utc>>,
    /// Set when an API token was used to send; null for human-sent messages.
    #[sqlx(default)]
    pub posted_via_token_id: Option<Uuid>,
}

// ── Flag ──────────────────────────────────────────

#[allow(dead_code)] // Schema mirror — currently only used as an INSERT target, but kept for future admin queries.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Flag {
    pub id: Uuid,
    pub reporter_id: Uuid,
    pub target_id: Uuid,
    pub reason: String,
    pub detail: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
}

// ── App Feedback ──────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AppFeedback {
    pub id: Uuid,
    pub user_id: Uuid,
    pub content: String,
    pub created_at: Option<DateTime<Utc>>,
}

// ── API Request/Response types ────────────────────

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub user: PublicUser,
}

#[derive(Debug, Deserialize)]
pub struct CreateThreadRequest {
    pub title: String,
    pub content: String, // first post body
    pub image_url: Option<String>,
    /// If true, the thread (and all its posts) are visible only to Vault NDA signers.
    /// Rejected with 403 at the handler layer if the creator hasn't signed the Vault NDA.
    #[serde(default)]
    pub is_vault_only: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreatePostRequest {
    pub content: String,
    pub image_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SendDmRequest {
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct FlagRequest {
    pub target_id: Uuid,
    pub reason: String,
    pub detail: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProfileRequest {
    pub display_name: Option<String>,
    pub anonymous_name: Option<String>,
    pub is_anonymous: Option<bool>,
    pub title: Option<String>,
    pub company: Option<String>,
    pub city: Option<String>,
    pub bio: Option<String>,
    pub dm_permission: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct InviteResponse {
    pub code: String,
    pub url: String,
}

#[derive(Debug, Serialize)]
pub struct DmConversation {
    pub user: PublicUser,
    pub last_message: DirectMessage,
    pub unread_count: i64,
}

#[derive(Debug, Deserialize)]
pub struct PostFeedbackRequest {
    pub vote_type: i32,
}

// ── Application Error ─────────────────────────────

pub enum AppError {
    Database(sqlx::Error),
    NotFound,
}

impl axum::response::IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        match self {
            AppError::Database(err) => {
                tracing::error!("Database Error: {}", err);
                (
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    "Internal Server Error",
                )
                    .into_response()
            }
            AppError::NotFound => (axum::http::StatusCode::NOT_FOUND, "Not Found").into_response(),
        }
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        match err {
            sqlx::Error::RowNotFound => AppError::NotFound,
            _ => AppError::Database(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use uuid::Uuid;

    fn sample_user(is_anonymous: bool, anon_name: Option<&str>) -> User {
        User {
            id: Uuid::new_v4(),
            linkedin_id: "real_li".into(),
            linkedin_url: "https://linkedin.com/in/real".into(),
            full_name: "Real Full Name".into(),
            display_name: "Real Display Name".into(),
            anonymous_name: anon_name.map(String::from),
            is_anonymous,
            is_synthetic: false,
            avatar_url: Some("https://example.com/avatar.png".into()),
            title: Some("Director".into()),
            company: Some("Acme".into()),
            city: Some("Austin".into()),
            bio: Some("hello".into()),
            role: "member".into(),
            status: "active".into(),
            dm_permission: "anyone".into(),
            invite_count: 0,
            max_invites: 3,
            invited_by: None,
            nda_signed_at: Some(Utc::now()),
            reputation_score: 100,
            created_at: Some(Utc::now()),
            password_hash: None,
            failed_login_count: 0,
            locked_until: None,
            last_login_at: None,
        }
    }

    #[test]
    fn public_view_of_non_anonymous_user_passes_through_real_identity() {
        let u = sample_user(false, Some("anon_handle"));
        let pu = PublicUser::from(u.clone());
        assert_eq!(pu.display_name, "Real Display Name");
        assert_eq!(pu.linkedin_id.as_deref(), Some("real_li"));
        assert_eq!(pu.title.as_deref(), Some("Director"));
        assert_eq!(pu.company.as_deref(), Some("Acme"));
        assert_eq!(pu.city.as_deref(), Some("Austin"));
        assert!(pu.avatar_url.is_some());
        assert!(!pu.is_anonymous);
    }

    #[test]
    fn public_view_of_anonymous_user_redacts_identifying_fields() {
        let u = sample_user(true, Some("anon_handle"));
        let pu = PublicUser::from(u);
        // Display name must come from the anonymous handle, never the real name.
        assert_eq!(pu.display_name, "anon_handle");
        // PRIVACY: linkedin_id was previously leaked even under anonymity. Hard-assert
        // it stays None — the whole point of "anonymous" is the LinkedIn identity is hidden.
        assert!(
            pu.linkedin_id.is_none(),
            "linkedin_id leaked under anonymity"
        );
        // Avatar / title / company / city must be hidden — these are the other de-anonymizing leaks.
        assert!(pu.avatar_url.is_none(), "avatar leaked under anonymity");
        assert!(pu.title.is_none(), "title leaked under anonymity");
        assert!(pu.company.is_none(), "company leaked under anonymity");
        assert!(pu.city.is_none(), "city leaked under anonymity");
        // Bio is editorial, kept on purpose.
        assert_eq!(pu.bio.as_deref(), Some("hello"));
        assert!(pu.is_anonymous);
        assert_eq!(pu.anonymous_name.as_deref(), Some("Anonymous"));
    }

    #[test]
    fn public_view_of_anonymous_user_without_handle_falls_back_to_anonymous_label() {
        let u = sample_user(true, None);
        let pu = PublicUser::from(u);
        assert_eq!(pu.display_name, "Anonymous");
    }

    #[test]
    fn user_serialization_never_includes_password_hash() {
        // Defence in depth — if a careless future change returns `Json<User>` somewhere,
        // the hash still must not appear in the wire format.
        let mut u = sample_user(false, None);
        u.password_hash = Some("$argon2id$v=19$m=19456,t=2,p=1$salty$hashy".into());
        let json = serde_json::to_value(&u).expect("user should serialize");
        assert!(
            json.get("password_hash").is_none(),
            "password_hash must be stripped from JSON, got: {:?}",
            json.get("password_hash")
        );
        // Sanity: other fields still serialize.
        assert_eq!(
            json.get("display_name").and_then(|v| v.as_str()),
            Some("Real Display Name")
        );
    }
}
