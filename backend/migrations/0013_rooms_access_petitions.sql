-- Room access tier
ALTER TABLE rooms ADD COLUMN IF NOT EXISTS access_level VARCHAR(20) NOT NULL DEFAULT 'public';

-- New rooms
INSERT INTO rooms (name, slug, description, icon, sort_order, access_level) VALUES
  ('Human Factors',       'human-factors',     'Cognition, psychology, behavior change, and the human side of AI.',   '🧬', 3, 'public'),
  ('Capital & Incentives','capital-incentives', 'VC dynamics, fundraising, moats, and market structure.',              '💰', 4, 'public'),
  ('Policy & Governance', 'policy-governance',  'Regulation, safety policy, and international AI competition.',        '🏛️', 5, 'public'),
  ('Deep Work',           'deep-work',          'Long-form essays, research papers, and serious technical deep-dives.','📚', 6, 'public'),
  ('House Meta',          'house-meta',         'Product backlog, bugs, and feature requests for Signal House.',       '🚀', 8, 'public'),
  ('The Vault',           'the-vault',          'Confidential: M&A, unreleased research, NDA-protected disclosures.',  '🔐', 9, 'vault'),
  ('The Long Game',       'long-game',          'Existential risk, civilizational AI alignment, 100-year thinking.',   '♾️', 10, 'vault'),
  ('CxO Circle',          'cxo-circle',         'C-suite operators only: strategy, org design, exec leadership.',      '👑', 11, 'cxo')
ON CONFLICT (slug) DO NOTHING;

-- Fix sort_order and access_level on existing rooms
UPDATE rooms SET sort_order = 1, access_level = 'public' WHERE slug = 'frontier-models';
UPDATE rooms SET sort_order = 2, access_level = 'public' WHERE slug = 'agents-systems';
UPDATE rooms SET sort_order = 7, access_level = 'public' WHERE slug = 'general';
UPDATE rooms SET sort_order = 8, access_level = 'public' WHERE slug = 'house-meta';

-- Room petitions
CREATE TABLE IF NOT EXISTS room_petitions (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    petitioner_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name          VARCHAR(100) NOT NULL,
    slug          VARCHAR(100) NOT NULL,
    description   TEXT NOT NULL,
    icon          VARCHAR(10) DEFAULT '💬',
    status        VARCHAR(20) NOT NULL DEFAULT 'open',
    vote_count    INTEGER NOT NULL DEFAULT 0,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (status IN ('open', 'approved', 'rejected'))
);
CREATE INDEX IF NOT EXISTS idx_room_petitions_status ON room_petitions(status, vote_count DESC);

CREATE TABLE IF NOT EXISTS room_petition_votes (
    petition_id UUID NOT NULL REFERENCES room_petitions(id) ON DELETE CASCADE,
    voter_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (petition_id, voter_id)
);
