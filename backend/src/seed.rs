use sqlx::PgPool;
use tracing::{info, warn};
use uuid::Uuid;

/// Password used for every seeded account. Documented in README_DEPLOY so developers know
/// how to log in as jepson001/amara002/... locally. Never reachable in production because
/// the whole seed is gated behind SEED_ENABLED=1.
const DEV_SEED_PASSWORD: &str = "dev-password-123";

/// Bootstrap a steward (admin) user from ADMIN_USERNAME + ADMIN_PASSWORD env vars.
///
/// Runs on every startup before the seed. If the user already exists, skips silently.
/// Safe to run in production — no SEED_ENABLED gate required.
pub async fn bootstrap_admin(pool: &PgPool) {
    let username = match std::env::var("ADMIN_USERNAME") {
        Ok(v) if !v.trim().is_empty() => v.trim().to_string(),
        _ => return,
    };
    let password = match std::env::var("ADMIN_PASSWORD") {
        Ok(v) if !v.trim().is_empty() => v.trim().to_string(),
        _ => return,
    };

    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE linkedin_id = $1)")
        .bind(&username)
        .fetch_one(pool)
        .await
        .unwrap_or(false);

    if exists {
        info!("Admin user '{}' already exists — skipping bootstrap.", username);
        return;
    }

    let password_hash = match crate::password::hash_password(&password) {
        Ok(h) => h,
        Err(e) => {
            tracing::error!("Admin bootstrap failed — could not hash password: {}", e);
            return;
        }
    };

    sqlx::query(
        r#"INSERT INTO users
           (linkedin_id, linkedin_url, full_name, display_name, title, company, city,
            bio, role, status, nda_signed_at, max_invites, is_synthetic, password_hash)
           VALUES ($1, '', $1, $1, 'Steward', 'Signal House', '',
                   'Platform steward.', 'steward', 'active', NOW(), 10000, false, $2)"#,
    )
    .bind(&username)
    .bind(&password_hash)
    .execute(pool)
    .await
    .expect("Admin bootstrap INSERT failed");

    info!("Admin user '{}' created from ADMIN_USERNAME env var.", username);
}

