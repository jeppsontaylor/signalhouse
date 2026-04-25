//! Password hashing, verification, and policy.
//!
//! Uses argon2id (the PHC current best-practice default). Parameters are the `argon2`
//! crate defaults — memory=19MiB, iters=2, parallelism=1 — tuned for ~10ms per hash
//! on commodity hardware. Tweak via env if you're on a much beefier or weaker host.
//!
//! Everything here is a pure function so we can unit-test without a DB.

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};

/// Minimum password length (inclusive). Chosen as the pragmatic floor that keeps
/// throwaway passwords out without punishing users with modest memory/typing habits.
pub const MIN_PASSWORD_LEN: usize = 8;

/// Maximum password length (inclusive). Caps argon2 input so an attacker can't DoS
/// the hash step with a 10MB string. Still way more than any human types.
pub const MAX_PASSWORD_LEN: usize = 128;

/// Reasons a password fails policy. The handler maps these to 400 responses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasswordPolicyError {
    TooShort,
    TooLong,
    OnlyWhitespace,
}

impl std::fmt::Display for PasswordPolicyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort => write!(f, "password must be at least {MIN_PASSWORD_LEN} characters"),
            Self::TooLong => write!(f, "password must be at most {MAX_PASSWORD_LEN} characters"),
            Self::OnlyWhitespace => write!(f, "password must not be only whitespace"),
        }
    }
}

/// Returns Ok if the password is acceptable. Deliberately does NOT enforce "must contain
/// a digit, uppercase letter" etc. — NIST SP 800-63B explicitly discourages those; length
/// + not-a-common-password is what matters in practice, and an invite-only network
///   gets most of the password-reuse protection for free.
pub fn meets_password_policy(password: &str) -> Result<(), PasswordPolicyError> {
    if password.trim().is_empty() {
        return Err(PasswordPolicyError::OnlyWhitespace);
    }
    if password.len() < MIN_PASSWORD_LEN {
        return Err(PasswordPolicyError::TooShort);
    }
    if password.len() > MAX_PASSWORD_LEN {
        return Err(PasswordPolicyError::TooLong);
    }
    Ok(())
}

/// Hash a plaintext password. Returns a PHC-formatted string safe to store in the DB.
pub fn hash_password(plaintext: &str) -> Result<String, argon2::password_hash::Error> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let hash = argon2.hash_password(plaintext.as_bytes(), &salt)?;
    Ok(hash.to_string())
}

/// Verify a plaintext password against a PHC-encoded hash. Returns `Ok(true)` on match,
/// `Ok(false)` on mismatch, `Err(_)` on a malformed hash string.
pub fn verify_password(
    plaintext: &str,
    phc_hash: &str,
) -> Result<bool, argon2::password_hash::Error> {
    let parsed = PasswordHash::new(phc_hash)?;
    Ok(Argon2::default()
        .verify_password(plaintext.as_bytes(), &parsed)
        .is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_roundtrip_succeeds_for_valid_password() {
        let h = hash_password("correct-horse-battery-staple").unwrap();
        assert!(verify_password("correct-horse-battery-staple", &h).unwrap());
    }

    #[test]
    fn verify_rejects_wrong_password() {
        let h = hash_password("actual-password").unwrap();
        assert!(!verify_password("wrong-password", &h).unwrap());
    }

    #[test]
    fn verify_rejects_close_but_wrong_password() {
        let h = hash_password("hunter2hunter2").unwrap();
        // Subtle case difference — must fail.
        assert!(!verify_password("Hunter2hunter2", &h).unwrap());
    }

    #[test]
    fn two_hashes_of_same_password_are_different() {
        // Salts are random; identical passwords must produce distinct PHC strings.
        let a = hash_password("same-password").unwrap();
        let b = hash_password("same-password").unwrap();
        assert_ne!(a, b);
        assert!(verify_password("same-password", &a).unwrap());
        assert!(verify_password("same-password", &b).unwrap());
    }

    #[test]
    fn verify_errors_on_malformed_hash() {
        assert!(verify_password("whatever", "not-a-phc-hash").is_err());
        assert!(verify_password("whatever", "").is_err());
    }

    #[test]
    fn policy_accepts_reasonable_password() {
        assert_eq!(meets_password_policy("password1234"), Ok(()));
        assert_eq!(
            meets_password_policy("The quick brown fox jumps over the lazy dog"),
            Ok(())
        );
    }

    #[test]
    fn policy_rejects_too_short() {
        assert_eq!(
            meets_password_policy("short"),
            Err(PasswordPolicyError::TooShort)
        );
        assert_eq!(
            meets_password_policy("7charss"),
            Err(PasswordPolicyError::TooShort)
        );
    }

    #[test]
    fn policy_rejects_too_long() {
        let long = "a".repeat(MAX_PASSWORD_LEN + 1);
        assert_eq!(
            meets_password_policy(&long),
            Err(PasswordPolicyError::TooLong)
        );
    }

    #[test]
    fn policy_rejects_whitespace_only() {
        assert_eq!(
            meets_password_policy(""),
            Err(PasswordPolicyError::OnlyWhitespace)
        );
        assert_eq!(
            meets_password_policy("        "),
            Err(PasswordPolicyError::OnlyWhitespace)
        );
    }

    #[test]
    fn policy_accepts_exactly_min_length() {
        assert_eq!(meets_password_policy("abcdefgh"), Ok(()));
    }

    #[test]
    fn policy_accepts_exactly_max_length() {
        let max = "a".repeat(MAX_PASSWORD_LEN);
        assert_eq!(meets_password_policy(&max), Ok(()));
    }
}
