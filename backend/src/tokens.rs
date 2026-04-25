//! API token primitives.
//!
//! Layout:
//!   * `mint_token()` — generates a fresh `shp_…` plaintext + its prefix + its hash.
//!     The plaintext is the only thing the user ever sees; we store the hash.
//!   * `hash_token()` — SHA-256, hex-encoded. Same algorithm used at mint and at lookup.
//!   * `Scope` — the three scopes we issue: read / write / admin.
//!
//! All functions here are pure; the DB-touching layer lives in `handlers/tokens.rs`.

use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::str::FromStr;

/// Token prefix used so anyone scanning logs/headers immediately knows it's an API token.
/// Mirrors `gh_…` / `sk_…` from GitHub and Stripe.
pub const TOKEN_PREFIX: &str = "shp_";

/// Number of random bytes in the body of a token. 32 bytes -> 256 bits of entropy ->
/// ~43 base64url chars. Total token length: 4 (`shp_`) + 43 = ~47 chars.
const TOKEN_RANDOM_BYTES: usize = 32;

/// A freshly minted token, ready to hand back to the user once.
pub struct MintedToken {
    /// Full plaintext: `shp_<43 chars>`. Show once and forget.
    pub plaintext: String,
    /// The first ~12 chars of the plaintext, fine to store and show in the UI later.
    pub prefix: String,
    /// SHA-256 of the plaintext, hex-encoded. This is what we store in `api_tokens.token_hash`.
    pub hash: String,
}

/// Generate a fresh token. Uses a cryptographically secure RNG.
pub fn mint_token() -> MintedToken {
    let mut bytes = [0u8; TOKEN_RANDOM_BYTES];
    rand::thread_rng().fill_bytes(&mut bytes);
    // base64url without padding so the token is URL/header safe.
    let body = url_safe_base64(&bytes);
    let plaintext = format!("{TOKEN_PREFIX}{body}");
    let prefix = plaintext.chars().take(12).collect();
    let hash = hash_token(&plaintext);
    MintedToken {
        plaintext,
        prefix,
        hash,
    }
}

/// Hash a plaintext token. Constant work, returns 64 hex chars.
pub fn hash_token(plaintext: &str) -> String {
    let digest = Sha256::digest(plaintext.as_bytes());
    hex::encode(digest)
}

/// Strip the `shp_` prefix and return whether the value looks like one of our tokens.
/// We keep the prefix in the hash so a leaked third-party token with the same body
/// can't accidentally collide.
pub fn looks_like_api_token(value: &str) -> bool {
    value.starts_with(TOKEN_PREFIX) && value.len() > TOKEN_PREFIX.len() + 20
}

/// Permissions a token can carry. `admin` is steward-only; everything else is open
/// to all authenticated users.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Read,
    Write,
    Admin,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Read => "read",
            Scope::Write => "write",
            Scope::Admin => "admin",
        }
    }
}

impl FromStr for Scope {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "read" => Ok(Scope::Read),
            "write" => Ok(Scope::Write),
            "admin" => Ok(Scope::Admin),
            _ => Err(()),
        }
    }
}

/// Parse a list of scope strings (as stored in `api_tokens.scopes`) into typed scopes.
/// Unknown strings are silently dropped — they're a sign of an old client / future schema.
pub fn parse_scopes(raw: &[String]) -> Vec<Scope> {
    raw.iter().filter_map(|s| s.parse().ok()).collect()
}

/// Does this scope set satisfy the requirement? `Admin` implies write+read; `Write` implies read.
pub fn satisfies(have: &[Scope], need: Scope) -> bool {
    have.iter().any(|s| match (*s, need) {
        // Exact match always counts.
        (a, b) if a == b => true,
        // Admin can do anything.
        (Scope::Admin, _) => true,
        // Write implies read.
        (Scope::Write, Scope::Read) => true,
        _ => false,
    })
}

