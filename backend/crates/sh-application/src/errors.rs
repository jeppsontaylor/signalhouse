//! Application-layer error type.
//!
//! Sits between [`sh_domain::DomainError`] (validation failures) and the
//! API layer's `ApiError`. Handlers that adopt port traits convert
//! `Result<_, AppError>` into HTTP responses at the boundary.

use core::fmt;
use sh_domain::DomainError;

/// Errors that use cases can return.
///
/// Stable `code()` strings are part of the public API. Don't rename them
/// without coordinating with `@api-lead` (see `agent/owner-map.json`).
#[derive(Debug)]
pub enum AppError {
    /// A `sh-domain` value-object constructor rejected input.
    Domain(DomainError),
    /// The requested resource doesn't exist (the use case decides what
    /// "doesn't exist" means; the adapter just reports absence).
    NotFound,
    /// The requested action would create a duplicate of something unique
    /// (e.g. a username collision).
    Conflict,
    /// The caller doesn't have permission to perform this action.
    Forbidden,
    /// A repository / adapter call failed for an unexpected reason. The
    /// inner `String` is for logs only and should not reach end users.
    Repo(String),
}

impl AppError {
    /// Stable, machine-readable code. Mirrors `sh_domain::DomainError::code`
    /// for `Domain` variants; uses `app.*` namespace for the others.
    pub fn code(&self) -> String {
        match self {
            AppError::Domain(e) => e.code().to_string(),
            AppError::NotFound => "app.not_found".to_string(),
            AppError::Conflict => "app.conflict".to_string(),
            AppError::Forbidden => "app.forbidden".to_string(),
            AppError::Repo(_) => "app.repo_error".to_string(),
        }
    }
}

impl From<DomainError> for AppError {
    fn from(e: DomainError) -> Self {
        AppError::Domain(e)
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Domain(e) => write!(f, "{e}"),
            AppError::NotFound => f.write_str("not found"),
            AppError::Conflict => f.write_str("conflict"),
            AppError::Forbidden => f.write_str("forbidden"),
            AppError::Repo(m) => write!(f, "repo error: {m}"),
        }
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        assert_eq!(AppError::NotFound.code(), "app.not_found");
        assert_eq!(AppError::Conflict.code(), "app.conflict");
        assert_eq!(AppError::Forbidden.code(), "app.forbidden");
        assert_eq!(AppError::Repo("x".into()).code(), "app.repo_error");
    }

    #[test]
    fn domain_errors_propagate_their_codes() {
        let e: AppError = DomainError::DisplayNameChars.into();
        assert_eq!(e.code(), "validation.display_name_chars");
    }
}
