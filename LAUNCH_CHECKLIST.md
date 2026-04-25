# Signal House — Launch Readiness Checklist

**As of 2026-04-23.** Generated after the round-5 coverage pass. Items are grouped by how much they block a safe public launch.

Legend: 🛑 blocker · ⚠️ high risk · 🔧 medium · ✨ nice-to-have

---

## 🛑 Absolute blockers — don't onboard real users until these are fixed

### 1. **Authentication is a mock**

`POST /api/auth/login` accepts a bare `linkedin_id` string and returns a 30-day JWT. **Anyone can sign in as anyone by typing that user's LinkedIn handle into the sign-in modal.** There is no password, no OAuth, no email verification, no magic link, no ownership proof of any kind.

This is *the* blocker. Even one malicious user who knows `jepson001` takes over the Steward account.

**Options (pick one, then I can implement):**

- **Sign in with LinkedIn (OAuth 2.0)** — most on-brand. Requires a LinkedIn app in the LinkedIn Developer portal + OAuth redirect handling. ~300 LoC backend + new signup flow.
- **Email magic link** — skip LinkedIn entirely, require working email. Needs SMTP provider (Resend/Postmark/SES). ~200 LoC + email template.
- **Passwordless WebAuthn / passkeys** — future-proof, no passwords, no emails. Harder to set up (~400 LoC + browser prompts).
- **Password + email verification** — old-school but well-understood. ~250 LoC + argon2 + SMTP.

All four require an email column on `users` (currently missing). All four require an email-verification flow.

### 2. **Seed creates 1050 fake users + a hardcoded Jepson Taylor steward on every fresh DB**

`backend/src/seed.rs` inserts `jepson001` as `role='steward'` and 1050 ghost users on boot. In production that means your real user directory has 1050 fake "Ghost_N" members alongside real ones, and the steward account is pre-provisioned with no auth.

**Fix:**

- Gate seeding behind `SEED_ENABLED=1` env var (default off).
- Move synthetic data to `backend/migrations/seed/dev_fixtures.sql` applied only in dev.
- Create the first steward through the *real* auth flow (the person who sets up the first invite code claims it → steward role).

### 3. **No email verification, no password reset**

Because there's no real auth. The signup form collects `linkedin_url` + `full_name` and you're in — no proof that you own either. Someone can sign up as "Elon Musk" pasting the real Elon LinkedIn URL.

Rolls into #1 — whichever auth method you pick must include ownership proof.

### 4. **No production deployment artefacts**

- No `Dockerfile` for the backend (you have 2 `[[bin]]` targets; each should produce an image or both in one).
- No `Dockerfile` for the frontend (or a nginx/caddy config that serves the SPA and proxies `/api/*` to the backend).
- `docker-compose.yml` only runs Postgres. No `backend`, no `frontend` service, no network between them.
- No CI config (`.github/workflows/*.yml` missing).
- No `.env.example` listing the ~12 env vars the code now reads.

You can't `docker compose up -d` this into any cloud today.

### 5. **No HTTPS enforcement at the app layer**

Cookies are set with `Secure` only when `COOKIE_SECURE=1`. If you forget to set that env var in production, the session cookie ships over HTTP. There's no HSTS header (`Strict-Transport-Security`) so first-time visitors can land on http:// and stay there.

**Fix:** always set `COOKIE_SECURE=1` in prod and add HSTS header with `max-age=63072000; includeSubDomains; preload`.

### 6. **No rate limit on unauthenticated endpoints**

`ratelimit.rs` is wired into `AuthUser::from_request_parts` — which means `POST /api/auth/login`, `POST /api/auth/signup`, and `GET /api/invites/:code` have **zero** rate limiting. An attacker can enumerate LinkedIn handles at 10k req/sec.

**Fix:** IP-based bucket on the login/signup/validate-invite paths. Straightforward addition to the existing limiter.

---

## ⚠️ High — you'll regret shipping without these

### 7. **Avatar URLs are unrestricted**

Any member can set `avatar_url = "https://attacker.example.com/pixel.gif"`. Every viewer loads it. That's:

- A tracking pixel (privacy violation for members).
- A potential CSRF reconnaissance channel (login cookies are HttpOnly + SameSite=Strict, so actual CSRF is blocked, but the request pattern is still leaked).
- A potential resource-exhaustion vector (serve a 500MB image).