/// URL-safe base64 without padding. We hand-roll a tiny version to avoid pulling
/// the entire `base64` crate just for one encode call.
fn url_safe_base64(input: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;

        out.push(ALPHABET[(b0 >> 2) & 0x3f] as char);
        out.push(ALPHABET[((b0 << 4) | (b1 >> 4)) & 0x3f] as char);
        if chunk.len() >= 2 {
            out.push(ALPHABET[((b1 << 2) | (b2 >> 6)) & 0x3f] as char);
        }
        if chunk.len() >= 3 {
            out.push(ALPHABET[b2 & 0x3f] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mint_token_returns_consistent_prefix_and_hash() {
        let mt = mint_token();
        assert!(mt.plaintext.starts_with(TOKEN_PREFIX));
        assert!(mt.plaintext.len() > 40, "minted token suspiciously short");
        assert_eq!(mt.prefix, mt.plaintext.chars().take(12).collect::<String>());
        assert_eq!(mt.hash, hash_token(&mt.plaintext));
        assert_eq!(mt.hash.len(), 64, "sha-256 hex must be 64 chars");
    }

    #[test]
    fn mint_token_is_random() {
        let a = mint_token();
        let b = mint_token();
        assert_ne!(a.plaintext, b.plaintext, "tokens must differ");
        assert_ne!(a.hash, b.hash);
    }

    #[test]
    fn hash_token_is_deterministic() {
        let h1 = hash_token("shp_some_known_value");
        let h2 = hash_token("shp_some_known_value");
        assert_eq!(h1, h2);
    }

    #[test]
    fn looks_like_api_token_filters_correctly() {
        assert!(looks_like_api_token("shp_aaaaaaaaaaaaaaaaaaaaaaa"));
        assert!(!looks_like_api_token("eyJhbGciOiJIUzI1NiJ9.foo.bar")); // JWT
        assert!(!looks_like_api_token("shp_short"));
        assert!(!looks_like_api_token(""));
    }

    #[test]
    fn scope_parsing_round_trip() {
        for s in [Scope::Read, Scope::Write, Scope::Admin] {
            assert_eq!(s.as_str().parse::<Scope>(), Ok(s));
        }
        assert!("garbage".parse::<Scope>().is_err());
    }

    #[test]
    fn parse_scopes_drops_unknown() {
        let raw = vec!["read".into(), "write".into(), "yolo".into()];
        let parsed = parse_scopes(&raw);
        assert_eq!(parsed, vec![Scope::Read, Scope::Write]);
    }

    #[test]
    fn satisfies_handles_implications() {
        // exact match
        assert!(satisfies(&[Scope::Read], Scope::Read));
        assert!(satisfies(&[Scope::Write], Scope::Write));
        assert!(satisfies(&[Scope::Admin], Scope::Admin));

        // write implies read
        assert!(satisfies(&[Scope::Write], Scope::Read));

        // admin implies write and read
        assert!(satisfies(&[Scope::Admin], Scope::Write));
        assert!(satisfies(&[Scope::Admin], Scope::Read));

        // read does NOT imply write
        assert!(!satisfies(&[Scope::Read], Scope::Write));
        assert!(!satisfies(&[Scope::Read], Scope::Admin));
        assert!(!satisfies(&[Scope::Write], Scope::Admin));

        // empty set fails everything
        assert!(!satisfies(&[], Scope::Read));
    }

    #[test]
    fn base64url_matches_known_vectors() {
        // Round-trip via the serde format to make sure we're alphabet-compatible
        // with anything else that consumes url-safe base64 (no '+' / '/').
        let s = url_safe_base64(b"hello world!");
        // Known: "hello world!" -> "aGVsbG8gd29ybGQh" in standard, same alphabet here.
        assert_eq!(s, "aGVsbG8gd29ybGQh");
        assert!(!s.contains('+'));
        assert!(!s.contains('/'));
    }
}
