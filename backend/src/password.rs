//! Password hashing, verification, and policy.
//!
//! ## Algorithm
//!
//! argon2id (PHC current best practice). Default parameters from the `argon2`
//! crate align with OWASP 2024: `m=19MiB`, `t=2`, `p=1` — about 10ms per hash
//! on commodity hardware. Bumping `m` is the strongest single lever if your
//! host has more RAM headroom.
//!
//! ## Pepper
//!
//! Beyond per-row salts (which prevent rainbow-table reuse across rows), we
//! HMAC the password with a process-wide `PASSWORD_PEPPER` env var BEFORE
//! sending it to argon2id. The pepper is stored OUTSIDE the database (env
//! var), so an attacker who steals only the database can't crack passwords
//! at all — they're missing the secret needed to re-derive the HMAC input.
//!
//! Format prefix (so we can evolve cleanly):
//!
//!   * `v2$$<phc>` — peppered (HMAC then argon2id).
//!   * `<phc>` (no prefix) — legacy, pre-pepper. Verified directly. On a
//!     successful login we transparently rehash to v2 — `verify_password`
//!     returns [`VerifyOutcome::OkNeedsRehash`] so the caller knows.
//!
//! ## Policy
//!
//! Length only — NIST SP 800-63B explicitly discourages "must contain a
//! digit, uppercase letter" rules. Length + invite-gating gets us most of
//! the password-reuse defense for free.
//!
//! ## Pepper rollover
//!
//! Rotating `PASSWORD_PEPPER` invalidates every existing hash. If you must
//! rotate, plan a forced password reset for every user. We do not support
//! overlapping (old + new) peppers in this MVP.

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub const MIN_PASSWORD_LEN: usize = 8;
pub const MAX_PASSWORD_LEN: usize = 128;

/// Format prefix for the peppered version. Stored on every new hash.
const V2_PREFIX: &str = "v2$$";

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

/// Resolve the pepper from the environment. In release builds `PASSWORD_PEPPER`
/// MUST be set or the call panics — silent fallback would let an operator ship
/// an unpeppered prod by accident. In debug builds (tests, local dev) we fall
/// back to a fixed dev value with a warn log.
fn pepper() -> Vec<u8> {
    match std::env::var("PASSWORD_PEPPER") {
        Ok(s) if s.len() >= 32 => s.into_bytes(),
        Ok(_) => {
            if cfg!(debug_assertions) {
                tracing::warn!(
                    "PASSWORD_PEPPER is shorter than 32 bytes — only acceptable in development"
                );
                b"dev-pepper-do-not-use-in-production-32b!".to_vec()
            } else {
                panic!("PASSWORD_PEPPER must be at least 32 bytes in release builds");
            }
        }
        Err(_) => {
            if cfg!(debug_assertions) {
                b"dev-pepper-do-not-use-in-production-32b!".to_vec()
            } else {
                panic!("PASSWORD_PEPPER must be set in release builds");
            }
        }
    }
}

/// HMAC the plaintext with the pepper. The output (32 bytes) is what we feed
/// to argon2id — never the raw user password.
fn pepper_input(plaintext: &str, pepper: &[u8]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(pepper).expect("HMAC key length is unrestricted");
    mac.update(plaintext.as_bytes());
    let bytes = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    out
}

/// Hash a plaintext password using the current (v2 / peppered) format.
/// Always returns the `v2$$` prefix.
pub fn hash_password(plaintext: &str) -> Result<String, argon2::password_hash::Error> {
    let pep = pepper();
    let input = pepper_input(plaintext, &pep);
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let phc = argon2.hash_password(&input, &salt)?.to_string();
    Ok(format!("{V2_PREFIX}{phc}"))
}

/// What the verify step found. Used by login to know whether to transparently
/// upgrade a legacy hash to the current format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyOutcome {
    /// Password matched and the stored hash is current.
    Ok,
    /// Password matched but the stored hash is legacy (pre-pepper). The caller
    /// SHOULD call `hash_password` and update the DB row.
    OkNeedsRehash,
    /// Password did not match.
    Mismatch,
}

