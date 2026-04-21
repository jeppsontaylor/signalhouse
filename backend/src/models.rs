use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use chrono::{DateTime, Utc};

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
}

/// Public-facing user (respects anonymity)
#[derive(Debug, Clone, Serialize)]
pub struct PublicUser {
    pub id: Uuid,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub title: Option<String>,
    pub company: Option<String>,
    pub city: Option<String>,
    pub bio: Option<String>,
    pub role: String,
    pub status: String,
    pub created_at: Option<DateTime<Utc>>,
    pub nda_signed_at: Option<DateTime<Utc>>,
    pub reputation_score: i32,
}

impl From<User> for PublicUser {
    fn from(u: User) -> Self {
        if u.is_anonymous {
            PublicUser {
                id: u.id,
                display_name: u.anonymous_name.unwrap_or_else(|| "Anonymous".to_string()),
                avatar_url: None,
                title: None,
                company: None,
                city: None,
                bio: u.bio,
                role: u.role,
                status: u.status,
                created_at: u.created_at,
                nda_signed_at: u.nda_signed_at,
                reputation_score: u.reputation_score,
            }
        } else {
            PublicUser {
                id: u.id,
                display_name: u.display_name,
                avatar_url: u.avatar_url,
                title: u.title,
                company: u.company,
                city: u.city,
                bio: u.bio,
                role: u.role,
                status: u.status,
                created_at: u.created_at,
                nda_signed_at: u.nda_signed_at,
                reputation_score: u.reputation_score,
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
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ThreadWithAuthor {
    #[serde(flatten)]
    pub thread: Thread,
    pub author: PublicUser,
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
    pub inviter_id: Uuid,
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
}

// ── Flag ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Flag {
    pub id: Uuid,
    pub reporter_id: Uuid,
    pub target_id: Uuid,
    pub reason: String,
    pub detail: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
}

// ── API Request/Response types ────────────────────

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub linkedin_id: String,
}

#[derive(Debug, Deserialize)]
pub struct SignupRequest {
    pub invite_code: String,
    pub linkedin_id: String,
    pub linkedin_url: String,
    pub full_name: String,
    pub display_name: String,
    pub title: Option<String>,
    pub company: Option<String>,
    pub city: Option<String>,
    pub bio: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user: PublicUser,
}

#[derive(Debug, Deserialize)]
pub struct CreateThreadRequest {
    pub title: String,
    pub content: String, // first post body
    pub image_url: Option<String>,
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
