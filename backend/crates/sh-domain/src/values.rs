//! Validated value objects.
//!
//! Each type here has a `parse(&str) -> Result<Self, DomainError>`
//! constructor that enforces invariants. Once you hold a `DisplayName`, you
//! know it satisfies the rules — there's no path to construct an invalid
//! one (the inner `String` is private). This is the type-system half of
//! "make illegal states unrepresentable".
//!
//! Wire format: every value object is `#[serde(transparent)]` so JSON
//! payloads see a plain string. Deserialisation runs the validator — if you
//! receive a `DisplayName` over the wire, it's valid by construction.
//!
//! ## Validation rules (current)
//!
//! | Type | Length | Allowed chars | Other |
//! |------|--------|---------------|-------|
//! | DisplayName | 2..=40 chars | letters, digits, space, `_`, `-`, `.` | trimmed |
//! | Username    | 3..=32 chars | letters, digits, `_`                   | starts with a letter |
//! | RoomSlug    | 2..=40 chars | lowercase letters, digits, `-`         | starts with a lowercase letter |
//! | PostContent | 1..=10_000 chars | any | trimmed |
//!
//! Changing any rule is a public-API change and breaks existing data:
//! coordinate with `@db-lead` and `@api-lead` (see `agent/owner-map.json`).

use crate::error::DomainError;
use serde::{Deserialize, Deserializer, Serialize};

// ─── helpers ──────────────────────────────────────────────────────────────────

/// Generic validating Deserialize: expect a JSON string, run the parser.
fn de_via_parse<'de, D, T, F>(d: D, parse: F) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    F: FnOnce(&str) -> Result<T, DomainError>,
{
    let s = String::deserialize(d)?;
    parse(&s).map_err(serde::de::Error::custom)
}

// ─── DisplayName ──────────────────────────────────────────────────────────────

/// Human-readable display label. Trimmed, 2..=40 chars, alphanumeric +
/// space / `_` / `-` / `.`. See module docs for the full table.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct DisplayName(String);

impl DisplayName {
    /// Validate and construct.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let trimmed = raw.trim();
        let len = trimmed.chars().count();
        if !(2..=40).contains(&len) {
            return Err(DomainError::DisplayNameLength { actual: len });
        }
        if !trimmed.chars().all(is_display_name_char) {
            return Err(DomainError::DisplayNameChars);
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Borrow the inner string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consume into the inner string.
    pub fn into_string(self) -> String {
        self.0
    }
}

impl<'de> Deserialize<'de> for DisplayName {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        de_via_parse(d, Self::parse)
    }
}

fn is_display_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.')
}

// ─── Username ─────────────────────────────────────────────────────────────────

/// Login handle. 3..=32 chars, ASCII alphanumeric + `_`, must start with a
/// letter. Stored case-insensitively at the DB layer (see
/// `migrations/0008_password_auth.sql`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct Username(String);

impl Username {
    /// Validate and construct.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let trimmed = raw.trim();
        let len = trimmed.chars().count();
        if !(3..=32).contains(&len) {
            return Err(DomainError::UsernameLength { actual: len });
        }
        let mut chars = trimmed.chars();
        let first = chars
            .next()
            .ok_or(DomainError::UsernameLength { actual: 0 })?;
        if !first.is_ascii_alphabetic() {
            return Err(DomainError::UsernameStartChar);
        }
        if !trimmed.chars().all(is_username_char) {
            return Err(DomainError::UsernameChars);
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Borrow the inner string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consume into the inner string.
    pub fn into_string(self) -> String {
        self.0
    }
}

impl<'de> Deserialize<'de> for Username {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        de_via_parse(d, Self::parse)
    }
}

fn is_username_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

// ─── RoomSlug ─────────────────────────────────────────────────────────────────

/// URL-safe room identifier. 2..=40 chars, lowercase ASCII letters, digits,
/// and `-`. Must start with a lowercase letter (so URLs don't begin with
/// digits or hyphens, which read poorly).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct RoomSlug(String);

impl RoomSlug {
    /// Validate and construct.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let trimmed = raw.trim();
        let len = trimmed.chars().count();
        if !(2..=40).contains(&len) {
            return Err(DomainError::RoomSlugLength { actual: len });
        }
        let first = trimmed
            .chars()
            .next()
            .ok_or(DomainError::RoomSlugLength { actual: 0 })?;
        if !first.is_ascii_lowercase() {
            return Err(DomainError::RoomSlugStartChar);
        }
        if !trimmed.chars().all(is_room_slug_char) {
            return Err(DomainError::RoomSlugChars);
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Borrow the inner string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consume into the inner string.
    pub fn into_string(self) -> String {
        self.0
    }
}

impl<'de> Deserialize<'de> for RoomSlug {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        de_via_parse(d, Self::parse)
    }
}

fn is_room_slug_char(c: char) -> bool {
    matches!(c, 'a'..='z' | '0'..='9' | '-')
}

// ─── PostContent ──────────────────────────────────────────────────────────────

/// Markdown body for a post. Trimmed, 1..=10_000 chars (char count, not
/// bytes). No content sniffing — Markdown is rendered client-side.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct PostContent(String);

impl PostContent {
    /// Maximum length in characters.
    pub const MAX_LEN: usize = 10_000;

    /// Validate and construct.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(DomainError::PostContentEmpty);
        }
        let len = trimmed.chars().count();
        if len > Self::MAX_LEN {
            return Err(DomainError::PostContentTooLong { actual: len });
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Borrow the inner string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consume into the inner string.
    pub fn into_string(self) -> String {
        self.0
    }

    /// Character count (not byte length).
    pub fn len_chars(&self) -> usize {
        self.0.chars().count()
    }
}

