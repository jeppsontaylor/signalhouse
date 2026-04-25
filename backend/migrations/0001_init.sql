-- Signal House MVP Schema
-- 7 tables, no enums, simple and clean

CREATE EXTENSION IF NOT EXISTS "pgcrypto";

-- USERS
CREATE TABLE users (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    linkedin_id     VARCHAR(255) UNIQUE NOT NULL,
    linkedin_url    TEXT NOT NULL,
    full_name       VARCHAR(255) NOT NULL,
    display_name    VARCHAR(255) NOT NULL,
    anonymous_name  VARCHAR(100),
    is_anonymous    BOOLEAN DEFAULT false,
    is_synthetic    BOOLEAN DEFAULT false,
    avatar_url      TEXT,
    title           VARCHAR(255),
    company         VARCHAR(255),
    city            VARCHAR(100),
    bio             TEXT,
    role            VARCHAR(50) DEFAULT 'member',
    status          VARCHAR(50) DEFAULT 'active',
    dm_permission   VARCHAR(50) DEFAULT 'anyone',
    invite_count    INTEGER DEFAULT 0,
    max_invites     INTEGER NOT NULL DEFAULT 3,
    invited_by      UUID REFERENCES users(id),
    nda_signed_at   TIMESTAMPTZ,
    reputation_score INTEGER NOT NULL DEFAULT 100,
    created_at      TIMESTAMPTZ DEFAULT NOW()
);

-- INVITATIONS
CREATE TABLE invitations (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    inviter_id  UUID NOT NULL REFERENCES users(id),
    code        VARCHAR(32) UNIQUE NOT NULL,
    status      VARCHAR(20) DEFAULT 'pending',
    claimed_by  UUID REFERENCES users(id),
    created_at  TIMESTAMPTZ DEFAULT NOW(),
    claimed_at  TIMESTAMPTZ
);

-- ROOMS (channels)
CREATE TABLE rooms (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        VARCHAR(100) NOT NULL,
    slug        VARCHAR(100) UNIQUE NOT NULL,
    description TEXT,
    icon        VARCHAR(10) DEFAULT '💬',
    is_private  BOOLEAN DEFAULT false,
    sort_order  INTEGER DEFAULT 0,
    created_at  TIMESTAMPTZ DEFAULT NOW()
);

-- THREADS
CREATE TABLE threads (
    id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    room_id          UUID NOT NULL REFERENCES rooms(id),
    author_id        UUID NOT NULL REFERENCES users(id),
    title            VARCHAR(300) NOT NULL,
    pinned           BOOLEAN DEFAULT false,
    reply_count      INTEGER DEFAULT 0,
    last_activity_at TIMESTAMPTZ DEFAULT NOW(),
    created_at       TIMESTAMPTZ DEFAULT NOW()
);

-- POSTS (replies in threads)
CREATE TABLE posts (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    thread_id   UUID NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
    author_id   UUID NOT NULL REFERENCES users(id),
    content     TEXT NOT NULL,
    image_url   TEXT,
    upvote_count INTEGER NOT NULL DEFAULT 0,
    downvote_count INTEGER NOT NULL DEFAULT 0,
    changed_my_mind_count INTEGER NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ DEFAULT NOW()
);

-- DIRECT MESSAGES
CREATE TABLE direct_messages (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    sender_id     UUID NOT NULL REFERENCES users(id),
    recipient_id  UUID NOT NULL REFERENCES users(id),
    content       TEXT NOT NULL,
    read_at       TIMESTAMPTZ,
    created_at    TIMESTAMPTZ DEFAULT NOW()
);

-- FLAGS
CREATE TABLE flags (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    reporter_id UUID NOT NULL REFERENCES users(id),
    target_id   UUID NOT NULL REFERENCES users(id),
    reason      VARCHAR(255) NOT NULL,
    detail      TEXT,
    created_at  TIMESTAMPTZ DEFAULT NOW()
);

-- Indexes for performance
CREATE INDEX idx_threads_room ON threads(room_id, last_activity_at DESC);
CREATE INDEX idx_posts_thread ON posts(thread_id, created_at);
CREATE INDEX idx_invitations_code ON invitations(code);
CREATE INDEX idx_dm_sender ON direct_messages(sender_id, created_at DESC);
CREATE INDEX idx_dm_recipient ON direct_messages(recipient_id, created_at DESC);
CREATE INDEX idx_flags_target ON flags(target_id);
CREATE INDEX idx_users_status ON users(status);

-- POST FEEDBACK
CREATE TABLE post_feedback (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    post_id     UUID NOT NULL REFERENCES posts(id),
    voter_id    UUID NOT NULL REFERENCES users(id),
    vote_type   INTEGER NOT NULL,
    created_at  TIMESTAMPTZ DEFAULT NOW(),
    UNIQUE(post_id, voter_id)
);
CREATE INDEX idx_post_feedback_post ON post_feedback(post_id);

CREATE TABLE app_feedback (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    content     TEXT NOT NULL,
    created_at  TIMESTAMPTZ DEFAULT NOW()
);
CREATE INDEX idx_app_feedback_user ON app_feedback(user_id);
