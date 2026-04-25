use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use std::time::Duration;

/// Create the Postgres pool.
///
/// Pool sizing is configurable via env — defaults are tuned for a single-VM deployment
/// (2-4 vCPUs, <100 concurrent users). Production users on larger instances should
/// bump `DB_MAX_CONNECTIONS` after observing connection-acquire latency.
///
/// | env var              | default | notes                                        |
/// | -------------------- | ------- | -------------------------------------------- |
/// | `DB_MAX_CONNECTIONS` | 20      | Hard cap. Postgres default `max_connections` |
/// |                      |         | is 100, so leave headroom for admin tools.   |
/// | `DB_MIN_CONNECTIONS` | 2       | Kept warm so cold starts don't pay handshake |
/// | `DB_ACQUIRE_TIMEOUT_SECS` | 5   | Return 500 rather than hang indefinitely.    |
/// | `DB_IDLE_TIMEOUT_SECS`    | 300 | Reclaim idle connections after 5 min.        |
pub async fn create_pool(database_url: &str) -> PgPool {
    let max = env_u32("DB_MAX_CONNECTIONS", 20);
    let min = env_u32("DB_MIN_CONNECTIONS", 2).min(max);
    let acquire = env_u64("DB_ACQUIRE_TIMEOUT_SECS", 5);
    let idle = env_u64("DB_IDLE_TIMEOUT_SECS", 300);

    tracing::info!(
        "DB pool: max={} min={} acquire={}s idle={}s",
        max,
        min,
        acquire,
        idle
    );

    PgPoolOptions::new()
        .max_connections(max)
        .min_connections(min)
        .acquire_timeout(Duration::from_secs(acquire))
        .idle_timeout(Duration::from_secs(idle))
        .connect(database_url)
        .await
        .expect("Failed to connect to database")
}

fn env_u32(key: &str, default: u32) -> u32 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|n| *n > 0)
        .unwrap_or(default)
}
fn env_u64(key: &str, default: u64) -> u64 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|n| *n > 0)
        .unwrap_or(default)
}
