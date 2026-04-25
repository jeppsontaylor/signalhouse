-- PERFORMANCE: Essential compound index for the /api/commons global feed query
-- The query is: "SELECT * FROM threads WHERE status != 'completed' ORDER BY last_activity_at DESC LIMIT 10"
-- B-tree index optimizes the sequential scan down to an extremely fast structured lookup.
--
-- NOTE: CONCURRENTLY removed because sqlx::migrate! wraps each migration in a transaction.
-- IF NOT EXISTS keeps this idempotent for environments where the index was created out-of-band.
CREATE INDEX IF NOT EXISTS idx_threads_status_activity
ON threads (status, last_activity_at DESC);
