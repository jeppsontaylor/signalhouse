//! [`DomainError`] — validation failures from the value-object constructors.
//!
//! These errors are **not** HTTP errors. They describe what went wrong in
//! domain terms; the HTTP boundary maps them to `ApiError::Validation` (or a
//! more specific variant) at the API edge.
//!
//! Stable error codes (the strings returned by [`DomainError::code`]) are
//! part of the public API. Don't rename them — clients pattern-match.

use core::fmt;

/// Domain-level validation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    /// `DisplayName` length out of bounds. Carries the actual char count
    /// (note: char count, not byte length).
    DisplayNameLength {
        /// The length that was rejected.
        actual: usize,
    },
    /// `DisplayName` contained a disallowed character.
    DisplayNameChars,

    /// `Username` length out of bounds.
    UsernameLength {
        /// The length that was rejected.
        actual: usize,
    },
    /// `Username` contained a disallowed character.
    UsernameChars,
    /// `Username` did not start with a letter.
    UsernameStartChar,

    /// `RoomSlug` length out of bounds.
    RoomSlugLength {
        /// The length that was rejected.
        actual: usize,
    },
    /// `RoomSlug` contained a disallowed character.
    RoomSlugChars,
    /// `RoomSlug` did not start with a lowercase letter.
    RoomSlugStartChar,

    /// `PostContent` was empty (after trimming).
    PostContentEmpty,
    /// `PostContent` exceeded the max length. Carries the actual length.
    PostContentTooLong {
        /// The length that was rejected.
        actual: usize,
    },
}

impl DomainError {
    /// Stable, machine-readable code. Pattern-match on this from the API
    /// layer and from clients. Never rename a code.
    pub fn code(&self) -> &'static str {
        match self {
            DomainError::DisplayNameLength { .. } => "validation.display_name_length",
            DomainError::DisplayNameChars => "validation.display_name_chars",
            DomainError::UsernameLength { .. } => "validation.username_length",
            DomainError::UsernameChars => "validation.username_chars",
            DomainError::UsernameStartChar => "validation.username_start_char",
            DomainError::RoomSlugLength { .. } => "validation.room_slug_length",
            DomainError::RoomSlugChars => "validation.room_slug_chars",
            DomainError::RoomSlugStartChar => "validation.room_slug_start_char",
            DomainError::PostContentEmpty => "validation.post_content_empty",
            DomainError::PostContentTooLong { .. } => "validation.post_content_too_long",
        }
    }
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DomainError::DisplayNameLength { actual } => {
                write!(f, "display_name must be 2..=40 characters (got {actual})")
            }
            DomainError::DisplayNameChars => {
                f.write_str("display_name may only contain letters, digits, space, '_', '-', '.'")
            }
            DomainError::UsernameLength { actual } => {
                write!(f, "username must be 3..=32 characters (got {actual})")
            }
            DomainError::UsernameChars => {
                f.write_str("username may only contain letters, digits, and '_'")
            }
            DomainError::UsernameStartChar => f.write_str("username must start with a letter"),
            DomainError::RoomSlugLength { actual } => {
                write!(f, "room slug must be 2..=40 characters (got {actual})")
            }
            DomainError::RoomSlugChars => {
                f.write_str("room slug may only contain lowercase letters, digits, and '-'")
            }
            DomainError::RoomSlugStartChar => {
                f.write_str("room slug must start with a lowercase letter")
            }
            DomainError::PostContentEmpty => f.write_str("post content is empty"),
            DomainError::PostContentTooLong { actual } => {
                write!(f, "post content exceeds 10_000 chars (got {actual})")
            }
        }
    }
}

impl std::error::Error for DomainError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        // This test exists to make code renames LOUD — if you change a code
        // string, this assertion fails in addition to public-api lockdown.
        assert_eq!(
            DomainError::DisplayNameLength { actual: 1 }.code(),
            "validation.display_name_length"
        );
        assert_eq!(
            DomainError::DisplayNameChars.code(),
            "validation.display_name_chars"
        );
        assert_eq!(
            DomainError::UsernameLength { actual: 0 }.code(),
            "validation.username_length"
        );
        assert_eq!(
            DomainError::UsernameChars.code(),
            "validation.username_chars"
        );
        assert_eq!(
            DomainError::UsernameStartChar.code(),
            "validation.username_start_char"
        );
        assert_eq!(
            DomainError::RoomSlugLength { actual: 0 }.code(),
            "validation.room_slug_length"
        );
        assert_eq!(
            DomainError::RoomSlugChars.code(),
            "validation.room_slug_chars"
        );
        assert_eq!(
            DomainError::RoomSlugStartChar.code(),
            "validation.room_slug_start_char"
        );
        assert_eq!(
            DomainError::PostContentEmpty.code(),
            "validation.post_content_empty"
        );
        assert_eq!(
            DomainError::PostContentTooLong { actual: 0 }.code(),
            "validation.post_content_too_long"
        );
    }

    #[test]
    fn display_includes_actual_length() {
        let s = format!("{}", DomainError::DisplayNameLength { actual: 1 });
        assert!(s.contains("got 1"));
    }
}
