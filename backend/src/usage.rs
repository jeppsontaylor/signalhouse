//! Per-token usage tracking.
//!
//! On each authenticated request that arrives via an API token, we UPSERT a counter
//! row keyed by `(token_id, hour, endpoint)`. The `cleanup` task prunes rows older
//! than 30 days so the table stays small.
//!
//! Endpoint normalisation: we replace UUID/uuid-shaped path segments with `:id` so
//! `GET /threads/abcd-…/posts` and `GET /threads/efgh-…/posts` both bucket under
//! `GET /threads/:id/posts`. Otherwise the cardinality would blow up.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

/// Truncate a UTC timestamp to the start of the hour. Lives here (rather than inline) so
/// it's easy to unit-test against without a DB.
pub fn truncate_to_hour(ts: DateTime<Utc>) -> DateTime<Utc> {
    use chrono::Timelike;
    ts.with_minute(0)
        .unwrap()
        .with_second(0)
        .unwrap()
        .with_nanosecond(0)
        .unwrap()
}

/// Replace UUID-like segments in a path with `:id` so we don't blow up cardinality.
/// Matches the canonical 8-4-4-4-12 hex form used everywhere in this codebase.
pub fn normalize_endpoint(method: &str, path: &str) -> String {
    let parts: Vec<String> = path
        .split('/')
        .map(|seg| {
            if looks_like_uuid(seg) {
                ":id".to_string()
            } else {
                seg.to_string()
            }
        })
        .collect();
    format!("{} {}", method, parts.join("/"))
}

fn looks_like_uuid(s: &str) -> bool {
    // Cheap structural check: 36 chars with hyphens at the right offsets and only hex.
    if s.len() != 36 {
        return false;
    }
    let bytes = s.as_bytes();
    if bytes[8] != b'-' || bytes[13] != b'-' || bytes[18] != b'-' || bytes[23] != b'-' {
        return false;
    }
    bytes
        .iter()
        .enumerate()
        .all(|(i, b)| matches!(i, 8 | 13 | 18 | 23) || b.is_ascii_hexdigit())
}

/// Record one request. Fire-and-forget — failures are logged but never block the request.
///
/// Spawned as a tokio task by the caller so the main request path returns to the user
/// without waiting on the DB write.
pub async fn record(pool: &PgPool, token_id: Uuid, method: &str, path: &str) {
    let endpoint = normalize_endpoint(method, path);
    let hour = truncate_to_hour(Utc::now());

    let res = sqlx::query(
        r#"INSERT INTO api_token_usage (token_id, hour, endpoint, count, last_seen)
           VALUES ($1, $2, $3, 1, NOW())
           ON CONFLICT (token_id, hour, endpoint)
           DO UPDATE SET count = api_token_usage.count + 1, last_seen = NOW()"#,
    )
    .bind(token_id)
    .bind(hour)
    .bind(&endpoint)
    .execute(pool)
    .await;

    if let Err(e) = res {
        tracing::warn!(
            "api token usage record failed (token={}, ep={}): {}",
            token_id,
            endpoint,
            e
        );
    }
}

/// Hourly bucket as returned by `GET /api/tokens/:id/usage`.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct UsageBucket {
    pub hour: DateTime<Utc>,
    pub endpoint: String,
    pub count: i32,
    pub last_seen: DateTime<Utc>,
}

/// Look up the last `hours` hourly buckets for a token. Newest-first.
pub async fn fetch(
    pool: &PgPool,
    token_id: Uuid,
    hours: i64,
) -> Result<Vec<UsageBucket>, sqlx::Error> {
    sqlx::query_as::<_, UsageBucket>(
        r#"SELECT hour, endpoint, count, last_seen
           FROM api_token_usage
           WHERE token_id = $1 AND hour >= NOW() - ($2 || ' hours')::INTERVAL
           ORDER BY hour DESC, count DESC"#,
    )
    .bind(token_id)
    .bind(hours.to_string())
    .fetch_all(pool)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn truncate_zeroes_subhour_components() {
        let t = Utc.with_ymd_and_hms(2026, 4, 23, 14, 37, 18).unwrap();
        let trunc = truncate_to_hour(t);
        assert_eq!(trunc.hour(), 14);
        use chrono::Timelike;
        assert_eq!(trunc.minute(), 0);
        assert_eq!(trunc.second(), 0);
        assert_eq!(trunc.nanosecond(), 0);
    }

    #[test]
    fn normalize_endpoint_replaces_uuids() {
        let p = normalize_endpoint("GET", "/threads/01234567-89ab-cdef-0123-456789abcdef/posts");
        assert_eq!(p, "GET /threads/:id/posts");
    }

    #[test]
    fn normalize_endpoint_preserves_non_uuid_path_segments() {
        assert_eq!(
            normalize_endpoint("POST", "/rooms/agents-systems/threads/new"),
            "POST /rooms/agents-systems/threads/new"
        );
    }

    #[test]
    fn normalize_endpoint_handles_multiple_uuids() {
        let p = normalize_endpoint(
            "DELETE",
            "/admin/users/01234567-89ab-cdef-0123-456789abcdef/posts/aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
        );
        assert_eq!(p, "DELETE /admin/users/:id/posts/:id");
    }

    #[test]
    fn looks_like_uuid_is_strict() {
        assert!(looks_like_uuid("01234567-89ab-cdef-0123-456789abcdef"));
        // Wrong length:
        assert!(!looks_like_uuid("01234567-89ab-cdef-0123-456789abcde"));
        // Non-hex char:
        assert!(!looks_like_uuid("ZZZZZZZZ-89ab-cdef-0123-456789abcdef"));
        // Missing dashes:
        assert!(!looks_like_uuid("0123456789abcdef0123456789abcdef0000"));
        // Slug:
        assert!(!looks_like_uuid("agents-systems"));
    }

    #[test]
    fn normalize_endpoint_does_not_eat_room_slugs_that_look_like_uuids() {
        // A 36-char-ish slug shouldn't accidentally hit the path. We're strict on hex.
        assert_eq!(
            normalize_endpoint(
                "GET",
                "/rooms/some-very-long-but-not-quite-uuid-slug-no/threads"
            ),
            "GET /rooms/some-very-long-but-not-quite-uuid-slug-no/threads"
        );
    }
}
