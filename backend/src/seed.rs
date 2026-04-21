use sqlx::PgPool;
use tracing::info;

pub async fn seed_database(pool: &PgPool) {
    // Check if already seeded
    let count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await
        .unwrap_or(0);

    if count > 0 {
        info!("Database already seeded ({} users), skipping", count);
        return;
    }

    info!("Seeding database with test data...");

    // ── Users ──────────────────────────────────────
    // User 1: Founder (steward)
    let u1 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, max_invites)
           VALUES ('jepson001', 'https://linkedin.com/in/jepsontaylor', 'Jepson Taylor', 'Jepson Taylor', 'Founder', 'Signal House', 'Austin, TX', 'Building the room where the hardest conversations happen.', 'steward', 'active', NOW(), 100)
           RETURNING id"#
    ).fetch_one(pool).await.unwrap();

    // User 2
    let u2 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('amara002', 'https://linkedin.com/in/amarachen', 'Dr. Amara Chen', 'Dr. Amara Chen', 'Chief AI Officer', 'Anthropic', 'San Francisco, CA', 'Researching alignment and capability. Previously DeepMind.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=amara')
           RETURNING id"#
    ).bind(u1).fetch_one(pool).await.unwrap();

    // User 3
    let u3 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('marcus003', 'https://linkedin.com/in/marcuswebb', 'Marcus Webb', 'Marcus Webb', 'VP Engineering', 'Scale AI', 'New York, NY', 'Scaling data pipelines for the next generation of models.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=marcus')
           RETURNING id"#
    ).bind(u1).fetch_one(pool).await.unwrap();

    // User 4
    let u4 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('lena004', 'https://linkedin.com/in/lenavasquez', 'Lena Vasquez', 'Lena Vasquez', 'Head of AI Safety', 'Google DeepMind', 'London, UK', 'Red-teaming models and building safety evaluations.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=lena')
           RETURNING id"#
    ).bind(u1).fetch_one(pool).await.unwrap();

    // User 5 (anonymous)
    let u5 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, anonymous_name, is_anonymous, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('raj005', 'https://linkedin.com/in/rajpatel', 'Raj Patel', 'Raj Patel', 'ghost_architect', true, 'Sr. ML Engineer', 'OpenAI', 'San Francisco, CA', 'Building agent infrastructure. Speaking candidly under alias.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=raj')
           RETURNING id"#
    ).bind(u2).fetch_one(pool).await.unwrap();

    // User 6
    let u6 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('sophia006', 'https://linkedin.com/in/sophiakim', 'Sophia Kim', 'Sophia Kim', 'Product Lead, AI', 'Stripe', 'Seattle, WA', 'Shipping AI-powered fraud detection at scale.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=sophia')
           RETURNING id"#
    ).bind(u2).fetch_one(pool).await.unwrap();

    // User 7 (psychology / shaper)
    let u7 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('elise007', 'https://linkedin.com/in/elisemoreau', 'Dr. Elise Moreau', 'Dr. Elise Moreau', 'Cognitive Psychologist', 'Stanford University', 'Palo Alto, CA', 'Studying how humans form trust with AI systems.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=elise')
           RETURNING id"#
    ).bind(u1).fetch_one(pool).await.unwrap();

    // User 8 (author)
    let u8 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('david008', 'https://linkedin.com/in/davidnakamura', 'David Nakamura', 'David Nakamura', 'Author & Sensemaker', 'Independent', 'Portland, OR', 'Writing about consciousness, AI, and what makes us human.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=david')
           RETURNING id"#
    ).bind(u7).fetch_one(pool).await.unwrap();

    // User 9 (CTO)
    let u9 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('james009', 'https://linkedin.com/in/jamesobrien', 'James O''Brien', 'James O''Brien', 'CTO', 'Nexus AI (Series B)', 'Austin, TX', 'Building autonomous coding agents. 3rd startup.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=james')
           RETURNING id"#
    ).bind(u1).fetch_one(pool).await.unwrap();

    // User 10 (security)
    let u10 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('chen010', 'https://linkedin.com/in/chenwei', 'Chen Wei', 'Chen Wei', 'AI Security Lead', 'Meta AI', 'Menlo Park, CA', 'Adversarial ML, prompt injection defenses, model security.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=chen')
           RETURNING id"#
    ).bind(u4).fetch_one(pool).await.unwrap();

    // User 11 (talent)
    let u11 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('aisha011', 'https://linkedin.com/in/aishamohammed', 'Aisha Mohammed', 'Aisha Mohammed', 'Head of Talent', 'Cohere', 'Toronto, CA', 'Building AI teams that ship. Previously Google Brain recruiting.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=aisha')
           RETURNING id"#
    ).bind(u3).fetch_one(pool).await.unwrap();

    // User 12 (design)
    let u12 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('elena012', 'https://linkedin.com/in/elenarossi', 'Elena Rossi', 'Elena Rossi', 'Design Director, AI', 'Figma', 'San Francisco, CA', 'Designing AI-native creation tools. Obsessed with latency.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=elena')
           RETURNING id"#
    ).bind(u6).fetch_one(pool).await.unwrap();

    // User 13 (enterprise)
    let u13 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('sarah013', 'https://linkedin.com/in/sarahlin', 'Sarah Lin', 'Sarah Lin', 'Enterprise AI Lead', 'Microsoft', 'Redmond, WA', 'Deploying Copilot across Fortune 500. Lessons learned the hard way.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=sarah')
           RETURNING id"#
    ).bind(u3).fetch_one(pool).await.unwrap();

    // User 14 — BAD ACTOR (will be flagged)
    let u14 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('bad014', 'https://linkedin.com/in/chaddington', 'Chad Dington', 'Chad Dington', 'AI Consultant', 'ShillCorp', 'Miami, FL', 'Helping companies leverage AI synergies for maximum ROI disruption.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=chad')
           RETURNING id"#
    ).bind(u9).fetch_one(pool).await.unwrap();

    // User 15 (researcher)
    let _u15 = sqlx::query_scalar::<_, uuid::Uuid>(
        r#"INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, title, company, city, bio, role, status, nda_signed_at, invited_by, avatar_url)
           VALUES ('yuki015', 'https://linkedin.com/in/yukitanaka', 'Yuki Tanaka', 'Yuki Tanaka', 'Research Scientist', 'RIKEN', 'Tokyo, Japan', 'Neuroscience-inspired architectures for better reasoning.', 'member', 'active', NOW(), $1, 'https://i.pravatar.cc/150?u=yuki')
           RETURNING id"#
    ).bind(u2).fetch_one(pool).await.unwrap();

    // ── Rooms ──────────────────────────────────────
    let r1 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO rooms (name, slug, description, icon, sort_order) VALUES ('Frontier Models', 'frontier-models', 'LLMs, multimodal models, architectures, scaling laws.', '🧠', 1) RETURNING id"
    ).fetch_one(pool).await.unwrap();

    let r2 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO rooms (name, slug, description, icon, sort_order) VALUES ('Agents & Systems', 'agents-systems', 'Multi-agent orchestration, tool use, autonomous workflows.', '🤖', 2) RETURNING id"
    ).fetch_one(pool).await.unwrap();

    let r3 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO rooms (name, slug, description, icon, sort_order) VALUES ('AI Security', 'ai-security', 'Red teaming, prompt injection, model safety, adversarial ML.', '🔒', 3) RETURNING id"
    ).fetch_one(pool).await.unwrap();

    let r4 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO rooms (name, slug, description, icon, sort_order) VALUES ('Product & UX', 'product-ux', 'Shipping AI products, design patterns, user research.', '🎨', 4) RETURNING id"
    ).fetch_one(pool).await.unwrap();

    let r5 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO rooms (name, slug, description, icon, sort_order) VALUES ('Enterprise AI', 'enterprise-ai', 'Deploying AI at scale in organizations. War stories welcome.', '🏢', 5) RETURNING id"
    ).fetch_one(pool).await.unwrap();

    let r6 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO rooms (name, slug, description, icon, sort_order) VALUES ('Psychology & Cognition', 'psychology', 'How humans think, decide, and relate to AI systems.', '🧪', 6) RETURNING id"
    ).fetch_one(pool).await.unwrap();

    let r7 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO rooms (name, slug, description, icon, sort_order) VALUES ('Books & Ideas', 'books-ideas', 'What are you reading? What shaped your thinking?', '📚', 7) RETURNING id"
    ).fetch_one(pool).await.unwrap();

    let r8 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO rooms (name, slug, description, icon, sort_order) VALUES ('Inner Game', 'inner-game', 'Leadership, focus, energy, relationships, staying human.', '🎯', 8) RETURNING id"
    ).fetch_one(pool).await.unwrap();

    // ── Threads & Posts ────────────────────────────

    // Thread 1: Frontier Models
    let t1 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'Is anyone actually shipping multi-agent orchestration to production?', 4) RETURNING id"
    ).bind(r1).bind(u5).fetch_one(pool).await.unwrap();

    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t1).bind(u5).bind("We've been experimenting with multi-agent setups for code generation — one agent plans, one writes, one reviews. Works great in demos, but production reliability is terrible. Failure modes are unpredictable. Anyone actually shipping this pattern?")
        .execute(pool).await.ok();
    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t1).bind(u9).bind("We tried this at Nexus. Rolled it back after 72 hours. The review agent kept getting confused by the planning agent's context window. Ended up with a single agent + structured output. Much more reliable.")
        .execute(pool).await.ok();
    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t1).bind(u2).bind("The key insight we found: multi-agent works when agents have very narrow, well-defined roles and share state through a structured artifact (not conversation). Think assembly line, not committee.")
        .execute(pool).await.ok();
    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t1).bind(u6).bind("From a product perspective, the latency hit is what kills it. Users wait 2-3 seconds for a single agent. Multi-agent pushes that to 8-15 seconds. We lost 40% of sessions.")
        .execute(pool).await.ok();

    // Thread 2: AI Security
    let t2 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'Our AI safety audit missed a prompt injection vector — postmortem', 3) RETURNING id"
    ).bind(r3).bind(u10).fetch_one(pool).await.unwrap();

    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t2).bind(u10).bind("We ran a full red-team exercise on our customer-facing chatbot. Thought we were solid. Two days after launch, someone embedded instructions in a base64-encoded image caption. The model decoded and followed them. Our filter didn't check multimodal inputs at all. Sharing this so others don't make the same mistake.")
        .execute(pool).await.ok();
    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t2).bind(u4).bind("This is exactly the class of vulnerability we keep warning about. The attack surface for multimodal models is dramatically larger than text-only. We published a framework for this — happy to share privately.")
        .execute(pool).await.ok();
    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t2).bind(u5).bind("Were you using any kind of input sanitization layer before the model? We've been building a pre-processing pipeline that converts all inputs to a canonical text representation before feeding to the LLM.")
        .execute(pool).await.ok();

    // Thread 3: Product & UX
    let t3 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'I changed my mind: RAG is better than fine-tuning for enterprise', 3) RETURNING id"
    ).bind(r4).bind(u13).fetch_one(pool).await.unwrap();

    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t3).bind(u13).bind("Six months ago I was all-in on fine-tuning for our enterprise Copilot. Custom model per customer. It was a nightmare — data pipelines, retraining schedules, model drift, compliance issues. Switched to RAG with chunked document retrieval + reranking. 90% of the quality, 10% of the operational headache. I was wrong.")
        .execute(pool).await.ok();
    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t3).bind(u12).bind("From a design perspective, the RAG approach also lets you show source citations in the UI, which massively increases user trust. We saw a 60% increase in feature adoption after adding citations.")
        .execute(pool).await.ok();
    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t3).bind(u9).bind("Depends on the use case. For code generation where you need the model to deeply understand your codebase style, fine-tuning is still king. For knowledge Q&A, RAG wins hands down.")
        .execute(pool).await.ok();

    // Thread 4: Psychology
    let t4 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'The cognitive load problem nobody''s talking about', 2) RETURNING id"
    ).bind(r6).bind(u7).fetch_one(pool).await.unwrap();

    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t4).bind(u7).bind("I'm studying CxO adoption patterns of AI tools. The #1 barrier isn't trust or accuracy — it's cognitive load. Executives have to context-switch into a new mental model to use AI effectively. The tools that are winning are invisible ones — the ones that reduce decisions rather than add them. Anyone else seeing this pattern?")
        .execute(pool).await.ok();
    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t4).bind(u8).bind("This mirrors what I've been writing about — the paradox of choice in AI. More capability = more decisions = more fatigue. The best AI should feel like good intuition, not a new tool to learn.")
        .execute(pool).await.ok();

    // Thread 5: Inner Game
    let t5 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, 'How do you stay grounded when the field moves this fast?', 3) RETURNING id"
    ).bind(r8).bind(u1).fetch_one(pool).await.unwrap();

    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t5).bind(u1).bind("Honest question. Every week there's a new model that changes the calculus. I find myself oscillating between excitement and existential dread. What practices or mental models help you stay focused on what matters?")
        .execute(pool).await.ok();
    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t5).bind(u7).bind("From a psychological perspective: anchor on your values and the problems you care about, not the tools. Tools change weekly. The problems you're solving shouldn't. Also — limit your news intake to 30 minutes/day. Constant novelty-seeking is a dopamine trap.")
        .execute(pool).await.ok();
    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(t5).bind(u9).bind("I do a weekly 'what actually matters' review. Write down the 3 things that would make the biggest difference this week. If a new model release doesn't affect those 3 things, I ignore it. Works 90% of the time.")
        .execute(pool).await.ok();

    // Thread 6: Agents (by bad actor — salesy)
    let _t6 = sqlx::query_scalar::<_, uuid::Uuid>(
        "INSERT INTO threads (room_id, author_id, title, reply_count) VALUES ($1, $2, '🚀 10x Your Agent Pipeline with Our New Framework!!', 0) RETURNING id"
    ).bind(r2).bind(u14).fetch_one(pool).await.unwrap();

    sqlx::query("INSERT INTO posts (thread_id, author_id, content) VALUES ($1, $2, $3)")
        .bind(_t6).bind(u14).bind("Hey everyone! Just launched AgentMaxx Pro — the ULTIMATE agent orchestration framework. 50% off for Signal House members! DM me for a demo. This is going to DISRUPT everything. 🔥🔥🔥")
        .execute(pool).await.ok();

    // ── Pending invitations (for testing signup flow) ──
    sqlx::query("INSERT INTO invitations (inviter_id, code) VALUES ($1, 'testcode1')")
        .bind(u1).execute(pool).await.ok();
    sqlx::query("INSERT INTO invitations (inviter_id, code) VALUES ($1, 'testcode2')")
        .bind(u2).execute(pool).await.ok();
    sqlx::query("INSERT INTO invitations (inviter_id, code) VALUES ($1, 'testcode3')")
        .bind(u9).execute(pool).await.ok();

    // ── Flags against bad actor ──
    sqlx::query("INSERT INTO flags (reporter_id, target_id, reason, detail) VALUES ($1, $2, 'spammy', 'Posting promotional content, DM-ing everyone about their product')")
        .bind(u5).bind(u14).execute(pool).await.ok();
    sqlx::query("INSERT INTO flags (reporter_id, target_id, reason, detail) VALUES ($1, $2, 'stealth_vendor', 'This person is clearly here to sell, not contribute')")
        .bind(u2).bind(u14).execute(pool).await.ok();

    // ── DMs ──
    sqlx::query("INSERT INTO direct_messages (sender_id, recipient_id, content) VALUES ($1, $2, 'Hey Amara — loved your point about structured artifacts in multi-agent. Can we dig deeper? I have some data from our deployment.')")
        .bind(u5).bind(u2).execute(pool).await.ok();
    sqlx::query("INSERT INTO direct_messages (sender_id, recipient_id, content) VALUES ($1, $2, 'Absolutely. Let''s set up a call this week. I''ll share our internal benchmarks too.')")
        .bind(u2).bind(u5).execute(pool).await.ok();

    info!("✅ Seeded: 15 users, 8 rooms, 6 threads, 20+ posts, 3 invites, 2 flags, 2 DMs");
}
