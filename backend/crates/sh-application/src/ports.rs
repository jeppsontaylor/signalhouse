//! Port traits — what services need from the outside world.
//!
//! Each trait is small on purpose: a use case typically depends on a single
//! port, which keeps the test surface minimal. Wide adapters (the sqlx
//! implementation lives elsewhere) implement multiple ports.
//!
//! All methods are `async` via `async-trait` so we don't constrain the
//! choice of executor here.

use async_trait::async_trait;
use sh_domain::{DisplayName, PostContent, PostId, ThreadId, UserId, Username};

use crate::errors::AppError;

// ─── values returned by repos (skinny, no DB types) ──────────────────────────

/// Subset of user data the application layer cares about. Adapters project
/// from richer DB rows down to this.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRecord {
    /// Stable identifier.
    pub id: UserId,
    /// Login handle.
    pub username: Username,
    /// Display name.
    pub display_name: DisplayName,
}

/// Subset of thread data the application layer cares about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadRecord {
    /// Stable identifier.
    pub id: ThreadId,
    /// Author of the thread.
    pub author_id: UserId,
    /// Display title.
    pub title: String,
    /// True for Vault-only threads.
    pub is_vault_only: bool,
}

/// Subset of post data the application layer cares about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostRecord {
    /// Stable identifier.
    pub id: PostId,
    /// Thread this post belongs to.
    pub thread_id: ThreadId,
    /// Author of the post.
    pub author_id: UserId,
    /// Validated body.
    pub body: PostContent,
}

// ─── traits ──────────────────────────────────────────────────────────────────

/// User repository.
#[async_trait]
pub trait UserRepo: Send + Sync + 'static {
    /// Look up a user by id. `Ok(None)` for "doesn't exist", `Err` for I/O failure.
    async fn by_id(&self, id: UserId) -> Result<Option<UserRecord>, AppError>;

    /// Look up a user by username (case-insensitive at the adapter layer).
    async fn by_username(&self, username: &Username) -> Result<Option<UserRecord>, AppError>;

    /// Insert a new user record. Adapter is responsible for unique-username
    /// enforcement; collision returns [`AppError::Conflict`].
    async fn insert(&self, record: &UserRecord) -> Result<(), AppError>;
}

/// Thread repository.
#[async_trait]
pub trait ThreadRepo: Send + Sync + 'static {
    /// Look up a thread by id.
    async fn by_id(&self, id: ThreadId) -> Result<Option<ThreadRecord>, AppError>;

    /// Insert a new thread.
    async fn insert(&self, record: &ThreadRecord) -> Result<(), AppError>;
}

/// Post repository.
#[async_trait]
pub trait PostRepo: Send + Sync + 'static {
    /// Insert a new post.
    async fn insert(&self, record: &PostRecord) -> Result<(), AppError>;

    /// List posts in a thread, oldest first.
    async fn list_for_thread(&self, thread_id: ThreadId) -> Result<Vec<PostRecord>, AppError>;
}