**Fix options:** allowlist of domains (LinkedIn, Gravatar, your own avatar service), proxy images through a CDN, or host your own avatar upload with file-size limits.

### 8. **CORS origins default to localhost**

`FRONTEND_ORIGIN` env var defaults to `http://localhost:5173,http://127.0.0.1:5173`. If unset in prod, your production frontend can't reach the API.

**Fix:** document in deployment README; panic at startup if `FRONTEND_ORIGIN` is unset in release builds (similar to `JWT_SECRET` enforcement).

### 9. **Health check doesn't check the DB**

```rust
.route("/api/health", get(|| async { "SignalHouse API running" }))
```

Returns OK even if Postgres is down. Load balancers will keep routing traffic to a broken pod.

**Fix:** simple `SELECT 1` against the pool, return 503 if it fails.

### 10. **No graceful shutdown**

`axum::serve(listener, app).await.unwrap()` — on SIGTERM the process dies and kills every in-flight request. A user mid-POST loses their data.

**Fix:** wire `axum_server::Handle` or a tokio signal listener, give in-flight requests ~30s to drain.

### 11. **No observability**

- Logs go to stderr as unstructured text via `tracing_subscriber::fmt::init()`. No JSON for log aggregators.
- No metrics (Prometheus `/metrics` endpoint, no counters/histograms).
- No error reporting (Sentry or similar).

You'll be debugging production issues from journald.

**Fix:**
- Swap in `tracing_subscriber::fmt().json()` for prod formatter.
- Add `tracing_opentelemetry` + a `/metrics` endpoint with `tower-http::metrics`.
- Wire `@sentry/browser` on the frontend and `sentry` crate on the backend.

### 12. **GDPR: no data export, no data deletion**

Suspend/restore isn't the same as deletion. Under GDPR, a EU user can request:
- **Right to access** — machine-readable dump of all their data.
- **Right to erasure** — permanent deletion.

We have neither. The suspended user's posts, DMs, flags, and tokens all stay.

**Fix:** two new endpoints:
- `GET /api/users/me/export` — returns a JSON bundle of everything.
- `DELETE /api/users/me` — cascades through the schema (the `ON DELETE CASCADE` from migration 0005 already sets this up; just need the handler).

### 13. **No privacy policy, no terms of service**

LandingPage has no footer links to either. Required by most jurisdictions; strictly required for EU users.

**Fix:** two markdown files served at `/privacy` and `/terms`. Your lawyer writes the text.

### 14. **No account lockout / brute-force defence**

Even with real auth added, no limit on failed login attempts per account. Credential stuffing will work.

**Fix:** track `failed_login_count` + `locked_until` on the user row; lock the account for 15 min after 5 failures.

### 15. **Cookie `Secure` defaults off**

Set `COOKIE_SECURE=1` in all prod env blocks. Document this.

---

## 🔧 Medium — can wait a week or two past launch

### 16. **Migration 0001 isn't `IF NOT EXISTS`**

Can't re-apply on an existing DB via `RUN_MIGRATIONS=1`. Not a real issue — migrations are append-only in production anyway — but worth making them idempotent.

### 17. **Content moderation is thin**

Sentinel Hub shows a list of users with suspend/restore, but:

- No queue view of flagged posts.
- No auto-moderation for obvious spam (all-caps, link-heavy, etc.).
- No "this user has been flagged N times by N distinct reporters."

Fine for MVP with a small steward group; needs work as you scale.

### 18. **No a11y audit**

Many places use `<div onClick>` instead of `<button>`. Emoji-only icons without `aria-label`. Focus states inconsistent. Run axe-core and fix the top 10 issues before wide launch.

### 19. **No robots.txt**

Invite-only site should probably block all crawlers:
```
User-agent: *
Disallow: /
```

Add to `frontend/public/robots.txt`.

### 20. **`.DS_Store` committed in the repo**

Add to `.gitignore`.

### 21. **Unrelated marketing assets in repo root** (`src/`, `scripts/`, `dist/`, `tips/`, `product_threads/`)

These are deck/marketing artefacts unrelated to the app. Fine to keep but they inflate the repo and confuse new contributors. Consider moving to `marketing/` or a separate repo.

### 22. **Backend warns about weak JWT secret in dev**

