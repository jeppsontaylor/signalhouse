-- 0011: production hardening primitives
--
-- Adds the DB invariants and social-operating tables needed for the invite-only v1:
-- durable notifications, block/mute/report primitives, steward audit logging, search
-- indexes, and hot-path covering indexes.

CREATE EXTENSION IF NOT EXISTS pg_trgm;

-- 0005 changed the FK policy to ON DELETE SET NULL. The column must be nullable for
-- that policy to actually work when an inviter deletes their account.
ALTER TABLE invitations ALTER COLUMN inviter_id DROP NOT NULL;

-- A user can only flag another user once. Clean up any historical duplicates before
-- adding the unique index so the migration either succeeds cleanly or fails loudly.
DELETE FROM flags duplicate
USING flags keeper
WHERE duplicate.reporter_id = keeper.reporter_id
  AND duplicate.target_id = keeper.target_id
  AND duplicate.id > keeper.id
  AND duplicate.id <> keeper.id;
CREATE UNIQUE INDEX IF NOT EXISTS idx_flags_reporter_target_unique
  ON flags(reporter_id, target_id);

-- Lightweight social safety primitives. Enforcement can stay in handlers until the
-- product policy settles, but the schema is ready for block/mute UX and moderation queues.
CREATE TABLE IF NOT EXISTS user_blocks (
    blocker_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    blocked_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (blocker_id, blocked_id),
    CHECK (blocker_id <> blocked_id)
);

CREATE TABLE IF NOT EXISTS user_mutes (
    muter_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    muted_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (muter_id, muted_id),
    CHECK (muter_id <> muted_id)
);

CREATE TABLE IF NOT EXISTS moderation_reports (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    reporter_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    target_user_id UUID REFERENCES users(id) ON DELETE CASCADE,
    target_thread_id UUID REFERENCES threads(id) ON DELETE CASCADE,
    target_post_id UUID REFERENCES posts(id) ON DELETE CASCADE,
    reason VARCHAR(255) NOT NULL,
    detail TEXT,
    status VARCHAR(32) NOT NULL DEFAULT 'open',
    assigned_to UUID REFERENCES users(id) ON DELETE SET NULL,
    resolved_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (status IN ('open', 'reviewing', 'resolved', 'dismissed')),
    CHECK (target_user_id IS NOT NULL OR target_thread_id IS NOT NULL OR target_post_id IS NOT NULL)
);
CREATE INDEX IF NOT EXISTS idx_moderation_reports_status_created
  ON moderation_reports(status, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_moderation_reports_target_user
  ON moderation_reports(target_user_id) WHERE target_user_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_moderation_reports_target_thread
  ON moderation_reports(target_thread_id) WHERE target_thread_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_moderation_reports_target_post
  ON moderation_reports(target_post_id) WHERE target_post_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS admin_audit_log (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    actor_id UUID REFERENCES users(id) ON DELETE SET NULL,
    action VARCHAR(128) NOT NULL,
    target_type VARCHAR(64),
    target_id UUID,
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_admin_audit_log_created
  ON admin_audit_log(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_admin_audit_log_actor_created
  ON admin_audit_log(actor_id, created_at DESC);

-- Durable notifications plus SSE fan-out. SSE can drop; this table is the source of
-- truth for unread badges and replay-ready clients.
CREATE TABLE IF NOT EXISTS notifications (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind VARCHAR(64) NOT NULL,
    payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    read_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_notifications_user_created
  ON notifications(user_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_notifications_user_unread
  ON notifications(user_id, created_at DESC) WHERE read_at IS NULL;

-- Search before adding extra infra: trigram for directory fuzzy search, full-text for
-- threads/posts. These support the current member directory and future global search.
CREATE INDEX IF NOT EXISTS idx_users_directory_trgm
  ON users USING gin ((display_name || ' ' || COALESCE(title, '') || ' ' || COALESCE(company, '') || ' ' || COALESCE(city, '')) gin_trgm_ops);
CREATE INDEX IF NOT EXISTS idx_users_display_name_trgm
  ON users USING gin (display_name gin_trgm_ops);
CREATE INDEX IF NOT EXISTS idx_users_title_trgm
  ON users USING gin (title gin_trgm_ops);
CREATE INDEX IF NOT EXISTS idx_users_company_trgm
  ON users USING gin (company gin_trgm_ops);
CREATE INDEX IF NOT EXISTS idx_threads_title_fts
  ON threads USING gin (to_tsvector('english', title));
CREATE INDEX IF NOT EXISTS idx_posts_content_fts
  ON posts USING gin (to_tsvector('english', content));

-- Cover hot feed / thread / DM access patterns.
CREATE INDEX IF NOT EXISTS idx_threads_room_feed_cover
  ON threads(room_id, is_vault_only, pinned DESC, last_activity_at DESC)
  INCLUDE (author_id, title, status, reply_count, posted_via_token_id);
CREATE INDEX IF NOT EXISTS idx_threads_global_feed_cover
  ON threads(is_vault_only, last_activity_at DESC)
  INCLUDE (room_id, author_id, title, status, reply_count, posted_via_token_id);
CREATE INDEX IF NOT EXISTS idx_posts_thread_created_cover
  ON posts(thread_id, created_at DESC)
  INCLUDE (author_id, upvote_count, downvote_count, changed_my_mind_count, posted_via_token_id);
CREATE INDEX IF NOT EXISTS idx_direct_messages_unread_recipient
  ON direct_messages(recipient_id, created_at DESC)
  WHERE read_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_direct_messages_pair_created
  ON direct_messages(LEAST(sender_id, recipient_id), GREATEST(sender_id, recipient_id), created_at DESC);
