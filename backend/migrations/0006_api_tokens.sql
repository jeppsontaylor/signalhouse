-- 0006: agent-friendly API tokens + agent attribution on writes
--
-- Design notes:
--   * Token plaintext is NEVER stored. We keep the SHA-256 hash + a 12-char display
--     prefix (e.g. "shp_abc12345") so the UI can show "shp_abc12345…rotated 3d ago"
--     without ever having the full secret.
--   * Scopes are an array — typical issuance is {read, write}; admin is steward-only.
--   * Soft-delete via `revoked_at` so we keep the audit trail for `last_used_at`.
--   * `posted_via_token_id` on posts/threads/dms lets us render an "🤖 via Agent" badge.
--     ON DELETE SET NULL so revoking/deleting a token doesn't orphan content.

CREATE TABLE IF NOT EXISTS api_tokens (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name            VARCHAR(100) NOT NULL,
    token_hash      CHAR(64) NOT NULL UNIQUE,        -- hex-encoded SHA-256 (32 bytes -> 64 chars)
    token_prefix    VARCHAR(16) NOT NULL,             -- first ~12 chars of the plaintext for UI
    scopes          TEXT[] NOT NULL DEFAULT ARRAY['read'],
    expires_at      TIMESTAMPTZ,
    last_used_at    TIMESTAMPTZ,
    revoked_at      TIMESTAMPTZ,
    created_at      TIMESTAMPTZ DEFAULT NOW(),
    -- Reasonable per-user cap: keep the directory cheap to render.
    CONSTRAINT api_tokens_name_chk CHECK (length(trim(name)) > 0 AND length(name) <= 100),
    CONSTRAINT api_tokens_scopes_chk CHECK (
        array_length(scopes, 1) IS NOT NULL
        AND scopes <@ ARRAY['read', 'write', 'admin']::TEXT[]
    )
);

-- Lookup-by-hash on every authenticated request needs to be sub-ms.
CREATE INDEX IF NOT EXISTS idx_api_tokens_hash_active
    ON api_tokens(token_hash)
    WHERE revoked_at IS NULL;

-- "Show me this user's tokens" — used by the management page.
CREATE INDEX IF NOT EXISTS idx_api_tokens_user_active
    ON api_tokens(user_id)
    WHERE revoked_at IS NULL;

-- Agent attribution columns on each writeable resource.
DO $$ BEGIN
    ALTER TABLE posts ADD COLUMN posted_via_token_id UUID REFERENCES api_tokens(id) ON DELETE SET NULL;
EXCEPTION WHEN duplicate_column THEN NULL; END $$;

DO $$ BEGIN
    ALTER TABLE threads ADD COLUMN posted_via_token_id UUID REFERENCES api_tokens(id) ON DELETE SET NULL;
EXCEPTION WHEN duplicate_column THEN NULL; END $$;

DO $$ BEGIN
    ALTER TABLE direct_messages ADD COLUMN posted_via_token_id UUID REFERENCES api_tokens(id) ON DELETE SET NULL;
EXCEPTION WHEN duplicate_column THEN NULL; END $$;