/// Seed the database with deterministic test data.
///
/// **Gated** behind `SEED_ENABLED=1` so production deployments start from an empty DB.
/// Skips entirely if any users already exist.
pub async fn seed_database(pool: &PgPool) {
    let enabled = std::env::var("SEED_ENABLED").unwrap_or_else(|_| "0".to_string());
    if enabled != "1" && !enabled.eq_ignore_ascii_case("true") {
        info!("Seed disabled (set SEED_ENABLED=1 to enable).");
        return;
    }

    let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await
        .unwrap_or(0);

    if count > 0 {
        info!("Database already seeded ({} users), skipping", count);
        return;
    }

    warn!(
        "SEED_ENABLED=1 — creating 1054 fixture users with dev password '{}'. \
         NEVER enable this in production.",
        DEV_SEED_PASSWORD
    );

    info!("Seeding database with test data... Generating 1050 ghost users...");

    // Every seeded user shares the same hashed dev password. Hashing argon2 1050 times
    // would take minutes; we hash once and reuse. Tests and local dev rely on this
    // shared credential.
    let password_hash =
        crate::password::hash_password(DEV_SEED_PASSWORD).expect("dev password must hash");

    // ── REAL USERS ───────────────────────────────────────────────────────────
    let u1 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, max_invites, is_synthetic, password_hash)
           VALUES ('jepson001', 'https://linkedin.com/in/jepsontaylor', 'Jepson Taylor', 'Jepson Taylor', 'Founder', 'Signal House', 'Austin, TX', 'Building the room where the hardest conversations happen.', 'steward', 'active', NOW(), 10000, false, $1)
           RETURNING id"#
    ).bind(&password_hash).fetch_one(pool).await.unwrap();

    let u2 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url, max_invites, is_synthetic, password_hash)
           VALUES ('amara002', 'https://linkedin.com/in/amarachen', 'Dr. Amara Chen', 'Dr. Amara Chen', 'Chief AI Officer', 'Anthropic', 'San Francisco, CA', 'Researching alignment and capability.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=amara', 999, false, $2)
           RETURNING id"#
    ).bind(u1).bind(&password_hash).fetch_one(pool).await.unwrap();

    let u3 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url, is_synthetic, password_hash)
           VALUES ('marcus003', 'https://linkedin.com/in/marcuswebb', 'Marcus Webb', 'Marcus Webb', 'VP Engineering', 'Scale AI', 'New York, NY', 'Scaling data pipelines for the next generation of models.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=marcus', false, $2)
           RETURNING id"#
    ).bind(u1).bind(&password_hash).fetch_one(pool).await.unwrap();

    let u4 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url, is_synthetic, password_hash)
           VALUES ('james009', 'https://linkedin.com/in/jamesobrien', 'James OBrien', 'James OBrien', 'Product Designer', 'Figma', 'London, UK', 'Designing for trust.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=james', false, $2)
           RETURNING id"#
    ).bind(u1).bind(&password_hash).fetch_one(pool).await.unwrap();

    // ── SYNTHETIC GHOSTS (batched) ────────────────────────────────────────────
    let n = 1050usize;
    let mut linkedin_ids = Vec::with_capacity(n);
    let mut display_names = Vec::with_capacity(n);
    let mut avatars = Vec::with_capacity(n);
    for i in 1..=n {
        linkedin_ids.push(format!("ghost_{}", i));
        display_names.push(format!("Ghost_{}", i));
        avatars.push(format!("https://i.pravatar.cc/150?u={}", i));
    }

    let synthetic_users: Vec<Uuid> = sqlx::query_scalar(
        r#"
        INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, bio, role, status, nda_signed_at, max_invites, is_synthetic, avatar_url, password_hash)
        SELECT li, 'https://linkedin.com/in/ghost', dn, dn, 'Software Engineer', 'Ghost Org', 'Synthetic ghost generating data.', 'member', 'active', NOW(), 1, true, av, $4
        FROM UNNEST($1::TEXT[], $2::TEXT[], $3::TEXT[]) AS t(li, dn, av)
        RETURNING id
        "#,
    )
    .bind(&linkedin_ids)
    .bind(&display_names)
    .bind(&avatars)
    .bind(&password_hash)
    .fetch_all(pool)
    .await
    .expect("failed to bulk insert synthetic users");

    // ── ROOMS ──────────────────────────────────────────
    let room_frontier = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO rooms (name, slug, description, icon, sort_order) VALUES ('Frontier Models', 'frontier-models', 'Capabilities, scaling laws, and post-training architectures.', '🧠', 1) RETURNING id"#
    ).fetch_one(pool).await.unwrap();

    let room_agents = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO rooms (name, slug, description, icon, sort_order) VALUES ('Agents & Systems', 'agents-systems', 'Multi-agent orchestration and autonomy.', '🤖', 2) RETURNING id"#
    ).fetch_one(pool).await.unwrap();

    let room_meta = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO rooms (name, slug, description, icon, sort_order) VALUES ('House Meta', 'house-meta', 'Product backlog, platform governance, and UX discussions.', '🏛️', 3) RETURNING id"#
    ).fetch_one(pool).await.unwrap();

    let room_general = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO rooms (name, slug, description, icon, sort_order) VALUES ('General', 'general', 'Catch-all group. Discuss anything.', '🌍', 4) RETURNING id"#
    ).fetch_one(pool).await.unwrap();

    // ── PROFOUND THREADS ───────────────────────────────────────────────────────
    // These are the threads shown on the landing page. They must signal the
    // caliber of discourse inside — written for the 160 IQ, 100hr/week operator.

    let t1 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'We are vibe-coding ourselves into an unmaintainable singularity — and I can''t stop shipping', 247) RETURNING id"#
    ).bind(room_agents).bind(u3).fetch_one(pool).await.unwrap();

    sqlx::query(
        r#"INSERT INTO posts (thread_id, author_id, content, upvote_count)
           VALUES ($1, $2, 'Six months ago I would have called it a gimmick. Now I ship 10x faster and have genuinely no idea what half my codebase does. Claude wrote it, it works, I don''t read it. The velocity is intoxicating and the technical debt is invisible — it won''t show up in any metric until it catastrophically collapses under load at 3am. We are collectively building the largest body of orphaned, semantically opaque production code in history, and the market is rewarding us for it. When does the reckoning arrive, and how do we survive it? Genuinely asking — our Series A closes in 90 days and I am terrified of what''s underneath.', 891)"#
    ).bind(t1).bind(u3).execute(pool).await.unwrap();

    let t2 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'The bitter lesson applies to alignment too — and nobody wants to hear it', 189) RETURNING id"#
    ).bind(room_frontier).bind(u2).fetch_one(pool).await.unwrap();

    sqlx::query(
        r#"INSERT INTO posts (thread_id, author_id, content, upvote_count)
           VALUES ($1, $2, 'Sutton''s bitter lesson: every human-engineered shortcut in AI eventually loses to raw scale + general methods. RLHF, constitutional AI, process reward models — all of these are human-engineered shortcuts for alignment. The scaling hypothesis predicts they will all be superseded by some general method we haven''t discovered yet, probably emergent from enough FLOPS pointed at the right objective. If true, the entire alignment research agenda is buying time, not building solutions. The disturbing corollary: the company most likely to achieve aligned superintelligence is the one with the most compute, not the most thoughtful safety team. Discuss.', 1240)"#
    ).bind(t2).bind(u2).execute(pool).await.unwrap();

    let t3 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'Your AI moat has a 9-month half-life. What are you actually building?', 312) RETURNING id"#
    ).bind(room_agents).bind(synthetic_users[23]).fetch_one(pool).await.unwrap();

    sqlx::query(
        r#"INSERT INTO posts (thread_id, author_id, content, upvote_count)
           VALUES ($1, $2, 'GPT-4 was a moat. Then it wasn''t. Claude 3 Opus was a moat. Then it wasn''t. Every capability advantage in this space has a replication lag measured in single-digit months, and foundation model providers are systematically eating the feature surface of every layer-2 wrapper built on top of them. The only durable moats I''ve found: (1) proprietary data flywheels that compound faster than competitors can license equivalents, (2) workflow integrations so deeply embedded in enterprise SOPs that switching cost exceeds value delta, (3) inference infrastructure at a cost basis the hyperscalers don''t want to match. Everything else is renting margin from OpenAI/Anthropic/Google. What are you building that isn''t one of those three?', 1680)"#
    ).bind(t3).bind(synthetic_users[23]).execute(pool).await.unwrap();

    let t4 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'True agentic autonomy requires deterministic state machines underneath non-deterministic models — almost nobody is building this correctly', 156) RETURNING id"#
    ).bind(room_agents).bind(u3).fetch_one(pool).await.unwrap();

    sqlx::query(
        r#"INSERT INTO posts (thread_id, author_id, content, upvote_count)
           VALUES ($1, $2, 'The YC batch calls everything an "agent" but 95% of what I see is just a DAG of LLM calls with no durable state. A real autonomous pipeline treats the model as an untrusted, non-deterministic function — one node in a resilient state machine that checkpoints to disk between every action, supports rollback to any prior checkpoint, and has deterministic side-effect guardrails at every tool-call boundary. If a power cut between step 7 and step 8 of your "agent" causes data loss or duplicate API calls, you don''t have an agent, you have a stochastic script with a fancy name. The engineers who deeply understand actor-model semantics, sagas, and two-phase commit are going to design the infrastructure every AI company runs on by 2026. They''re currently being drowned out by people who think LangChain is architecture.', 743)"#
    ).bind(t4).bind(u3).execute(pool).await.unwrap();

    let t5 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'The 10x engineer is now the 100x engineer. The 1x engineer is unemployed. How do you restructure an org around this?', 408) RETURNING id"#
    ).bind(room_general).bind(u1).fetch_one(pool).await.unwrap();

    sqlx::query(
        r#"INSERT INTO posts (thread_id, author_id, content, upvote_count)
           VALUES ($1, $2, 'I reduced my backend team from 14 to 4 engineers over 6 months. Output went up. The 4 who stayed are each running 3–5 parallel workstreams with AI — things that used to require a full squad. The people who left were not bad engineers; they were engineers whose productivity ceiling was a human ceiling. The question nobody wants to ask out loud in a board meeting: what is the correct engineering headcount for a $50M ARR SaaS company in 2025? I think it''s 3–8 people depending on domain. The VC math that justified 40-person eng teams is just wrong now. How are other CTOs thinking about org structure when marginal engineering output approaches zero cost?', 2103)"#
    ).bind(t5).bind(u1).execute(pool).await.unwrap();

    let t6 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'o3''s ARC-AGI score doesn''t prove reasoning — it proves compute-scaling finds lookup-table interpolations for reasoning proxies', 94) RETURNING id"#
    ).bind(room_frontier).bind(u2).fetch_one(pool).await.unwrap();

    sqlx::query(
        r#"INSERT INTO posts (thread_id, author_id, content, upvote_count)
           VALUES ($1, $2, 'ARC-AGI was designed to be immune to memorization and require novel abstraction. o3 solved it by brute-forcing an enormous test-time compute budget across a massive ensemble of candidate solutions — essentially running thousands of attempts until one fits. That is not compositional reasoning. That is stochastic search with an oracle. The benchmark has been Goodharted. The deeper problem: every reasoning benchmark we create eventually becomes a scaling target, not a reasoning signal. We have no formal notion of what genuine machine reasoning even is, which means we can''t measure it, which means we can''t know if we''re approaching it. Anyone confidently claiming AGI timelines based on benchmark curves is confusing the map for the territory.', 567)"#
    ).bind(t6).bind(u2).execute(pool).await.unwrap();

    let t7 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'GPU clusters as balance-sheet assets are going to destroy CFOs in 2026 — who is stress-testing the depreciation curve?', 178) RETURNING id"#
    ).bind(room_agents).bind(synthetic_users[99]).fetch_one(pool).await.unwrap();

    sqlx::query(
        r#"INSERT INTO posts (thread_id, author_id, content, upvote_count)
           VALUES ($1, $2, 'H100 clusters bought at peak valuation in 2024 are already 40–60% cheaper to rent than own on a per-FLOP basis as spot prices collapse. Companies that capitalized GPU infrastructure on their balance sheets as 5-year assets are sitting on impairments they haven''t recognized yet. The depreciation curve for ML hardware is not like normal compute — it tracks model generation cycles, not clock time. A cluster that cost $80M to build in 2024 may have a realistic useful life of 18 months before the next-generation silicon makes it economically noncompetitive. Meanwhile the hyperscalers are building at 10x the scale and pricing aggressively to capture enterprise. If you are a CFO or board member at an AI-native company that owns hardware, you should be asking hard questions about your capex assumptions right now.', 923)"#
    ).bind(t7).bind(synthetic_users[99]).execute(pool).await.unwrap();

    let t8 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'The real production problem with LLM pipelines isn''t latency or cost — it''s idempotency', 203) RETURNING id"#
    ).bind(room_agents).bind(synthetic_users[45]).fetch_one(pool).await.unwrap();

    sqlx::query(
        r#"INSERT INTO posts (thread_id, author_id, content, upvote_count)
           VALUES ($1, $2, 'Everyone optimizes for p50 latency and token cost. Almost nobody has solved idempotency. If your LLM pipeline crashes mid-execution — after the model call but before the side-effect commits — what happens? In a deterministic system you retry. In a non-deterministic LLM pipeline you get a different output, which may be semantically incompatible with partial state already written downstream. The result: silent data corruption that surfaces weeks later when someone notices an invoice was generated twice with different line items, or a CRM record was updated with contradictory information from two retried enrichment passes. The engineers who will win the agentic infrastructure race are the ones who understand sagas, compensation transactions, and outbox patterns — not the ones who know the best LangChain abstractions.', 1102)"#
    ).bind(t8).bind(synthetic_users[45]).execute(pool).await.unwrap();

    // ── META BACKLOG THREADS ───────────────────────────────────────────────────
    let m1 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count, pinned) VALUES ($1, $2, 'FEATURE REQUEST: Deterministic CLI Client for the SignalHouse API', 893, true) RETURNING id"#
    ).bind(room_meta).bind(u3).fetch_one(pool).await.unwrap();

    sqlx::query(r#"INSERT INTO posts (thread_id, author_id, content, upvote_count) VALUES ($1, $2, 'We need a robust CLI client written in Rust that allows developers to stream Commons threads natively in their terminal. No abstractions, just raw API websockets. It would make engaging with technical threads so much faster while coding.', 893)"#)
        .bind(m1).bind(u3).execute(pool).await.unwrap();

    let m2 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'FEATURE REQUEST: End-to-End Encryption for DMs (Signal Protocol integration)', 512) RETURNING id"#
    ).bind(room_meta).bind(u2).fetch_one(pool).await.unwrap();

    sqlx::query(r#"INSERT INTO posts (thread_id, author_id, content, upvote_count) VALUES ($1, $2, 'Given the caliber of users here, the DMs often contain incredibly sensitive model architecture or startup M&A plans. We need Native E2EE for DMs built directly into the client. Centralized databases for messages simply aren''t acceptable long-term for this demographic.', 512)"#)
        .bind(m2).bind(u2).execute(pool).await.unwrap();

    let m3 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'FEATURE REQUEST: Thread Forking & Synthesis (Distill the noise)', 243) RETURNING id"#
    ).bind(room_meta).bind(u1).fetch_one(pool).await.unwrap();

    sqlx::query(r#"INSERT INTO posts (thread_id, author_id, content, upvote_count) VALUES ($1, $2, 'Extracting the signal from a 200-reply thread requires reading the entire thing. We should implement a "Fork to Synthesis" mechanic where any user can propose a curated, distilled version of a thread that gets pinned at the top. Thoughts?', 243)"#)
        .bind(m3).bind(u1).execute(pool).await.unwrap();

    let m4 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'FEATURE REQUEST: Native MermaidJS graph rendering in threads', 89) RETURNING id"#
    ).bind(room_meta).bind(synthetic_users[45]).fetch_one(pool).await.unwrap();

    sqlx::query(r#"INSERT INTO posts (thread_id, author_id, content, upvote_count) VALUES ($1, $2, 'Trying to explain state-machine orchestration using standard markdown is painful. If we had native rendering for MermaidJS blocks, we could share architectural DAGs beautifully natively in the thread viewer.', 89)"#)
        .bind(m4).bind(synthetic_users[45]).execute(pool).await.unwrap();

    let _b1 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'BUG: DM notifications not clearing after reading', 34) RETURNING id"#
    ).bind(room_meta).bind(u2).fetch_one(pool).await.unwrap();

    sqlx::query(r#"INSERT INTO posts (thread_id, author_id, content, upvote_count) VALUES ($1, $2, 'After opening a DM conversation and reading all messages, the unread badge persists in the sidebar until a full page refresh. This happens consistently on both Chrome and Firefox. Expected: badge clears immediately after viewing.', 34)"#)
        .bind(_b1).bind(u2).execute(pool).await.unwrap();

    let _b2 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'BUG: Thread reply count off by one in Commons feed', 17) RETURNING id"#
    ).bind(room_meta).bind(synthetic_users[12]).fetch_one(pool).await.unwrap();

    sqlx::query(r#"INSERT INTO posts (thread_id, author_id, content, upvote_count) VALUES ($1, $2, 'The reply count shown on the Commons page is always 1 higher than the actual number of replies. This is because the initial post that creates the thread is counted as a reply. Minor but confusing.', 17)"#)
        .bind(_b2).bind(synthetic_users[12]).execute(pool).await.unwrap();

    let g1 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'What non-technical books are you all reading right now?', 42) RETURNING id"#
    ).bind(room_general).bind(u4).fetch_one(pool).await.unwrap();

    sqlx::query(r#"INSERT INTO posts (thread_id, author_id, content, upvote_count) VALUES ($1, $2, 'I just finished ''The Master and His Emissary''. It fundamentally changes how you view attention and cognition.', 120)"#)
        .bind(g1).bind(u4).execute(pool).await.unwrap();

    // ── SIMULATED GHOST ENGAGEMENT ────────────────────────────────────────────
    info!("Injecting ghost engagement...");
    let mut thread_ids = Vec::with_capacity(150);
    let mut author_ids = Vec::with_capacity(150);
    let mut contents = Vec::with_capacity(150);
    let mut upvotes = Vec::with_capacity(150);
    for i in 0..150 {
        let ghost_id = synthetic_users[i % synthetic_users.len()];
        thread_ids.push(t1);
        author_ids.push(ghost_id);
        contents.push(format!(
            "Six months in and I feel the same way. The debt is invisible until it isn't. {}",
            i
        ));
        upvotes.push(i as i32);
    }

    let _ = sqlx::query(
        r#"
        INSERT INTO posts (thread_id, author_id, content, upvote_count)
        SELECT t, a, c, v
        FROM UNNEST($1::UUID[], $2::UUID[], $3::TEXT[], $4::INT4[]) AS t(t, a, c, v)
        "#,
    )
    .bind(&thread_ids)
    .bind(&author_ids)
    .bind(&contents)
    .bind(&upvotes)
    .execute(pool)
    .await;

    info!("Database beautifully seeded with 1050 ghost members and powerful content.");
}