impl<'de> Deserialize<'de> for PostContent {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        de_via_parse(d, Self::parse)
    }
}

// ─── tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── DisplayName ──
    #[test]
    fn display_name_accepts_typical_values() {
        for ok in ["Alice", "Bob_42", "Dr. Strange", "JeAn-luc"] {
            assert!(DisplayName::parse(ok).is_ok(), "should accept: {ok}");
        }
    }
    #[test]
    fn display_name_trims_then_validates() {
        let n = DisplayName::parse("   Alice   ").unwrap();
        assert_eq!(n.as_str(), "Alice");
    }
    #[test]
    fn display_name_rejects_too_short() {
        assert_eq!(
            DisplayName::parse("a"),
            Err(DomainError::DisplayNameLength { actual: 1 })
        );
        assert_eq!(
            DisplayName::parse("   "),
            Err(DomainError::DisplayNameLength { actual: 0 })
        );
    }
    #[test]
    fn display_name_rejects_too_long() {
        let long = "x".repeat(41);
        assert_eq!(
            DisplayName::parse(&long),
            Err(DomainError::DisplayNameLength { actual: 41 })
        );
    }
    #[test]
    fn display_name_rejects_bad_chars() {
        for bad in ["a@b", "a/b", "a\nb", "<b>", "a\tb"] {
            assert_eq!(
                DisplayName::parse(bad),
                Err(DomainError::DisplayNameChars),
                "should reject: {bad:?}"
            );
        }
    }

    // ── Username ──
    #[test]
    fn username_basic_ok() {
        for ok in ["alice", "bob_42", "Cara", "z9_z"] {
            assert!(Username::parse(ok).is_ok(), "should accept: {ok}");
        }
    }
    #[test]
    fn username_must_start_with_letter() {
        assert_eq!(
            Username::parse("9alice"),
            Err(DomainError::UsernameStartChar)
        );
        assert_eq!(
            Username::parse("_alice"),
            Err(DomainError::UsernameStartChar)
        );
    }
    #[test]
    fn username_length_bounds() {
        assert_eq!(
            Username::parse("ab"),
            Err(DomainError::UsernameLength { actual: 2 })
        );
        let long = "a".repeat(33);
        assert_eq!(
            Username::parse(&long),
            Err(DomainError::UsernameLength { actual: 33 })
        );
    }
    #[test]
    fn username_rejects_bad_chars() {
        for bad in ["alice-bob", "alice.bob", "alice bob", "a@b"] {
            assert_eq!(
                Username::parse(bad),
                Err(DomainError::UsernameChars),
                "should reject: {bad:?}"
            );
        }
    }

    // ── RoomSlug ──
    #[test]
    fn room_slug_basic_ok() {
        for ok in ["commons", "ai-research", "z2", "founders-2026"] {
            assert!(RoomSlug::parse(ok).is_ok(), "should accept: {ok}");
        }
    }
    #[test]
    fn room_slug_must_start_with_lowercase_letter() {
        assert_eq!(
            RoomSlug::parse("9commons"),
            Err(DomainError::RoomSlugStartChar)
        );
        assert_eq!(
            RoomSlug::parse("-commons"),
            Err(DomainError::RoomSlugStartChar)
        );
        assert_eq!(
            RoomSlug::parse("Commons"),
            Err(DomainError::RoomSlugStartChar)
        );
    }
    #[test]
    fn room_slug_rejects_uppercase_in_body() {
        // first char passes (lowercase), but body uppercase fails on chars.
        assert_eq!(RoomSlug::parse("aB"), Err(DomainError::RoomSlugChars));
    }
    #[test]
    fn room_slug_rejects_disallowed_punctuation() {
        for bad in ["my_room", "my.room", "my room"] {
            assert_eq!(
                RoomSlug::parse(bad),
                Err(DomainError::RoomSlugChars),
                "should reject: {bad:?}"
            );
        }
    }

    // ── PostContent ──
    #[test]
    fn post_content_basic_ok() {
        let p = PostContent::parse("Hello").unwrap();
        assert_eq!(p.as_str(), "Hello");
        assert_eq!(p.len_chars(), 5);
    }
    #[test]
    fn post_content_trims() {
        let p = PostContent::parse("  hi  ").unwrap();
        assert_eq!(p.as_str(), "hi");
    }
    #[test]
    fn post_content_rejects_empty() {
        assert_eq!(PostContent::parse(""), Err(DomainError::PostContentEmpty));
        assert_eq!(
            PostContent::parse("   \n\t   "),
            Err(DomainError::PostContentEmpty)
        );
    }
    #[test]
    fn post_content_rejects_overflow() {
        let too_long = "x".repeat(PostContent::MAX_LEN + 1);
        assert_eq!(
            PostContent::parse(&too_long),
            Err(DomainError::PostContentTooLong {
                actual: PostContent::MAX_LEN + 1
            })
        );
    }
    #[test]
    fn post_content_at_boundary_ok() {
        let exact = "x".repeat(PostContent::MAX_LEN);
        assert!(PostContent::parse(&exact).is_ok());
    }

    // ── Serde round-trip via parse() ──
    #[test]
    fn serde_round_trip_validates() {
        let n: DisplayName = serde_json::from_str("\"Alice\"").unwrap();
        assert_eq!(n.as_str(), "Alice");

        let bad: Result<DisplayName, _> = serde_json::from_str("\"a\"");
        assert!(bad.is_err(), "deserialize should run the validator");
    }
    #[test]
    fn serde_username_round_trip() {
        let u: Username = serde_json::from_str("\"alice_42\"").unwrap();
        assert_eq!(u.as_str(), "alice_42");
        let bad: Result<Username, _> = serde_json::from_str("\"9alice\"");
        assert!(bad.is_err());
    }
}
