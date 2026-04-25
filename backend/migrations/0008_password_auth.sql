-- 0008: real password authentication + account-lockout state.
--
-- Shifts the platform off mock auth (pre-release: anyone could log in as any
-- linkedin_id) onto username (`linkedin_id`) + password.
--
-- Columns added:
--   password_hash      — argon2id hash of the user's password. Nullable during the
--                        transition so seed scripts / existing rows don't need to be
--                        touched before the backfill runs. After backfill a prod DB
--                        should have zero NULLs here.
--   failed_login_count — rolling counter used for lockout-after-5-failures.
--   locked_until       — when set in the future, login attempts 423 until passed.
--   last_login_at      — informational, surfaced in admin views.
--
-- All ADDs are idempotent via DO / EXCEPTION so the migration re-runs cleanly on a
-- prod DB where the columns already exist.

DO $$ BEGIN ALTER TABLE users ADD COLUMN password_hash TEXT; EXCEPTION WHEN duplicate_column THEN NULL; END $$;
DO $$ BEGIN ALTER TABLE users ADD COLUMN failed_login_count INTEGER NOT NULL DEFAULT 0; EXCEPTION WHEN duplicate_column THEN NULL; END $$;
DO $$ BEGIN ALTER TABLE users ADD COLUMN locked_until TIMESTAMPTZ; EXCEPTION WHEN duplicate_column THEN NULL; END $$;
DO $$ BEGIN ALTER TABLE users ADD COLUMN last_login_at TIMESTAMPTZ; EXCEPTION WHEN duplicate_column THEN NULL; END $$;

-- Bounds check on failed_login_count — a bug that blows past 1M wouldn't corrupt
-- anything but it'd be an obvious signal something's wrong.
DO $$ BEGIN
    ALTER TABLE users ADD CONSTRAINT users_failed_login_chk
        CHECK (failed_login_count >= 0 AND failed_login_count <= 10000);
EXCEPTION WHEN duplicate_object THEN NULL; END $$;
