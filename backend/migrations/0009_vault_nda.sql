-- 0009: Vault NDA tier + thread-level vault marking.
--
-- Two distinct things:
--
-- 1. `vault_nda_signatures` — every electronic signature of the Vault NDA. We
--    intentionally key by (user_id, nda_version) so a future text update can require
--    every existing member to re-sign without losing the audit trail of v1 signatures.
--    `signed_text_hash` is the SHA-256 of the *exact* text the user agreed to — even
--    if the source ever drifts from the stored hash, the row remains a forensic
--    record of what they accepted.
--
-- 2. `threads.is_vault_only` — thread-level marking so vault content can live inside
--    any room, not just a "vault" room. Filter index covers the hot path.

CREATE TABLE IF NOT EXISTS vault_nda_signatures (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id           UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    nda_version       VARCHAR(10) NOT NULL,
    signed_text_hash  CHAR(64) NOT NULL,
    signature_name    TEXT NOT NULL,
    -- INET handles both v4 and v6. NULL when we couldn't determine the IP (e.g. a
    -- proxied request without TRUST_FORWARDED_FOR=1 — we still record the signature.)
    ip_address        INET,
    user_agent        TEXT,
    signed_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    -- One signature per user per version. If the text changes, the version bumps and
    -- a fresh row is permitted (and required for vault access).
    UNIQUE (user_id, nda_version),
    CONSTRAINT vault_nda_signature_name_chk CHECK (length(trim(signature_name)) > 0)
);

CREATE INDEX IF NOT EXISTS idx_vault_nda_user ON vault_nda_signatures(user_id);

-- Thread-level vault marking. NOT NULL DEFAULT FALSE so existing threads remain
-- public unless explicitly promoted.
DO $$ BEGIN
    ALTER TABLE threads ADD COLUMN is_vault_only BOOLEAN NOT NULL DEFAULT FALSE;
EXCEPTION WHEN duplicate_column THEN NULL; END $$;

-- Vault filter hot path: "show me recent open vault threads" / "show me recent open
-- public threads". Compound (is_vault_only, last_activity_at DESC) makes both
-- equality + range scans index-only.
CREATE INDEX IF NOT EXISTS idx_threads_vault_activity
  ON threads(is_vault_only, last_activity_at DESC);
