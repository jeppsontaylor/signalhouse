//! Property-based tests for the sh-domain parsers and typed IDs.
//!
//! These complement the example-based tests inside each module. Examples
//! catch known cases; properties catch shapes we forgot to think about.
//!
//! Run with: `cargo nextest run -p sh-domain` (these tests live in
//! `tests/`, so they're integration-test crates picked up automatically).

use proptest::prelude::*;
use sh_domain::{
    DisplayName, DomainError, NdaSignatureId, PostContent, PostId, RoomId, RoomSlug, ThreadId,
    TokenId, UserId, Username,
};

// ─── helpers ──────────────────────────────────────────────────────────────────

/// Generator for arbitrary unicode-ish strings, biased toward chars that
/// commonly trip parsers.
fn arb_string() -> impl Strategy<Value = String> {
    prop::collection::vec(
        prop_oneof![
            // ASCII letters
            (b'A'..=b'z').prop_map(|c| c as char),
            // ASCII digits
            (b'0'..=b'9').prop_map(|c| c as char),
            // common punctuation that should usually be rejected
            Just(' '),
            Just('.'),
            Just('_'),
            Just('-'),
            Just('@'),
            Just('/'),
            Just('\n'),
            Just('\t'),
            // a sample of unicode (emoji + non-ASCII letter)
            Just('é'),
            Just('日'),
            Just('🦀'),
        ],
        0..80,
    )
    .prop_map(|chars| chars.into_iter().collect())
}

// ─── DisplayName ──────────────────────────────────────────────────────────────

proptest! {
    #[test]
    fn display_name_never_panics(s in arb_string()) {
        let _ = DisplayName::parse(&s);
    }

    /// If parse succeeds, re-parsing the result must succeed and produce the same value.
    #[test]
    fn display_name_idempotent(s in arb_string()) {
        if let Ok(n) = DisplayName::parse(&s) {
            let again = DisplayName::parse(n.as_str()).expect("idempotent");
            prop_assert_eq!(n.as_str(), again.as_str());
        }
    }

    /// Length errors carry the actual rejected length.
    #[test]
    fn display_name_length_error_carries_real_length(s in arb_string()) {
        if let Err(DomainError::DisplayNameLength { actual }) = DisplayName::parse(&s) {
            prop_assert_eq!(actual, s.trim().chars().count());
        }
    }

    /// Whitespace at the boundaries never affects acceptance — only the trimmed body matters.
    #[test]
    fn display_name_trim_invariant(prefix in r" {0,5}", s in arb_string(), suffix in r" {0,5}") {
        let raw = format!("{prefix}{s}{suffix}");
        prop_assert_eq!(
            DisplayName::parse(&raw).is_ok(),
            DisplayName::parse(s.trim()).is_ok()
        );
    }
}

// ─── Username ─────────────────────────────────────────────────────────────────

proptest! {
    #[test]
    fn username_never_panics(s in arb_string()) {
        let _ = Username::parse(&s);
    }

    #[test]
    fn username_accepts_ascii_letter_then_alnum_underscore(
        head in r"[A-Za-z]",
        tail in r"[A-Za-z0-9_]{2,31}",
    ) {
        let candidate = format!("{head}{tail}");
        prop_assert!(Username::parse(&candidate).is_ok(), "should accept: {:?}", candidate);
    }

    #[test]
    fn username_rejects_anything_starting_with_digit_or_punct(
        head in r"[0-9_\-.]",
        tail in r"[A-Za-z0-9_]{2,31}",
    ) {
        let candidate = format!("{head}{tail}");
        prop_assert!(Username::parse(&candidate).is_err(), "should reject: {:?}", candidate);
    }
}

// ─── RoomSlug ─────────────────────────────────────────────────────────────────