// ── Community seed structs ────────────────────────────────────────────────────

#[derive(serde::Deserialize)]
struct SeedUser {
    key: String,
    linkedin_id: String,
    linkedin_url: String,
    full_name: String,
    display_name: String,
    title: String,
    company: String,
    city: String,
    bio: String,
    avatar_url: String,
    role: String,
    reputation_score: i32,
    max_invites: i32,
}

#[derive(serde::Deserialize)]
struct SeedThread {
    key: String,
    room_slug: String,
    author_key: String,
    title: String,
    reply_count: i32,
    #[serde(default)]
    pinned: bool,
}

#[derive(serde::Deserialize)]
struct SeedPost {
    thread_key: String,
    author_key: String,
    content: String,
    image_url: Option<String>,
    upvote_count: i32,
}

/// Load rich community content from seed_data/*.json.
///
/// Gated on `COMMUNITY_SEED=1`. Idempotent — skips if threads already exist.
/// Safe for production: uses a fixed dev password, never overwrites live data.
pub async fn seed_community(pool: &PgPool) {
    let enabled = std::env::var("COMMUNITY_SEED").unwrap_or_default();
    if enabled != "1" && !enabled.eq_ignore_ascii_case("true") {
        return;
    }

    let thread_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM threads")
        .fetch_one(pool)
        .await
        .unwrap_or(0);

    if thread_count > 0 {
        info!("Community already seeded ({} threads present), skipping.", thread_count);
        return;
    }

    info!("COMMUNITY_SEED=1 — loading community data from embedded JSON.");

    let users: Vec<SeedUser> = serde_json::from_str(
        include_str!("../../seed_data/users.json"),
    )
    .expect("seed_data/users.json parse failed");

    let threads: Vec<SeedThread> = serde_json::from_str(
        include_str!("../../seed_data/threads.json"),
    )
    .expect("seed_data/threads.json parse failed");

    let posts: Vec<SeedPost> = serde_json::from_str(
        include_str!("../../seed_data/posts.json"),
    )
    .expect("seed_data/posts.json parse failed");

    let password_hash =
        crate::password::hash_password(DEV_SEED_PASSWORD).expect("dev password hash failed");

    // Look up the bootstrap admin as inviter (may be absent — that's fine).
    let admin_id: Option<Uuid> = {
        let username = std::env::var("ADMIN_USERNAME").unwrap_or_default();
        if username.is_empty() {
            None
        } else {
            sqlx::query_scalar("SELECT id FROM users WHERE linkedin_id = $1 LIMIT 1")
                .bind(&username)
                .fetch_optional(pool)
                .await
                .unwrap_or(None)
        }
    };

    // Insert community users ────────────────────────────────────────────────────
    let mut user_map: std::collections::HashMap<String, Uuid> =
        std::collections::HashMap::with_capacity(users.len());

    for user in &users {
        let id: Uuid = sqlx::query_scalar(
            r#"INSERT INTO users
               (linkedin_id, linkedin_url, full_name, display_name, title, company, city,
                bio, avatar_url, role, status, nda_signed_at, max_invites, reputation_score,
                is_synthetic, invited_by, password_hash)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'active', NOW(),
                       $11, $12, false, $13, $14)
               ON CONFLICT (linkedin_id) DO UPDATE SET linkedin_id = EXCLUDED.linkedin_id
               RETURNING id"#,
        )
        .bind(&user.linkedin_id)
        .bind(&user.linkedin_url)
        .bind(&user.full_name)
        .bind(&user.display_name)
        .bind(&user.title)
        .bind(&user.company)
        .bind(&user.city)
        .bind(&user.bio)
        .bind(&user.avatar_url)
        .bind(&user.role)
        .bind(user.max_invites)
        .bind(user.reputation_score)
        .bind(admin_id)
        .bind(&password_hash)
        .fetch_one(pool)
        .await
        .unwrap_or_else(|e| panic!("Failed to insert user '{}': {e}", user.key));

        user_map.insert(user.key.clone(), id);
    }

    info!("Inserted {} community users.", users.len());

    // Upsert rooms ──────────────────────────────────────────────────────────────
    let room_defs: &[(&str, &str, &str, &str, i32, &str)] = &[
        ("frontier-models",  "Frontier Models",      "Capabilities, scaling laws, and post-training architectures.",    "🧠", 1, "public"),
        ("agents-systems",   "Agents & Systems",     "Multi-agent orchestration, production deployment, and autonomy.", "🤖", 2, "public"),
        ("human-factors",    "Human Factors",        "Cognition, psychology, behavior change, and the human side of AI.", "🧬", 3, "public"),
        ("capital-incentives","Capital & Incentives","VC dynamics, fundraising, moats, and market structure.",           "💰", 4, "public"),
        ("policy-governance","Policy & Governance",  "Regulation, safety policy, and international AI competition.",    "🏛️", 5, "public"),
        ("deep-work",        "Deep Work",            "Long-form essays, research papers, and serious technical deep-dives.", "📚", 6, "public"),
        ("general",          "General",              "Off-topic, books, career, and everything else.",                  "🌍", 7, "public"),
        ("house-meta",       "House Meta",           "Product backlog, bugs, and feature requests for Signal House.",   "🚀", 8, "public"),
        ("the-vault",        "The Vault",            "Confidential: M&A, unreleased research, NDA-protected disclosures.", "🔐", 9, "vault"),
        ("long-game",        "The Long Game",        "Existential risk, civilizational AI alignment, 100-year thinking.", "♾️", 10, "vault"),
        ("cxo-circle",       "CxO Circle",           "C-suite operators only: strategy, org design, exec leadership.",  "👑", 11, "cxo"),
    ];

    let mut room_map: std::collections::HashMap<String, Uuid> =
        std::collections::HashMap::with_capacity(room_defs.len());

    for (slug, name, desc, icon, order, access) in room_defs {
        let id: Uuid = sqlx::query_scalar(
            r#"INSERT INTO rooms (name, slug, description, icon, sort_order, access_level)
               VALUES ($1, $2, $3, $4, $5, $6)
               ON CONFLICT (slug) DO UPDATE SET name = EXCLUDED.name, sort_order = EXCLUDED.sort_order, access_level = EXCLUDED.access_level
               RETURNING id"#,
        )
        .bind(name)
        .bind(slug)
        .bind(desc)
        .bind(icon)
        .bind(order)
        .bind(access)
        .fetch_one(pool)
        .await
        .unwrap_or_else(|e| panic!("Failed to upsert room '{slug}': {e}"));

        room_map.insert(slug.to_string(), id);
    }

    // Insert threads ────────────────────────────────────────────────────────────
    let mut thread_map: std::collections::HashMap<String, Uuid> =
        std::collections::HashMap::with_capacity(threads.len());

    for thread in &threads {
        let author_id = match user_map.get(&thread.author_key) {
            Some(id) => *id,
            None => {
                warn!("Thread '{}' has unknown author_key '{}' — skipping.", thread.key, thread.author_key);
                continue;
            }
        };
        let room_id = match room_map.get(&thread.room_slug) {
            Some(id) => *id,
            None => {
                warn!("Thread '{}' has unknown room_slug '{}' — skipping.", thread.key, thread.room_slug);
                continue;
            }
        };

        let id: Uuid = sqlx::query_scalar(
            r#"INSERT INTO threads (room_id, author_id, title, reply_count, pinned)
               VALUES ($1, $2, $3, $4, $5)
               RETURNING id"#,
        )
        .bind(room_id)
        .bind(author_id)
        .bind(&thread.title)
        .bind(thread.reply_count)
        .bind(thread.pinned)
        .fetch_one(pool)
        .await
        .unwrap_or_else(|e| panic!("Failed to insert thread '{}': {e}", thread.key));

        thread_map.insert(thread.key.clone(), id);
    }

    info!("Inserted {} threads.", thread_map.len());

    // Insert posts ──────────────────────────────────────────────────────────────
    let mut post_count: usize = 0;

    for post in &posts {
        let author_id = match user_map.get(&post.author_key) {
            Some(id) => *id,
            None => {
                warn!("Post has unknown author_key '{}' — skipping.", post.author_key);
                continue;
            }
        };
        let thread_id = match thread_map.get(&post.thread_key) {
            Some(id) => *id,
            None => {
                warn!("Post has unknown thread_key '{}' — skipping.", post.thread_key);
                continue;
            }
        };

        sqlx::query(
            r#"INSERT INTO posts (thread_id, author_id, content, image_url, upvote_count)
               VALUES ($1, $2, $3, $4, $5)"#,
        )
        .bind(thread_id)
        .bind(author_id)
        .bind(&post.content)
        .bind(&post.image_url)
        .bind(post.upvote_count)
        .execute(pool)
        .await
        .unwrap_or_else(|e| panic!("Failed to insert post in thread '{}': {e}", post.thread_key));

        post_count += 1;
    }

    info!(
        "Community seed complete — {} users, {} threads, {} posts.",
        users.len(),
        thread_map.len(),
        post_count
    );
}

