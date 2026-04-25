-- 0007: per-token, per-hour, per-endpoint usage counters.
--
-- Why bucketed (not raw event log)?
--   * One row per (token, hour, endpoint) keeps the table tiny — even a 1k-req/min
--     agent across 50 endpoints generates only 50 rows/hour.
--   * Single UPSERT per request, O(1) thanks to the unique index.
--   * Daily prune by `cleanup.rs` keeps long-term storage bounded.
--
-- The `last_seen` column lets us show "last call: 12s ago" in the UI without
-- joining anywhere.

CREATE TABLE IF NOT EXISTS api_token_usage (
    token_id   UUID NOT NULL REFERENCES api_tokens(id) ON DELETE CASCADE,
    -- Truncate-to-hour at write time so all entries for the same hour collapse into
    -- the same row. We pick UTC explicitly so daylight-saving doesn't bunch rows.
    hour       TIMESTAMPTZ NOT NULL,
    endpoint   TEXT NOT NULL,
    count      INTEGER NOT NULL DEFAULT 1,
    last_seen  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (token_id, hour, endpoint)
);

-- "Show me this token's last 24h of usage, ordered chronologically."
-- The PK already covers (token_id, hour, endpoint); we add a hot-path index for the
-- "newest first across all endpoints" query the dashboard runs.
CREATE INDEX IF NOT EXISTS idx_api_token_usage_recent
    ON api_token_usage(token_id, hour DESC);
