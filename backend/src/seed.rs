use sqlx::PgPool;
use tracing::{info, warn};
use uuid::Uuid;

/// Password used for every seeded account. Documented in README_DEPLOY so developers know
/// how to log in as jepson001/amara002/... locally. Never reachable in production because
/// the whole seed is gated behind SEED_ENABLED=1.
const DEV_SEED_PASSWORD: &str = "dev-password-123";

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
    // Build three parallel arrays and unnest them in a single INSERT. ~1 round trip total.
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

    // ── PROFOUND THREADS ───────────────────────────
    let t1 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'The illusion of reasoning: Why recurrent self-attention won''t solve systemic logic jumps', 54) RETURNING id"#
    ).bind(room_frontier).bind(u2).fetch_one(pool).await.unwrap();

    sqlx::query(
        r#"INSERT INTO posts (thread_id, author_id, content, upvote_count)
           VALUES ($1, $2, 'We are hitting a plateau in zero-shot logical adherence. While chain-of-thought bridges the inferential gap across tokens, the foundational autoregressive objective mathematically guarantees an eventual hallucinated path-collapse over long horizons (O(N^2) attention dilution). Has anyone had success dynamically penalizing perplexity gradients during inference? Everyone seems to just push the context window larger instead of solving the decay.', 150)"#
    ).bind(t1).bind(u2).execute(pool).await.unwrap();

    let t2 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'Stop building wrappers. True agency requires a dedicated state-machine orchestration layer.', 112) RETURNING id"#
    ).bind(room_agents).bind(u3).fetch_one(pool).await.unwrap();

    sqlx::query(
        r#"INSERT INTO posts (thread_id, author_id, content, upvote_count)
           VALUES ($1, $2, 'Most of the YC batch right now is simply chaining LLM outputs and calling it an "Agent". That''s just a DAG. A true autonomous pipeline needs a resilient state-machine embedded underneath, treating the model merely as an untrusted non-deterministic function. You need checkpointing, rollback, and deterministic guardrails. If you aren''t writing state to disk between steps, you don''t have an agent, you have a stochastic script.', 350)"#
    ).bind(t2).bind(u3).execute(pool).await.unwrap();

    let t3 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'RLHF is a local minima for alignment (and safety)', 205) RETURNING id"#
    ).bind(room_frontier).bind(u2).fetch_one(pool).await.unwrap();

    sqlx::query(
        r#"INSERT INTO posts (thread_id, author_id, content, upvote_count)
           VALUES ($1, $2, 'RLHF functionally acts as a regularization term that forces models to output sycophantic, hedged responses rather than true safety constraint adherence. We are essentially lobotomizing capability to appease a reward model trained by underpaid crowdsourced workers. If we don''t move to representation engineering or constitutional adversarial training native to the loss function, the alignment tax will break the intelligence ceiling.', 892)"#
    ).bind(t3).bind(synthetic_users[99]).execute(pool).await.unwrap();

    let t4 = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'The economics of 1M context windows fundamentally kills RAG startups', 87) RETURNING id"#
    ).bind(room_agents).bind(synthetic_users[23]).fetch_one(pool).await.unwrap();

    sqlx::query(
        r#"INSERT INTO posts (thread_id, author_id, content, upvote_count)
           VALUES ($1, $2, 'Why generate complex semantic chunking pipelines, maintain vector databases, and tune retrieval algorithms when you can just prompt Google''s 1.5 Pro or Anthropic''s Opus with the entire 1M token corpus directly? The latency overhead of vector lookups is fast becoming overshadowed by native model caching mechanisms. RAG as a startup is dead; RAG as a feature of the model layer is inevitable.', 410)"#
    ).bind(t4).bind(synthetic_users[23]).execute(pool).await.unwrap();

    // ── META BACKLOG THREADS ───────────────────────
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

    // ── SIMULATED GHOST ENGAGEMENT ───────────────────────────────────────────
    // Was 150 round trips. Now batched into one multi-row INSERT.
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
            "Agreed. The scaling laws for synthetic memory break down here. The logic gap {}",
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
