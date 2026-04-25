//! # sh-application
//!
//! Application-layer port traits — the seam between domain types
//! ([`sh_domain`]) and concrete adapters (sqlx, jwt, argon2, …).
//!
//! Phase 5 ships the **scaffold only**: traits and minimal in-memory fakes
//! for testing. No production handler uses these yet. The seam exists so
//! Phase 6 can adopt them incrementally without inventing the trait shape
//! under deadline pressure.
//!
//! ## Layering rules
//!
//! ```text
//! sh-domain      pure types, validators, error codes (no async)
//!     ↑
//! sh-application port traits (this crate; only async-trait, no I/O)
//!     ↑
//! signalhouse-backend (axum + sqlx + jwt + argon2 + …)
//! ```
//!
//! Code that needs an async DB call should depend on a `*Repo` trait here,
//! not on sqlx directly. The handler then takes a `&dyn UserRepo` (or
//! generic `R: UserRepo`) and the production wiring picks the sqlx adapter.
//!
//! ## What does NOT belong here
//!
//! - Concrete sqlx queries (those go in `signalhouse-backend` today,
//!   eventual `sh-adapters-postgres` in Phase 7).
//! - Anything that opens a TCP socket or spawns a task.
//! - HTTP types — those stay in `signalhouse-backend::error`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod clock;
pub mod errors;
pub mod id_gen;
pub mod ports;

pub use clock::Clock;
pub use errors::AppError;
pub use id_gen::IdGen;
pub use ports::{PostRepo, ThreadRepo, UserRepo};

#[cfg(any(test, feature = "fakes"))]
pub mod fakes;
