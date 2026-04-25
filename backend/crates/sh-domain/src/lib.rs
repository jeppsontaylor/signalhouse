//! # sh-domain
//!
//! Pure domain types for Signal House.
//!
//! This crate is the **Contract surface**: the names, IDs, and value objects
//! every other crate uses to talk about the same things. It has zero
//! dependencies on I/O frameworks (no axum, no sqlx, no tokio) so it
//! compiles fast, tests fast, and can be reused by tools that don't need
//! the full HTTP server.
//!
//! ## What lives here
//!
//! - [`ids`] — newtype-wrapped `Uuid` values, one per resource. The type
//!   system distinguishes a `UserId` from a `ThreadId` so a swap is a
//!   compile error rather than a silent bug.
//! - [`values`] — validated value objects: `DisplayName`, `Username`,
//!   `RoomSlug`, `PostContent`. Each has a `parse(&str) -> Result<Self, _>`
//!   constructor. The type guarantees the invariants hold.
//! - [`error::DomainError`] — the validation-failure enum returned by every
//!   constructor. Each variant has a stable `code()` string for cross-layer
//!   error mapping.
//!
//! ## What does NOT live here
//!
//! - HTTP types (those live in `signalhouse-backend::error::ApiError`).
//! - Persistence types (sqlx rows live in handlers / future
//!   `sh-adapters-postgres`).
//! - Business logic / use cases (those will live in a future
//!   `sh-application` crate; for now they live in the handler files).
//!
//! ## Public API stability
//!
//! Adding, removing, or changing any public item is a public-API change.
//! CI runs `cargo public-api --diff-git-checkouts main HEAD -p sh-domain`
//! and fails on drift. See `agent/public-api/sh-domain.txt` for the locked
//! baseline.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod error;
pub mod ids;
pub mod values;

pub use error::DomainError;
pub use ids::{InvitationId, NdaSignatureId, PostId, RoomId, ThreadId, TokenId, UserId};
pub use values::{DisplayName, PostContent, RoomSlug, Username};

/// Crate version string, useful for diagnostics and `whoami` endpoints.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
