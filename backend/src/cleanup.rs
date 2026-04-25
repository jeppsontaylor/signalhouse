//! Background cleanup task.
//!
//! Spawned at startup; runs forever on a fixed interval. Two responsibilities:
//!
//!   1. Hard-delete tokens that are revoked or expired AND past the configurable grace
//!      window (default 30 days). Stale already-failing tokens are cosmetic, but they
//!      bloat the table and slow scan-based admin queries.
//!
//!   2. Hard-delete `api_token_usage` rows older than the same grace window.
//!
//! Disable via `CLEANUP_ENABLED=0`. Tune via `CLEANUP_INTERVAL_MINUTES` (default 60)
//! and `CLEANUP_GRACE_DAYS` (default 30).
//!
//! Failures are logged but never abort the loop — we'd rather skip a sweep than crash
//! the server.

use sqlx::PgPool;
use std::time::Duration;

/// Compute how often the loop should fire, from env. Returns `None` when explicitly disabled.
pub fn interval_from_env() -> Option<Duration> {
    let enabled = std::env::var("CLEANUP_ENABLED").unwrap_or_else(|_| "1".to_string());
    if enabled == "0" || enabled.eq_ignore_ascii_case("false") {
        return None;
    }
    let minutes = std::env::var("CLEANUP_INTERVAL_MINUTES")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&m| m > 0)
        .unwrap_or(60);
    Some(Duration::from_secs(minutes * 60))
}

/// Days of grace before we permanently delete a token / usage row. Anything younger
/// than this is kept around for forensic purposes.
pub fn grace_days_from_env() -> i64 {
    std::env::var("CLEANUP_GRACE_DAYS")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|&d| d >= 0)
        .unwrap_or(30)
}

/// Spawn the loop. Call once from `main.rs::main` after the pool is built.
pub fn spawn(pool: PgPool) {
    let interval = match interval_from_env() {
        Some(i) => i,
        None => {
            tracing::info!("token cleanup task disabled (CLEANUP_ENABLED=0)");
            return;
        }
    };
    let grace = grace_days_from_env();

    tracing::info!(
        "token cleanup task scheduled: every {}s, grace {} days",
        interval.as_secs(),
        grace
    );

    tokio::spawn(async move {
        // Stagger the first tick so a fleet of restarts doesn't all sweep at the same instant.
        tokio::time::sleep(Duration::from_secs(30)).await;
        let mut ticker = tokio::time::interval(interval);
        loop {
            ticker.tick().await;
            if let Err(e) = sweep(&pool, grace).await {
                tracing::warn!("token cleanup sweep failed: {}", e);
            }
        }
    });
}

/// One pass. Returns the number of rows actually deleted across both tables.
pub async fn sweep(pool: &PgPool, grace_days: i64) -> Result<u64, sqlx::Error> {
    let cutoff_clause = format!("INTERVAL '{} days'", grace_days);

    let tokens_sql = format!(
        r#"DELETE FROM api_tokens
           WHERE (revoked_at IS NOT NULL AND revoked_at < NOW() - {})
              OR (expires_at IS NOT NULL AND expires_at < NOW() - {})"#,
        cutoff_clause, cutoff_clause
    );

    let tokens_deleted = sqlx::query(&tokens_sql)
        .execute(pool)
        .await?
        .rows_affected();

    // Usage rows past the same grace window. The CASCADE on api_tokens.token_id will have
    // already wiped a lot of these, but rows for still-active tokens (older than 30 days)
    // are independent and need this DELETE.
    let usage_sql = format!(
        "DELETE FROM api_token_usage WHERE hour < NOW() - {}",
        cutoff_clause
    );
    let usage_deleted = sqlx::query(&usage_sql).execute(pool).await?.rows_affected();

    let total = tokens_deleted + usage_deleted;
    if total > 0 {
        tracing::info!(
            "token cleanup pruned {} tokens + {} usage rows",
            tokens_deleted,
            usage_deleted
        );
    }
    Ok(total)
}

#[cfg(test)]
#[allow(unsafe_code)] // env-var mutation in tests is gated behind ENV_LOCK
mod tests {
    use super::*;
    use std::sync::Mutex;

    // env vars are process-global; serialize every test that mutates them so
    // parallel cargo test doesn't race on CLEANUP_ENABLED / *_MINUTES / *_DAYS.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn set_env(key: &str, value: &str) {
        // SAFETY: callers hold ENV_LOCK so no other test thread is reading these vars.
        unsafe { std::env::set_var(key, value) };
    }

    fn remove_env(key: &str) {
        // SAFETY: see set_env above.
        unsafe { std::env::remove_var(key) };
    }

    #[test]
    fn interval_from_env_respects_disable_flag() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_env("CLEANUP_ENABLED", "0");
        assert!(interval_from_env().is_none());
        remove_env("CLEANUP_ENABLED");
    }

    #[test]
    fn interval_from_env_default_is_one_hour() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        remove_env("CLEANUP_ENABLED");
        remove_env("CLEANUP_INTERVAL_MINUTES");
        let i = interval_from_env().expect("default should be enabled");
        assert_eq!(i, Duration::from_secs(3600));
    }

    #[test]
    fn interval_from_env_clamps_zero_to_default() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        remove_env("CLEANUP_ENABLED");
        set_env("CLEANUP_INTERVAL_MINUTES", "0");
        let i = interval_from_env().expect("should still be enabled");
        // `0` is rejected; we fall back to 60 minutes.
        assert_eq!(i, Duration::from_secs(3600));
        remove_env("CLEANUP_INTERVAL_MINUTES");
    }

    #[test]
    fn grace_days_default_thirty() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        remove_env("CLEANUP_GRACE_DAYS");
        assert_eq!(grace_days_from_env(), 30);
    }

    #[test]
    fn grace_days_negative_falls_back_to_default() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_env("CLEANUP_GRACE_DAYS", "-7");
        assert_eq!(grace_days_from_env(), 30);
        remove_env("CLEANUP_GRACE_DAYS");
    }
}
