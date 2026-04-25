-- 0005: schema integrity
--
-- Push invariants the application currently enforces in code down into the DB itself,
-- so a forgotten check or a stray migration can't silently corrupt state.
--
-- Constraint additions use narrow duplicate-object guards so the migration is
-- idempotent across:
--   * fresh DBs (constraints/extension don't yet exist)
--   * DBs already in production (constraints already exist with same name)
-- Broad migration errors are intentionally not swallowed.
--
-- ---------------------------------------------------------------------------
-- 1. CITEXT for case-insensitive linkedin_id
-- ---------------------------------------------------------------------------
-- Without this, "JepsonTaylor" and "jepsontaylor" can both register as separate
-- users, and login would silently match the wrong account depending on case.
CREATE EXTENSION IF NOT EXISTS citext;

-- Convert column type. CITEXT is binary-compatible with VARCHAR for indexes,
-- and the existing UNIQUE constraint will be preserved.
ALTER TABLE users ALTER COLUMN linkedin_id TYPE citext;

-- ---------------------------------------------------------------------------
-- 2. CHECK constraints for the small enum-like text columns
-- ---------------------------------------------------------------------------
-- A typo in a handler ("Steward" vs "steward") would silently strip admin rights.
-- The DB now refuses unknown values.
DO $$ BEGIN
    ALTER TABLE users ADD CONSTRAINT users_role_chk
        CHECK (role IN ('member', 'steward'));
EXCEPTION WHEN duplicate_object THEN NULL; END $$;

DO $$ BEGIN
    ALTER TABLE users ADD CONSTRAINT users_status_chk
        CHECK (status IN ('active', 'suspended', 'removed'));
EXCEPTION WHEN duplicate_object THEN NULL; END $$;

DO $$ BEGIN
    ALTER TABLE users ADD CONSTRAINT users_dm_permission_chk
        CHECK (dm_permission IN ('anyone', 'members_only', 'nobody'));
EXCEPTION WHEN duplicate_object THEN NULL; END $$;

-- Reputation is conceptually a percentile-ish score in [0, 100]; flags drive it
-- below 0 momentarily before suspension fires. Clamp explicitly so a bug can't
-- park someone at 9999.
DO $$ BEGIN
    ALTER TABLE users ADD CONSTRAINT users_reputation_chk
        CHECK (reputation_score BETWEEN -100 AND 100);
EXCEPTION WHEN duplicate_object THEN NULL; END $$;

-- ---------------------------------------------------------------------------
-- 3. Vote-type sanity
-- ---------------------------------------------------------------------------
-- The application uses 1, -1, and 99 (the "changed mind" reaction marker).
-- Anything else would be a bug.
DO $$ BEGIN
    ALTER TABLE post_feedback ADD CONSTRAINT post_feedback_vote_type_chk
        CHECK (vote_type IN (-1, 1, 99));
EXCEPTION WHEN duplicate_object THEN NULL; END $$;

-- ---------------------------------------------------------------------------
-- 4. ON DELETE clauses for users-referencing FKs
-- ---------------------------------------------------------------------------
-- Without these, deleting a user fails because of orphan rows in DMs / flags /
-- app_feedback. We pick policies that match real intent:
--   * DMs: cascade — if the user is gone, their conversation history goes with them.
--   * Flags: cascade — both ends.
--   * Invitations: SET NULL on inviter so we keep the audit trail of claimed invites.
DO $$ BEGIN
    ALTER TABLE direct_messages DROP CONSTRAINT IF EXISTS direct_messages_sender_id_fkey;
    ALTER TABLE direct_messages ADD CONSTRAINT direct_messages_sender_id_fkey
        FOREIGN KEY (sender_id) REFERENCES users(id) ON DELETE CASCADE;
END $$;

DO $$ BEGIN
    ALTER TABLE direct_messages DROP CONSTRAINT IF EXISTS direct_messages_recipient_id_fkey;
    ALTER TABLE direct_messages ADD CONSTRAINT direct_messages_recipient_id_fkey
        FOREIGN KEY (recipient_id) REFERENCES users(id) ON DELETE CASCADE;
END $$;

DO $$ BEGIN
    ALTER TABLE flags DROP CONSTRAINT IF EXISTS flags_reporter_id_fkey;
    ALTER TABLE flags ADD CONSTRAINT flags_reporter_id_fkey
        FOREIGN KEY (reporter_id) REFERENCES users(id) ON DELETE CASCADE;
END $$;

DO $$ BEGIN
    ALTER TABLE flags DROP CONSTRAINT IF EXISTS flags_target_id_fkey;
    ALTER TABLE flags ADD CONSTRAINT flags_target_id_fkey
        FOREIGN KEY (target_id) REFERENCES users(id) ON DELETE CASCADE;
END $$;

-- Invitations: keep the row, but null the inviter. The claimed_by user is more
-- valuable to keep linked since the invitee is the surviving account.
DO $$ BEGIN
    ALTER TABLE invitations DROP CONSTRAINT IF EXISTS invitations_inviter_id_fkey;
    ALTER TABLE invitations ADD CONSTRAINT invitations_inviter_id_fkey
        FOREIGN KEY (inviter_id) REFERENCES users(id) ON DELETE SET NULL;
END $$;

DO $$ BEGIN
    ALTER TABLE invitations DROP CONSTRAINT IF EXISTS invitations_claimed_by_fkey;
    ALTER TABLE invitations ADD CONSTRAINT invitations_claimed_by_fkey
        FOREIGN KEY (claimed_by) REFERENCES users(id) ON DELETE SET NULL;
END $$;

-- Threads/posts already cascade through their parent thread; keep that behaviour.
-- We additionally need posts.author_id and threads.author_id to cascade so deleting
-- a user wipes their content rather than blocking the delete.
DO $$ BEGIN
    ALTER TABLE posts DROP CONSTRAINT IF EXISTS posts_author_id_fkey;
    ALTER TABLE posts ADD CONSTRAINT posts_author_id_fkey
        FOREIGN KEY (author_id) REFERENCES users(id) ON DELETE CASCADE;
END $$;

DO $$ BEGIN
    ALTER TABLE threads DROP CONSTRAINT IF EXISTS threads_author_id_fkey;
    ALTER TABLE threads ADD CONSTRAINT threads_author_id_fkey
        FOREIGN KEY (author_id) REFERENCES users(id) ON DELETE CASCADE;
END $$;

-- invited_by self-FK: SET NULL — keep the user, lose the sponsor link if sponsor leaves.
DO $$ BEGIN
    ALTER TABLE users DROP CONSTRAINT IF EXISTS users_invited_by_fkey;
    ALTER TABLE users ADD CONSTRAINT users_invited_by_fkey
        FOREIGN KEY (invited_by) REFERENCES users(id) ON DELETE SET NULL;
END $$;
