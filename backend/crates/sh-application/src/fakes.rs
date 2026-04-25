//! In-memory fakes for testing.
//!
//! Compiled only for tests (or behind the `fakes` feature) so production
//! code paths don't accidentally instantiate them. These deliberately have
//! NO behaviour beyond what's needed to exercise a use case.

use async_trait::async_trait;
use std::sync::Mutex;
use std::time::SystemTime;

use crate::clock::Clock;
use crate::errors::AppError;
use crate::id_gen::IdGen;
use crate::ports::{PostRecord, PostRepo, ThreadRecord, ThreadRepo, UserRecord, UserRepo};
use sh_domain::{InvitationId, NdaSignatureId, PostId, ThreadId, TokenId, UserId, Username};

// ─── Clock fakes ─────────────────────────────────────────────────────────────

/// Returns the same `SystemTime` every call — useful for deterministic
/// snapshot-style tests.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock(pub SystemTime);

impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        self.0
    }
}

// ─── IdGen fakes ─────────────────────────────────────────────────────────────

/// Deterministic id generator: reuses the same UUID for every call of a given
/// resource type. Useful for snapshot tests where you want stable output.
///
/// For tests that need DISTINCT ids, prefer the production `Uuidv4Gen`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ConstantIdGen;

impl IdGen for ConstantIdGen {
    fn user(&self) -> UserId {
        UserId::from(uuid::Uuid::from_u128(
            0x1111_1111_1111_1111_1111_1111_1111_1111,
        ))
    }
    fn thread(&self) -> ThreadId {
        ThreadId::from(uuid::Uuid::from_u128(
            0x2222_2222_2222_2222_2222_2222_2222_2222,
        ))
    }
    fn post(&self) -> PostId {
        PostId::from(uuid::Uuid::from_u128(
            0x3333_3333_3333_3333_3333_3333_3333_3333,
        ))
    }
    fn invitation(&self) -> InvitationId {
        InvitationId::from(uuid::Uuid::from_u128(
            0x4444_4444_4444_4444_4444_4444_4444_4444,
        ))
    }
    fn token(&self) -> TokenId {
        TokenId::from(uuid::Uuid::from_u128(
            0x5555_5555_5555_5555_5555_5555_5555_5555,
        ))
    }
    fn nda_signature(&self) -> NdaSignatureId {
        NdaSignatureId::from(uuid::Uuid::from_u128(
            0x6666_6666_6666_6666_6666_6666_6666_6666,
        ))
    }
}

// ─── Repo fakes ──────────────────────────────────────────────────────────────

/// In-memory user repo. Stores records under a Mutex; no concurrency checks
/// beyond the lock — these are for tests, not production load.
#[derive(Default)]
pub struct InMemoryUserRepo {
    state: Mutex<Vec<UserRecord>>,
}

#[async_trait]
impl UserRepo for InMemoryUserRepo {
    async fn by_id(&self, id: UserId) -> Result<Option<UserRecord>, AppError> {
        let g = self
            .state
            .lock()
            .map_err(|e| AppError::Repo(e.to_string()))?;
        Ok(g.iter().find(|u| u.id == id).cloned())
    }
    async fn by_username(&self, username: &Username) -> Result<Option<UserRecord>, AppError> {
        let g = self
            .state
            .lock()
            .map_err(|e| AppError::Repo(e.to_string()))?;
        Ok(g.iter().find(|u| &u.username == username).cloned())
    }
    async fn insert(&self, record: &UserRecord) -> Result<(), AppError> {
        let mut g = self
            .state
            .lock()
            .map_err(|e| AppError::Repo(e.to_string()))?;
        if g.iter().any(|u| u.username == record.username) {
            return Err(AppError::Conflict);
        }
        g.push(record.clone());
        Ok(())
    }
}

/// In-memory thread repo.
#[derive(Default)]
pub struct InMemoryThreadRepo {
    state: Mutex<Vec<ThreadRecord>>,
}

#[async_trait]
impl ThreadRepo for InMemoryThreadRepo {
    async fn by_id(&self, id: ThreadId) -> Result<Option<ThreadRecord>, AppError> {
        let g = self
            .state
            .lock()
            .map_err(|e| AppError::Repo(e.to_string()))?;
        Ok(g.iter().find(|t| t.id == id).cloned())
    }
    async fn insert(&self, record: &ThreadRecord) -> Result<(), AppError> {
        let mut g = self
            .state
            .lock()
            .map_err(|e| AppError::Repo(e.to_string()))?;
        g.push(record.clone());
        Ok(())
    }
}

/// In-memory post repo.
#[derive(Default)]
pub struct InMemoryPostRepo {
    state: Mutex<Vec<PostRecord>>,
}

#[async_trait]
impl PostRepo for InMemoryPostRepo {
    async fn insert(&self, record: &PostRecord) -> Result<(), AppError> {
        let mut g = self
            .state
            .lock()
            .map_err(|e| AppError::Repo(e.to_string()))?;
        g.push(record.clone());
        Ok(())
    }
    async fn list_for_thread(&self, thread_id: ThreadId) -> Result<Vec<PostRecord>, AppError> {
        let g = self
            .state
            .lock()
            .map_err(|e| AppError::Repo(e.to_string()))?;
        Ok(g.iter()
            .filter(|p| p.thread_id == thread_id)
            .cloned()
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sh_domain::{DisplayName, Username};

    fn sample_user(id_byte: u8) -> UserRecord {
        UserRecord {
            id: UserId::from(uuid::Uuid::from_bytes([id_byte; 16])),
            username: Username::parse(&format!("user{id_byte}")).unwrap(),
            display_name: DisplayName::parse(&format!("User {id_byte}")).unwrap(),
        }
    }

    #[tokio::test]
    async fn user_repo_round_trip() {
        let repo = InMemoryUserRepo::default();
        let u = sample_user(1);
        repo.insert(&u).await.unwrap();
        let found = repo.by_id(u.id).await.unwrap().unwrap();
        assert_eq!(found, u);
        let by_name = repo.by_username(&u.username).await.unwrap().unwrap();
        assert_eq!(by_name, u);
    }

    #[tokio::test]
    async fn user_repo_rejects_username_collision() {
        let repo = InMemoryUserRepo::default();
        let u1 = sample_user(2);
        let u2 = UserRecord {
            id: UserId::new(),
            username: u1.username.clone(),
            display_name: DisplayName::parse("Different").unwrap(),
        };
        repo.insert(&u1).await.unwrap();
        match repo.insert(&u2).await {
            Err(AppError::Conflict) => {}
            other => panic!("expected Conflict, got {other:?}"),
        }
    }

    #[test]
    fn fixed_clock_is_fixed() {
        let t = SystemTime::now();
        let c = FixedClock(t);
        assert_eq!(c.now(), t);
        assert_eq!(c.now(), t);
    }

    #[test]
    fn constant_id_gen_returns_deterministic_ids() {
        let g = ConstantIdGen;
        assert_eq!(g.user(), g.user(), "deterministic by design");
        assert_ne!(g.user().into_uuid(), g.thread().into_uuid());
    }
}
