//! ApiError snapshot tests live INLINE in `backend/src/error.rs` — see the
//! `snapshots` module there. Integration tests in this file would require
//! exposing `signalhouse_backend` as a library crate (currently it's
//! bin-only), which is parked for Phase 5.
//!
//! This file is intentionally empty; it exists only because Cargo discovers
//! every `.rs` file under `tests/` and we don't want the directory to be
//! confusingly absent.
