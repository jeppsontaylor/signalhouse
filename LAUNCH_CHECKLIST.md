# Signal House — Launch Readiness Checklist

**Originally generated 2026-04-23 after the round-5 coverage pass.
Reconciled 2026-04-25 against the current `codex/production-hardening`
branch — items already shipped are marked ✅; items still open keep their
original blocker emoji.** Items are grouped by how much they block a safe
public launch.

Legend: ✅ shipped · 🛑 blocker · ⚠️ high risk · 🔧 medium · ✨ nice-to-have

---

## 🛑 Absolute blockers — don't onboard real users until these are fixed

### 1. ✅ **Authentication is a mock** — RESOLVED

For the limited launch the platform deliberately runs without email
verification — every member is invited via LinkedIn, so LinkedIn IS
the identity proof.

- Username + **argon2id with HMAC-SHA256 pepper** (`backend/src/password.rs`).
  The pepper lives in the `PASSWORD_PEPPER` env var, never in the DB —
  an attacker who steals only the database can't crack passwords at
  all. Release builds panic if `PASSWORD_PEPPER` is missing or weak.
- Versioned hash format (`v2$$<phc>` for peppered, raw PHC for legacy)
  with transparent on-login rehash, so existing users upgrade silently
  on their next sign-in.
- Invite-required signup with row-locked invitation claim.
- Account lockout after 5 failed attempts in 15 min.
- Per-IP rate limit on `/auth/login`, `/auth/signup`, `/invites/:code`,
  `/auth/request-password-reset`, `/auth/reset-password`.
- Constant-time-ish dummy-verify on missing username (raises
  username-enum bar).
- **Self-serve password reset via LinkedIn DM** (no email):
  user requests → admin verifies via LinkedIn → admin clicks Approve
  in Sentinel Hub → backend generates a 32-byte random code, returns
  it to the admin once → admin DMs code to user → user resets.
  Codes are stored sha256-hashed, expire in 24h, single-use,
  superseded by a successful login.

**Deferred** until the network grows beyond a closed launch:

- No email column on `users` (intentional for the limited run).
- No OAuth / passkey / magic-link (LinkedIn DM IS the second factor).

### 2. ✅ **Seed creates fake users + hardcoded steward** — RESOLVED

- `SEED_ENABLED=1` env gate (default off); release builds **panic** if it's set.
- Synthetic users are now flagged with mandatory `FAKE` badges in the UI.
- First steward claims the first invite via the real auth flow.

### 3. ✅ **No email verification, no password reset** — RESOLVED via #1