Currently a `tracing::warn!` on startup if `JWT_SECRET` is weak. On production scrapers that hoover logs, this could signal "dev-mode instance running in prod." Quiet the warn or ensure it never triggers in prod.

### 23. **`/api/feedback` has no spam filter**

Free-text submissions, no captcha, no rate limit from unauth (though it does require auth currently). Add a basic rate limit per user.

### 24. **Per-route rate-limit overrides**

`/dm/:id/send` should be tighter than 20/min — DMing is a spam vector. `/posts/:id/feedback` can probably be looser. The infra is there; just need to wire per-route caps.

### 25. **Session idle timeout**

JWTs live 30 days, always. An inactive user stays "logged in" for a month. Optional: shorten to 24h + refresh-on-activity OR use shorter JWTs + refresh tokens.

---

## ✨ Nice-to-have — polish for post-launch

- Visual regression tests (Playwright screenshots).
- A11y tests (axe-playwright).
- Staged rollout / canary (deploy to 5% of users first).
- Frontend bundle audit — drop `framer-motion` (~50KB), dynamic-import `react-markdown`, self-host Inter. ~80KB total gzipped savings.
- Opt-in SMS notifications for DMs.
- Search on threads / posts (Postgres full-text or Meilisearch).
- WebSocket push for new posts + DMs (polling works but is noisy).
- Backup / restore runbook for the DB.
- SLO definitions ("99.5% of API calls < 200ms") + Prometheus alerting.
- Pre-commit hooks (`cargo fmt --check`, `cargo clippy`, `prettier`, `eslint`).
- MCP binary: dynamic `resources/list` surface (currently only exposes tools).

---

## What I can fix in the next 1-2 hours without needing your input

If you want, I'll knock out all of these in one pass:

- ✅ Health check → real `SELECT 1` with 503 on failure.
- ✅ Graceful SIGTERM shutdown.
- ✅ HSTS header in production.
- ✅ `FRONTEND_ORIGIN` required in release builds.
- ✅ IP-based rate limit on `/auth/login`, `/auth/signup`, `/invites/:code`.
- ✅ `SEED_ENABLED` env gate (default off) — no more ghosts in prod.
- ✅ `DELETE /api/users/me` GDPR erasure endpoint + UI button.
- ✅ `GET /api/users/me/export` GDPR access endpoint + UI button.
- ✅ `robots.txt` blocking crawlers.
- ✅ `.env.example` listing every env var the code reads.
- ✅ Backend `Dockerfile` + production `docker-compose.yml` that actually runs the stack.
- ✅ Frontend `Dockerfile` (multi-stage build → nginx).
- ✅ Migration 0001 re-issued as idempotent (new migration that `IF NOT EXISTS`-ifies).
- ✅ JSON log formatter gated on `LOG_FORMAT=json`.
- ✅ Per-route rate-limit overrides for DM / flags / feedback.

## What I need your decision on before I can implement

- **Real authentication method.** LinkedIn OAuth? Email magic link? Email + password? Passkeys?
- **Avatar strategy.** Allowlist domains? Proxy through your CDN? Host avatar uploads?
- **Privacy policy / ToS text.** I can generate a first draft, but you need to run it past counsel.
- **Observability stack.** Loki + Grafana? Datadog? Honeycomb? Sentry for errors?
- **Email provider.** Resend? Postmark? SES? (You'll need one regardless of auth choice for NDA receipts, invite delivery, etc.)

---

## Deploy-day runbook (what you actually do)

Once blockers + high-risk items are addressed:

1. Set every required env var (see `.env.example`).
2. `RUN_MIGRATIONS=1` on the first deploy, off thereafter.
3. `SEED_ENABLED=0` always in prod.
4. Point DNS at the load balancer.
5. Hit `https://your-domain/api/health` and confirm 200.
6. Create the first invite code (manually, through a DB insert — you'll need an admin CLI later).
7. Claim it via the signup flow to create your first steward.
8. Grant yourself `role='steward'` via SQL.
9. Invite co-stewards via the UI.
10. Slowly open invites to the wider network.

---

**Bottom line:** the app is solid. The features are well-built. But the mock auth is a hard stop for public onboarding, and the deployment story is not yet real. If you pick an auth method and tell me which easy wins you want, I can clear most of this in a day.
