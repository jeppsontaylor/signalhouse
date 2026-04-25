//! [`IdGen`] — abstract source of typed IDs.
//!
//! Wrapping id minting behind a port lets tests use deterministic
//! sequences. Production wires `Uuidv4Gen`; tests use `SequentialIdGen`
//! from `crate::fakes`.

use sh_domain::{InvitationId, NdaSignatureId, PostId, ThreadId, TokenId, UserId};

/// Source of new typed identifiers. One method per resource so test fakes
/// can return distinct, deterministic sequences per resource type.
pub trait IdGen: Send + Sync + 'static {
    /// Mint a new `UserId`.
    fn user(&self) -> UserId;
    /// Mint a new `ThreadId`.
    fn thread(&self) -> ThreadId;
    /// Mint a new `PostId`.
    fn post(&self) -> PostId;
    /// Mint a new `InvitationId`.
    fn invitation(&self) -> InvitationId;
    /// Mint a new `TokenId`.
    fn token(&self) -> TokenId;
    /// Mint a new `NdaSignatureId`.
    fn nda_signature(&self) -> NdaSignatureId;
}

/// Production id generator backed by `Uuid::new_v4()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Uuidv4Gen;

impl IdGen for Uuidv4Gen {
    fn user(&self) -> UserId {
        UserId::new()
    }
    fn thread(&self) -> ThreadId {
        ThreadId::new()
    }
    fn post(&self) -> PostId {
        PostId::new()
    }
    fn invitation(&self) -> InvitationId {
        InvitationId::new()
    }
    fn token(&self) -> TokenId {
        TokenId::new()
    }
    fn nda_signature(&self) -> NdaSignatureId {
        NdaSignatureId::new()
    }
}