proptest! {
    #[test]
    fn room_slug_never_panics(s in arb_string()) {
        let _ = RoomSlug::parse(&s);
    }

    #[test]
    fn room_slug_accepts_lowercase_letter_then_lc_alnum_dash(
        head in r"[a-z]",
        tail in r"[a-z0-9\-]{1,39}",
    ) {
        let candidate = format!("{head}{tail}");
        prop_assert!(RoomSlug::parse(&candidate).is_ok(), "should accept: {:?}", candidate);
    }

    #[test]
    fn room_slug_rejects_uppercase_anywhere(
        head in r"[a-z]",
        upper in r"[A-Z]",
        tail in r"[a-z0-9\-]{0,38}",
    ) {
        let candidate = format!("{head}{upper}{tail}");
        prop_assert!(RoomSlug::parse(&candidate).is_err(), "should reject upper-mixed: {:?}", candidate);
    }
}

// ─── PostContent ──────────────────────────────────────────────────────────────

proptest! {
    #[test]
    fn post_content_never_panics(s in arb_string()) {
        let _ = PostContent::parse(&s);
    }

    /// An accepted body's char count is always within MAX_LEN.
    #[test]
    fn post_content_len_invariant(s in arb_string()) {
        if let Ok(p) = PostContent::parse(&s) {
            prop_assert!(p.len_chars() <= PostContent::MAX_LEN);
            prop_assert!(p.len_chars() >= 1);
        }
    }

    /// Trimming-then-parsing == parsing-then-trimming.
    #[test]
    fn post_content_trim_invariant(prefix in r"[ \t\n]{0,10}", body in arb_string()) {
        let raw = format!("{prefix}{body}");
        prop_assert_eq!(
            PostContent::parse(&raw).is_ok(),
            PostContent::parse(body.trim()).is_ok()
        );
    }

    /// Parser rejects exactly when trimmed length is 0 or > MAX_LEN.
    #[test]
    fn post_content_acceptance_matches_length_rule(s in arb_string()) {
        let len = s.trim().chars().count();
        let accepted = PostContent::parse(&s).is_ok();
        let should_accept = (1..=PostContent::MAX_LEN).contains(&len);
        prop_assert_eq!(
            accepted,
            should_accept,
            "parse({:?}) accepted={}, expected={} (trimmed len={})",
            s,
            accepted,
            should_accept,
            len
        );
    }
}

// ─── Typed IDs ────────────────────────────────────────────────────────────────

proptest! {
    /// Round-trip every typed id type through serde JSON.
    #[test]
    fn ids_serde_round_trip(
        u in any::<u128>(),
    ) {
        let uuid = uuid::Uuid::from_u128(u);

        let id = UserId::from(uuid);
        let s = serde_json::to_string(&id).unwrap();
        let back: UserId = serde_json::from_str(&s).unwrap();
        prop_assert_eq!(id, back);

        let id = ThreadId::from(uuid);
        let s = serde_json::to_string(&id).unwrap();
        let back: ThreadId = serde_json::from_str(&s).unwrap();
        prop_assert_eq!(id, back);

        let id = PostId::from(uuid);
        let s = serde_json::to_string(&id).unwrap();
        let back: PostId = serde_json::from_str(&s).unwrap();
        prop_assert_eq!(id, back);

        let id = RoomId::from(uuid);
        let s = serde_json::to_string(&id).unwrap();
        let back: RoomId = serde_json::from_str(&s).unwrap();
        prop_assert_eq!(id, back);

        let id = TokenId::from(uuid);
        let s = serde_json::to_string(&id).unwrap();
        let back: TokenId = serde_json::from_str(&s).unwrap();
        prop_assert_eq!(id, back);

        let id = NdaSignatureId::from(uuid);
        let s = serde_json::to_string(&id).unwrap();
        let back: NdaSignatureId = serde_json::from_str(&s).unwrap();
        prop_assert_eq!(id, back);
    }

    /// `Display` output must round-trip through `FromStr`.
    #[test]
    fn id_display_then_fromstr_round_trip(u in any::<u128>()) {
        use core::str::FromStr;
        let uuid = uuid::Uuid::from_u128(u);
        let id = UserId::from(uuid);
        let s = format!("{id}");
        let back = UserId::from_str(&s).unwrap();
        prop_assert_eq!(id, back);
    }
}
