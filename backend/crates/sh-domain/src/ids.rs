//! Typed identifiers — one newtype per resource.
//!
//! The shape `pub struct UserId(pub Uuid)` with `#[serde(transparent)]`
//! makes the id wire-compatible with raw UUIDs (so the JSON looks the same
//! as before) while making it a *type error* to pass a `ThreadId` where a
//! `UserId` was expected.
//!
//! Why the inner field is `pub`: callers need to deconstruct for sqlx
//! `query!()` macros. Hiding it would force noisy `.0` accessor calls
//! everywhere. We accept the tradeoff because the macro [`typed_id!`]
//! constrains every typed id to the same shape.
//!
//! ## Adding a new id
//!
//! 1. Decide it's truly a new resource (don't make ad-hoc ids).
//! 2. Add a `typed_id!(YourId, "Doc string");` line below.
//! 3. Re-export from `crate::ids` (already done by the macro since it's a
//!    `pub` item in this module) and from `lib.rs`.
//! 4. Run `cargo public-api -p sh-domain` and update
//!    `agent/public-api/sh-domain.txt`.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! typed_id {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        ///
        /// Wire format: a plain UUID v4 string (e.g.
        /// `"4c8a2e1b-…"`). The newtype is `#[serde(transparent)]` so JSON
        /// payloads are identical to the underlying `uuid::Uuid`.
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            /// Mint a fresh v4 id.
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }

            /// Borrow the underlying uuid.
            pub fn as_uuid(&self) -> &Uuid {
                &self.0
            }

            /// Consume into the underlying uuid.
            pub fn into_uuid(self) -> Uuid {
                self.0
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl From<Uuid> for $name {
            fn from(u: Uuid) -> Self {
                Self(u)
            }
        }

        impl From<$name> for Uuid {
            fn from(id: $name) -> Uuid {
                id.0
            }
        }

        impl core::fmt::Display for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                core::fmt::Display::fmt(&self.0, f)
            }
        }

        impl core::str::FromStr for $name {
            type Err = uuid::Error;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Uuid::parse_str(s).map(Self)
            }
        }
    };
}

typed_id!(UserId, "Stable identifier for a user account.");
typed_id!(ThreadId, "Stable identifier for a thread.");
typed_id!(PostId, "Stable identifier for a post within a thread.");
typed_id!(RoomId, "Stable identifier for a room.");
typed_id!(
    InvitationId,
    "Stable identifier for an invitation code's row."
);
typed_id!(TokenId, "Stable identifier for an issued API token.");
typed_id!(
    NdaSignatureId,
    "Stable identifier for a Vault NDA signature record."
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_through_json() {
        let id = UserId::new();
        let s = serde_json::to_string(&id).unwrap();
        // Transparent: JSON should equal the bare UUID string.
        assert_eq!(s, format!("\"{}\"", id.0));
        let back: UserId = serde_json::from_str(&s).unwrap();
        assert_eq!(back, id);
    }

    #[test]
    fn ids_parse_from_str() {
        use core::str::FromStr;
        let raw = Uuid::new_v4();
        let parsed = ThreadId::from_str(&raw.to_string()).unwrap();
        assert_eq!(parsed.into_uuid(), raw);
    }

    #[test]
    fn distinct_id_types_dont_mix() {
        // This test is documentation — the assertion is "this code WOULD NOT
        // compile if you swapped the types". We verify the runtime values are
        // distinct as a smoke test.
        let u: UserId = UserId::new();
        let t: ThreadId = ThreadId::new();
        // Cannot assert_eq!(u, t) — they're different types. Good.
        assert_ne!(u.into_uuid(), t.into_uuid());
    }

    #[test]
    fn default_is_fresh_uuid() {
        let a: PostId = PostId::default();
        let b: PostId = PostId::default();
        assert_ne!(a, b, "Default::default should mint, not return zero");
    }

    #[test]
    fn display_matches_uuid_display() {
        let id = RoomId::new();
        assert_eq!(format!("{id}"), format!("{}", id.0));
    }

    #[test]
    fn parse_failure_is_uuid_error() {
        use core::str::FromStr;
        assert!(UserId::from_str("not-a-uuid").is_err());
    }
}
