-- 0010: runtime-tunable application settings.
--
-- Generic JSONB key/value store so we don't keep adding individual columns to `users`
-- or new boolean tables every time we need a steward-toggleable knob. First user is
-- the synthetic-account visibility switch added in round 10.
--
-- Keys are stable identifiers (e.g. `synthetic_accounts_visible`); values are arbitrary
-- JSON so we can later store strings / arrays / nested config without schema churn.

CREATE TABLE IF NOT EXISTS app_settings (
    key         VARCHAR(100) PRIMARY KEY,
    value       JSONB NOT NULL,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    -- Keep the audit pointer; ON DELETE SET NULL so a deleted steward doesn't take the
    -- setting row down with them.
    updated_by  UUID REFERENCES users(id) ON DELETE SET NULL
);

-- Default the synthetic-visibility switch to ON so an empty deployment behaves the
-- same way it did before the toggle existed (a fresh install with SEED_ENABLED=0 has
-- no synthetic data anyway, so the value is a no-op until either seed runs or the
-- steward flips the switch).
INSERT INTO app_settings (key, value)
VALUES ('synthetic_accounts_visible', 'true'::JSONB)
ON CONFLICT (key) DO NOTHING;