/// Verify a plaintext password against a stored hash. Handles both the v2
/// (peppered) and legacy formats.
///
/// Returns `Err` only on a malformed hash string. Mismatched passwords return
/// `Ok(VerifyOutcome::Mismatch)` so callers can branch on outcome rather than
/// having to distinguish error variants.
pub fn verify_password(
    plaintext: &str,
    stored: &str,
) -> Result<VerifyOutcome, argon2::password_hash::Error> {
    if let Some(phc) = stored.strip_prefix(V2_PREFIX) {
        let pep = pepper();
        let input = pepper_input(plaintext, &pep);
        let parsed = PasswordHash::new(phc)?;
        let ok = Argon2::default().verify_password(&input, &parsed).is_ok();
        Ok(if ok {
            VerifyOutcome::Ok
        } else {
            VerifyOutcome::Mismatch
        })
    } else {
        let parsed = PasswordHash::new(stored)?;
        let ok = Argon2::default()
            .verify_password(plaintext.as_bytes(), &parsed)
            .is_ok();
        Ok(if ok {
            VerifyOutcome::OkNeedsRehash
        } else {
            VerifyOutcome::Mismatch
        })
    }
}

#[cfg(test)]
#[allow(unsafe_code)] // env-var mutation in tests is gated behind ENV_LOCK
mod tests {
    use super::*;
    use std::sync::Mutex;

    // PASSWORD_PEPPER is process-global; tests that touch it serialize through
    // ENV_LOCK so cargo test's parallel scheduler can't race readers vs writers.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn with_pepper<R>(value: Option<&str>, f: impl FnOnce() -> R) -> R {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        match value {
            Some(v) => unsafe { std::env::set_var("PASSWORD_PEPPER", v) },
            None => unsafe { std::env::remove_var("PASSWORD_PEPPER") },
        }
        let out = f();
        unsafe { std::env::remove_var("PASSWORD_PEPPER") };
        out
    }

    // Helper peppers — must be ≥ 32 bytes or the pepper() function silently
    // falls back to the dev default and these tests exercise the wrong path.
    const PEPPER_A: &str = "pepper-A-aaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const PEPPER_B: &str = "pepper-B-bbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const PEPPER_GENERIC: &str = "test-pepper-32-bytes-or-more-of-pepper";

    #[test]
    fn v2_hash_roundtrip_with_pepper() {
        with_pepper(Some(PEPPER_GENERIC), || {
            let h = hash_password("correct-horse-battery-staple").unwrap();
            assert!(h.starts_with("v2$$"));
            assert_eq!(
                verify_password("correct-horse-battery-staple", &h).unwrap(),
                VerifyOutcome::Ok,
            );
        });
    }

    #[test]
    fn v2_verify_rejects_wrong_password() {
        with_pepper(Some(PEPPER_GENERIC), || {
            let h = hash_password("actual-password").unwrap();
            assert_eq!(
                verify_password("wrong-password", &h).unwrap(),
                VerifyOutcome::Mismatch,
            );
        });
    }

    #[test]
    fn changing_pepper_invalidates_hash() {
        let h = with_pepper(Some(PEPPER_A), || hash_password("hunter2hunter2").unwrap());
        with_pepper(Some(PEPPER_B), || {
            assert_eq!(
                verify_password("hunter2hunter2", &h).unwrap(),
                VerifyOutcome::Mismatch,
            );
        });
    }

    #[test]
    fn legacy_format_verify_signals_needs_rehash() {
        // Hand-construct a legacy hash by going around hash_password.
        let salt = SaltString::generate(&mut OsRng);
        let legacy_phc = Argon2::default()
            .hash_password(b"legacy-password", &salt)
            .unwrap()
            .to_string();
        with_pepper(Some(PEPPER_GENERIC), || {
            assert_eq!(
                verify_password("legacy-password", &legacy_phc).unwrap(),
                VerifyOutcome::OkNeedsRehash,
            );
            assert_eq!(
                verify_password("wrong-password", &legacy_phc).unwrap(),
                VerifyOutcome::Mismatch,
            );
        });
    }

    #[test]
    fn two_hashes_of_same_password_are_different() {
        with_pepper(Some(PEPPER_GENERIC), || {
            let a = hash_password("same-password").unwrap();
            let b = hash_password("same-password").unwrap();
            assert_ne!(a, b);
            assert_eq!(
                verify_password("same-password", &a).unwrap(),
                VerifyOutcome::Ok,
            );
            assert_eq!(
                verify_password("same-password", &b).unwrap(),
                VerifyOutcome::Ok,
            );
        });
    }

    #[test]
    fn verify_errors_on_malformed_hash() {
        with_pepper(Some(PEPPER_GENERIC), || {
            assert!(verify_password("whatever", "not-a-phc-hash").is_err());
            assert!(verify_password("whatever", "").is_err());
        });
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
