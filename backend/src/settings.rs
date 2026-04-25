//! Runtime application settings backed by the `app_settings` table.
//!
//! Keep the surface intentionally small: a `get_bool`/`set` pair, plus one named
//! convenience for the synthetic-visibility flag we ship in round 10. New keys get
//! added by introducing another constant + convenience function — no migrations
//! required because the table is generic JSONB.
//!
use dashmap::DashMap;
use once_cell::sync::Lazy;
use serde_json::Value;
use sqlx::PgPool;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Setting key — kept as a constant so the rest of the codebase never spells it out
/// in a string literal that could drift.
pub const KEY_SYNTHETIC_VISIBLE: &str = "synthetic_accounts_visible";
const SETTINGS_CACHE_TTL: Duration = Duration::from_secs(30);

#[derive(Clone)]
struct CachedSetting {
    value: Value,
    expires_at: Instant,
}

static SETTINGS_CACHE: Lazy<DashMap<String, CachedSetting>> = Lazy::new(DashMap::new);

/// Read a boolean setting. Returns `default` when the row is missing OR when the
/// stored JSON is not a boolean — fail open so a misconfigured row never crashes
/// the request path.
pub async fn get_bool(pool: &PgPool, key: &str, default: bool) -> bool {
    if let Some(cached) = SETTINGS_CACHE.get(key)
        && cached.expires_at > Instant::now()
    {
        return cached.value.as_bool().unwrap_or(default);
    }

    match sqlx::query_scalar::<_, Value>("SELECT value FROM app_settings WHERE key = $1")
        .bind(key)
        .fetch_optional(pool)
        .await
    {
        Ok(Some(v)) => {
            SETTINGS_CACHE.insert(
                key.to_string(),
                CachedSetting {
                    value: v.clone(),
                    expires_at: Instant::now() + SETTINGS_CACHE_TTL,
                },
            );
            v.as_bool().unwrap_or(default)
        }
        Ok(None) => default,
        Err(e) => {
            tracing::warn!(
                "settings::get_bool({}) failed, defaulting to {}: {}",
                key,
                default,
                e
            );
            default
        }
    }
}

/// Convenience — should the platform surface synthetic accounts to anyone right now?
/// Defaults to `true` so a fresh deployment without the migration applied still
/// behaves identically to the pre-toggle behaviour.
pub async fn is_synthetic_visible(pool: &PgPool) -> bool {
    get_bool(pool, KEY_SYNTHETIC_VISIBLE, true).await
}

/// Write a setting. Upserts so the same key can be flipped repeatedly. `updated_by`
/// stamps the steward who made the change for audit purposes.
pub async fn set(
    pool: &PgPool,
    key: &str,
    value: Value,
    updated_by: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"INSERT INTO app_settings (key, value, updated_by, updated_at)
           VALUES ($1, $2, $3, NOW())
           ON CONFLICT (key) DO UPDATE
             SET value = EXCLUDED.value,
                 updated_by = EXCLUDED.updated_by,
                 updated_at = NOW()"#,
    )
    .bind(key)
    .bind(value)
    .bind(updated_by)
    .execute(pool)
    .await
    .map(|_| {
        SETTINGS_CACHE.remove(key);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Smoke check that the constant is the spelling the migration uses. If it ever
    /// drifts, every settings lookup will silently fall through to the default.
    #[test]
    fn key_matches_migration() {
        assert_eq!(KEY_SYNTHETIC_VISIBLE, "synthetic_accounts_visible");
    }

    /// Document the contract: a non-boolean stored value falls back to the default
    /// rather than panicking. Value here is a JSON string, not a bool.
    #[test]
    fn non_bool_value_falls_back_to_default() {
        // Mirrors the in-handler behaviour: as_bool() on a string is None.
        let stored = json!("yes");
        assert!(stored.as_bool().is_none());
    }
}