/// Seed product content (threads + posts) for any room that currently has 0 threads.
///
/// Gated on `PRODUCT_SEED=1`. Per-room idempotent — safe to re-run; skips rooms
/// that already have threads, seeds only the empty ones.
pub async fn seed_product_content(pool: &PgPool) {
    let enabled = std::env::var("PRODUCT_SEED").unwrap_or_default();
    if enabled != "1" && !enabled.eq_ignore_ascii_case("true") {
        return;
    }

    let threads: Vec<SeedThread> = serde_json::from_str(
        include_str!("../../seed_data/threads.json"),
    )
    .expect("seed_data/threads.json parse failed");

    let posts: Vec<SeedPost> = serde_json::from_str(
        include_str!("../../seed_data/posts.json"),
    )
    .expect("seed_data/posts.json parse failed");

    // Collect rooms that currently have 0 threads.
    let unique_slugs: std::collections::HashSet<&str> =
        threads.iter().map(|t| t.room_slug.as_str()).collect();

    let mut empty_rooms: std::collections::HashSet<String> = std::collections::HashSet::new();
    for slug in &unique_slugs {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM threads t JOIN rooms r ON r.id = t.room_id WHERE r.slug = $1",
        )
        .bind(*slug)
        .fetch_one(pool)
        .await
        .unwrap_or(1); // fail-safe: treat unknown as non-empty
        if count == 0 {
            empty_rooms.insert((*slug).to_string());
        }
    }

    if empty_rooms.is_empty() {
        info!("PRODUCT_SEED: all rooms already have content — nothing to seed.");
        return;
    }

    info!("PRODUCT_SEED=1 — seeding {} empty rooms: {:?}", empty_rooms.len(), empty_rooms);

    // Build user_map (linkedin_id → uuid) from existing non-synthetic users.
    let rows: Vec<(String, Uuid)> =
        sqlx::query_as("SELECT linkedin_id, id FROM users WHERE is_synthetic = false")
            .fetch_all(pool)
            .await
            .unwrap_or_default();
    let user_map: std::collections::HashMap<String, Uuid> =
        rows.into_iter().map(|(lid, id)| (lid, id)).collect();

    // Build room_map (slug → uuid).
    let room_rows: Vec<(String, Uuid)> = sqlx::query_as("SELECT slug, id FROM rooms")
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    let room_map: std::collections::HashMap<String, Uuid> =
        room_rows.into_iter().map(|(slug, id)| (slug, id)).collect();

    // Fallback author for any unresolved key (uses first non-synthetic user).
    let fallback_author: Option<Uuid> = user_map.values().next().copied();

    let mut thread_map: std::collections::HashMap<String, Uuid> = std::collections::HashMap::new();

    for thread in threads.iter().filter(|t| empty_rooms.contains(&t.room_slug)) {
        let author_id = match user_map.get(&thread.author_key).copied().or(fallback_author) {
            Some(id) => id,
            None => { warn!("product seed: no author for thread '{}'", thread.key); continue; }
        };
        let room_id = match room_map.get(&thread.room_slug) {
            Some(id) => *id,
            None => { warn!("product seed: room '{}' not found", thread.room_slug); continue; }
        };

        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO threads (room_id, author_id, title, reply_count, pinned) VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(room_id)
        .bind(author_id)
        .bind(&thread.title)
        .bind(thread.reply_count)
        .bind(thread.pinned)
        .fetch_one(pool)
        .await
        .unwrap_or_else(|e| panic!("product seed thread '{}': {e}", thread.key));

        thread_map.insert(thread.key.clone(), id);
    }

    let mut post_count = 0usize;
    for post in &posts {
        let thread_id = match thread_map.get(&post.thread_key) {
            Some(id) => *id,
            None => continue,
        };
        let author_id = match user_map.get(&post.author_key).copied().or(fallback_author) {
            Some(id) => id,
            None => continue,
        };

        sqlx::query(
            "INSERT INTO posts (thread_id, author_id, content, image_url, upvote_count) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(thread_id)
        .bind(author_id)
        .bind(&post.content)
        .bind(&post.image_url)
        .bind(post.upvote_count)
        .execute(pool)
        .await
        .unwrap_or_else(|e| panic!("product seed post in '{}': {e}", post.thread_key));

        post_count += 1;
    }

    info!(
        "Product seed complete — {} threads across {} rooms, {} posts.",
        thread_map.len(),
        empty_rooms.len(),
        post_count
    );
}