Self-serve reset is in via LinkedIn DM second-factor (see #1).
Signup identity proof remains the LinkedIn URL the user supplies at
signup; for the limited launch the invite flow + steward review at
the inviter level is the trust gate. Adding email verification is a
straightforward extension when the network opens up.

### 4. ✅ **No production deployment artefacts** — RESOLVED

- `backend/Dockerfile` (multi-stage, non-root uid 10001, healthcheck) +
  `frontend/Dockerfile` (multi-stage → nginx with `nginx.conf` proxying
  `/api/*`).
- `docker-compose.prod.yml` orchestrates db + backend + frontend on a
  shared network.
- `.github/workflows/ci.yml` (4 jobs: backend, frontend, security,
  structural-audits) and `release.yml` (public-api diff + CycloneDX SBOM
  + draft Release).
- `.env.example` documents all required + optional env vars (66 lines).

### 5. ✅ **No HTTPS enforcement at the app layer** — RESOLVED

`backend/src/main.rs` now sets every response:

- `Strict-Transport-Security: max-age=63072000; includeSubDomains; preload`
- `X-Content-Type-Options: nosniff`
- `X-Frame-Options: DENY`
- `Referrer-Policy: strict-origin-when-cross-origin`
- A baseline `Content-Security-Policy`.

`COOKIE_SECURE=1` is still required in prod (and documented in
`.env.example`). `FRONTEND_ORIGIN` panics at startup in release builds
if unset.

### 6. ✅ **No rate limit on unauthenticated endpoints** — RESOLVED

`backend/src/auth.rs::enforce_unauth_ip_limit` is invoked from
`/auth/login`, `/auth/signup`, and the invite-validation paths. Per-IP
bucket with XFF parsing gated by `TRUST_FORWARDED_FOR` so spoofed
headers from non-trusted networks can't cycle the limit.

---

## ⚠️ High — you'll regret shipping without these

### 7. ✅ **Avatar URLs are unrestricted** — RESOLVED

`backend/src/handlers/users.rs::validate_avatar_url` enforces:

- `https://` only (no `http://`).
- Host on a small allowlist (linkedin.com, media.licdn.com,
  static.licdn.com, gravatar.com, secure.gravatar.com,
  avatars.githubusercontent.com, github.com) plus any optional CDN
  declared via `AVATAR_CDN_HOST` (comma-separated).
- Subdomains of the allowlist match (e.g. `cdn.media.licdn.com`).
- Max 2048 chars.

Validation is unit-tested. Set `AVATAR_CDN_HOST` if you operate your
own avatar service.

### 8. ✅ **CORS origins default to localhost** — RESOLVED

Release builds **panic** at startup if `FRONTEND_ORIGIN` is unset
(see `backend/src/main.rs`). Dev still falls back to localhost.

### 9. ✅ **Health check doesn't check the DB** — RESOLVED

`/api/health/db` runs a real query and returns pool saturation
(`active`, `idle`, `max`). 503 on failure. `/metrics` exposes the
same numbers in Prometheus text format.

### 10. ✅ **No graceful shutdown** — RESOLVED

`backend/src/main.rs` calls `.with_graceful_shutdown(shutdown_signal())`
so SIGTERM gives in-flight requests time to drain.

### 11. **No observability** — RESOLVED (provider-agnostic baseline)

- ✅ Structured JSON logs via `LOG_FORMAT=json` (default text in dev,
  JSON in prod).
- ✅ `x-trace-id` middleware threads a trace ID into every log span.
- ✅ `/metrics` endpoint (Prometheus text format).
- ✅ **Frontend → backend error reporter**: `POST /api/client-errors`
  accepts JS exceptions and unhandled promise rejections, logs them
  structured (target=`client_error`). Frontend `ErrorBoundary` and
  global `window.error`/`unhandledrejection` handlers wire to it via
  `frontend/src/utils/reportError.ts` (sendBeacon with fetch fallback,
  500-entry dedupe ring). Per-IP rate-limited.
- ⚠️ Wire your log aggregator (Loki / Datadog / Honeycomb) to the
  backend stderr stream to get long-term retention; or replace the
  endpoint with a Sentry-style provider drop-in. The frontend
  contract (`reportError`) doesn't need to change.

### 12. ✅ **GDPR: no data export, no data deletion** — RESOLVED

- `GET /api/users/me/export` returns a structured JSON bundle of every
  table that holds the requesting user's data
  (`backend/src/handlers/users.rs::export_my_data`).
- `DELETE /api/users/me` cascades through the schema via the
  `ON DELETE CASCADE` set up in migration `0005_schema_integrity.sql`
  (`backend/src/handlers/users.rs::delete_my_account`).

### 13. **No privacy policy, no terms of service** — SCAFFOLDED (placeholder)

`/privacy` and `/terms` routes now exist
(`frontend/src/pages/LegalPage.tsx`) with structurally-complete
GDPR-aligned templates. Every page renders a prominent
**"Placeholder text — REPLACE BEFORE PRODUCTION"** banner so an
operator can't ship them by accident. LandingPage footer links to
both plus the GitHub Security Advisories form.

Operators must fill in the per-clause text with help from counsel
before onboarding real users — the structure follows the typical
GDPR/CCPA sections so most operators won't need to rearrange.

### 14. ✅ **No account lockout / brute-force defence** — RESOLVED

`users.failed_login_count` + `users.locked_until` columns; lockout
fires after 5 failures, lasts 15 min, and clears on the first
successful login (`backend/src/handlers/auth.rs::login`).

### 15. ✅ **Cookie `Secure` defaults off** — RESOLVED (operationally)

Behavior unchanged on purpose (so dev `http://localhost` cookies still
work), but `.env.example` documents `COOKIE_SECURE=1` as required for
prod and the README banner calls it out.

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

### 19. ✅ **No robots.txt** — RESOLVED

`frontend/public/robots.txt` now blocks all crawlers (invite-only).

### 20. ✅ **`.DS_Store` committed** — RESOLVED

Added to `.gitignore`; `scripts/commit_and_push.sh` also untracks
historical `.DS_Store` files on commit.

### 21. **Unrelated marketing assets in repo root** (`src/`, `scripts/`, `dist/`, `tips/`, `product_threads/`)

These are deck/marketing artefacts unrelated to the app. Fine to keep but they inflate the repo and confuse new contributors. Consider moving to `marketing/` or a separate repo.

### 22. ✅ **Backend warns about weak JWT secret in dev** — RESOLVED

The warning is gated on `cfg!(debug_assertions)`, and release builds
**panic** on missing/weak `JWT_SECRET` (`backend/src/main.rs::resolve_jwt_secret`).
A release-built binary cannot emit the warning — the panic preempts it.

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
