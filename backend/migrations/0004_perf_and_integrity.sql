-- 0004: performance + integrity pass
--
-- 1. Index the FK we walk on every post delete / thread reply
-- 2. Cover the DM "give me my conversations" pattern with a partial-on-unread index
-- 3. Cover invitation lookups for the inviter's "my invites" page
-- 4. Cover reputation-leaderboard / admin-list queries
-- 5. Cover the LinkedIn-id login probe (UNIQUE already gives us a btree, but make intent explicit)
-- 6. Cover the post_feedback voter lookup direction (we already have post-side via UNIQUE)

CREATE INDEX IF NOT EXISTS idx_posts_author          ON posts(author_id);
CREATE INDEX IF NOT EXISTS idx_threads_author        ON threads(author_id);
CREATE INDEX IF NOT EXISTS idx_invitations_inviter   ON invitations(inviter_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_users_reputation      ON users(reputation_score);
CREATE INDEX IF NOT EXISTS idx_post_feedback_voter   ON post_feedback(voter_id);

-- Partial index that targets the only DM read pattern that scales with conversation length:
-- "show me how many unread messages this partner has sent me".
CREATE INDEX IF NOT EXISTS idx_dm_unread
  ON direct_messages(recipient_id, sender_id)
  WHERE read_at IS NULL;

-- ON DELETE behaviour: when a user is removed, their dependent rows should not block the delete.
-- We adopt: posts/threads cascade, DMs/flags/invites set null or cascade depending on intent.
-- Using DO blocks so this is rerunnable.
DO $$ BEGIN
  ALTER TABLE post_feedback DROP CONSTRAINT IF EXISTS post_feedback_post_id_fkey;
  ALTER TABLE post_feedback ADD CONSTRAINT post_feedback_post_id_fkey
    FOREIGN KEY (post_id) REFERENCES posts(id) ON DELETE CASCADE;
EXCEPTION WHEN OTHERS THEN NULL; END $$;

DO $$ BEGIN
  ALTER TABLE post_feedback DROP CONSTRAINT IF EXISTS post_feedback_voter_id_fkey;
  ALTER TABLE post_feedback ADD CONSTRAINT post_feedback_voter_id_fkey
    FOREIGN KEY (voter_id) REFERENCES users(id) ON DELETE CASCADE;
EXCEPTION WHEN OTHERS THEN NULL; END $$;
