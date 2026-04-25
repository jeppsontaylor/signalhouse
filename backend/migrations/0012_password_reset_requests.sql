-- 0012: scrappy out-of-band password reset.
--
-- Workflow (no email — invite-only LinkedIn community):
--   1. User clicks "Forgot password?" → POST /api/auth/request-password-reset
--      (creates a row here with status='pending').
--   2. User contacts a steward via LinkedIn DM out-of-band.
--   3. Steward verifies identity, then approves via Sentinel Hub:
--      POST /api/admin/password-reset-requests/:id/approve  →  generates a
--      single-use reset code, returns it ONCE to the steward (never logged).
--   4. Steward sends the code to the user via the same LinkedIn DM.
--   5. User submits username + code + new password to
--      POST /api/auth/reset-password  →  rehashes, marks code consumed.
--
-- Codes are 32-byte cryptographically random, stored hashed (sha256) so
-- a DB read can't reveal pending codes. Codes expire 24h after approval
-- and become invalid after one use OR after the user actually logs in
-- (whichever comes first — supersession defends against re-use).
--
-- Rate-limiting is enforced at the handler layer; this table only adds
-- a unique index on (user_id, status='pending') to prevent a single user
-- from spamming the queue with multiple pending requests.

DO $$ BEGIN
    CREATE TABLE IF NOT EXISTS password_reset_requests (
        id                       UUID PRIMARY KEY DEFAULT gen_random_uuid(),
        user_id                  UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
        status                   TEXT NOT NULL CHECK (status IN ('pending', 'approved', 'used', 'rejected', 'expired')),
        -- sha256 of the 32-byte random reset code. Plaintext code is shown to the
        -- approving steward exactly once and never persisted.
        code_hash                TEXT,
        code_expires_at          TIMESTAMPTZ,
        requested_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),
        approved_at              TIMESTAMPTZ,
        approved_by_user_id      UUID REFERENCES users(id) ON DELETE SET NULL,
        used_at                  TIMESTAMPTZ,
        rejected_at              TIMESTAMPTZ,
        rejected_by_user_id      UUID REFERENCES users(id) ON DELETE SET NULL,
        -- Captured at request time so a steward can correlate with a LinkedIn DM.
        -- TEXT (not INET) so the bind works without enabling sqlx's ipnetwork feature.
        requester_ip             TEXT,
        requester_user_agent     TEXT
    );
EXCEPTION WHEN duplicate_table THEN NULL; END $$;

-- Only one pending request per user (prevents queue spam).
CREATE UNIQUE INDEX IF NOT EXISTS password_reset_requests_one_pending_per_user
    ON password_reset_requests (user_id)
    WHERE status = 'pending';

-- Steward queue lookup (Sentinel Hub).
CREATE INDEX IF NOT EXISTS password_reset_requests_status_requested_at
    ON password_reset_requests (status, requested_at DESC);

-- Reset-completion lookup. Only relevant rows are status='approved'.
CREATE INDEX IF NOT EXISTS password_reset_requests_approved_lookup
    ON password_reset_requests (user_id, code_hash)
    WHERE status = 'approved';

-- Track which password-hash format each user is on so we can transparently
-- upgrade legacy hashes to the peppered v2 format on next login. Defaulting
-- existing rows to 'argon2id_v1' ensures the on-login migration path runs
-- exactly once per user.
DO $$ BEGIN
    ALTER TABLE users ADD COLUMN password_hash_version TEXT NOT NULL DEFAULT 'argon2id_v1';
EXCEPTION WHEN duplicate_column THEN NULL; END $$;
