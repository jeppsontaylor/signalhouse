# Security

Threat-model, posture, and known-open items. The disclosure process and
contact path live in [`SECURITY.md`](../SECURITY.md) at the repo root —
this file is the engineering reference.

For the public-facing audit history, see
[`AUDIT_REPORT.md`](../AUDIT_REPORT.md). For the production-readiness
gating list, see [`LAUNCH_CHECKLIST.md`](../LAUNCH_CHECKLIST.md).

## Threat model

Signal House is invite-only, with stewards as the highest-trust role and
synthetic accounts visibly badged. The realistic threat actors:

- **Member-vs-member abuse** — harassment, DM spam, content scraping,
  reputation gaming. Mitigated by per-route rate limits, the
  flag/block/mute primitives, and the audit log.
- **Outsider account takeover** — credential stuffing, brute force,
  session hijack. Mitigated by argon2id, account lockout, httpOnly +
  SameSite=Strict + Secure session cookies, HSTS, and per-IP rate
  limits on unauth endpoints.
- **Compromised steward** — anyone with `role='steward'` can suspend
  users and read flags. Mitigated by the audit log + the
  `agent/owner-map.json` rule that schema/auth changes require a second
  steward's review.
- **Vulnerable transitive dep** — `cargo-deny` + `cargo-audit` (run by
  `just security`) gate this in CI and locally.

Out of scope for v1: nation-state actors, supply-chain compromise of
crates.io/npm, physical access to the database host, side-channel
attacks against argon2id (use a memory-hard derivative if key
material is added later).

## Authentication

Real auth, not a mock. Source: `backend/src/handlers/auth.rs`.

- **Password storage:** argon2id via the `argon2` crate (default
  parameters; bumpable per `password.rs`).
- **Signup:** invite-required, row-locked claim on
  `invitations` so two parallel signups can't both claim the same code.
  Username regex restricts to alnum / `_` / `-` / `.`; length 3–40.
  Password policy enforced in `password::meets_password_policy`.
- **Login:** constant-time-ish dummy verify on missing username (raises
  the username-enumeration bar). Account lockout after 5 failed
  attempts in 15 min; lockout clears on first successful login.
- **Session token:** 30-day JWT, signed with `JWT_SECRET` (panics at
  startup in release builds if shorter than 32 bytes). Delivered as
  an httpOnly + SameSite=Strict + (when `COOKIE_SECURE=1`) Secure cookie
  named `signalhouse_session`.
- **API tokens (`shp_…`):** for automation. Hashed at rest with sha256;
  shown once at creation. Scopes: `read` ⊂ `write` ⊂ `admin`. `admin`
  scope further requires the owner to have `role='steward'`.
- **CSRF:** trusted-`Origin`/`Referer` check on every cookie-authenticated
  mutation. Configure with `CSRF_TRUSTED_ORIGINS` (comma-separated) or
  fall back to `FRONTEND_ORIGIN`.

### Still open (see LAUNCH_CHECKLIST.md sections 1, 3)

- No email column on `users` → no proof the signer owns the
  identity they claim.
- No self-serve password reset; recovery requires Steward action.
- No OAuth / passkey / magic-link.

Pick an auth provider (LinkedIn OAuth, magic link, WebAuthn, or
password+email-verify) before onboarding strangers. All four require
an email column and a verification flow first.

## Rate limiting

Source: `backend/src/ratelimit.rs` and `backend/src/auth.rs::enforce_unauth_ip_limit`.

- **Per-credential bucket** (token-bucket) on every authenticated
  request, partitioned by user UUID. Default 60/min; per-route
  overrides for `/dm/*` (tighter, DM is a spam vector) and
  `/posts/*/feedback` (looser).
- **Per-IP bucket** on `/auth/login`, `/auth/signup`, `/invites/:code`.
  XFF parsing gated by `TRUST_FORWARDED_FOR` so spoofed headers from
  non-trusted networks can't cycle the limit. (Set this env var only
  if a known-trusted reverse proxy strips and reissues XFF.)
- **Strict bucket** for sensitive operations (NDA signing, password
  change, account deletion) — narrower window, lower burst.

## HTTP security headers

Set on every response by `tower-http::SetResponseHeaderLayer` in
`backend/src/main.rs`:

- `Strict-Transport-Security: max-age=63072000; includeSubDomains; preload`
- `X-Content-Type-Options: nosniff`
- `X-Frame-Options: DENY`
- `Referrer-Policy: strict-origin-when-cross-origin`
- `Content-Security-Policy:` baseline policy — `default-src 'self'`,
  scripts `self`-only, styles `self` + Google Fonts, fonts Google
  Fonts, images `*` (because of avatar URLs from third-party hosts).
  Tighten the `img-src` once you self-host avatars.

Cookies set `Secure` only when `COOKIE_SECURE=1`. **Always set this in
prod** — it's documented in `.env.example` and called out in the README
banner.

## Avatar URLs

Source: `backend/src/handlers/users.rs::validate_avatar_url`.

User-supplied `avatar_url` values must:

- Use `https://` (no `http://`).
- Resolve to a host on the allowlist
  (`linkedin.com`, `media.licdn.com`, `static.licdn.com`,
  `gravatar.com`, `secure.gravatar.com`, `avatars.githubusercontent.com`,
  `github.com`) or any subdomain thereof.
- Be ≤ 2048 chars.

Operators can extend the allowlist via the `AVATAR_CDN_HOST` env var
(comma-separated). Anything else is rejected with HTTP 400 and a
`tracing::debug` log line.

This closes the original "avatar URL is a tracking pixel" finding
(LAUNCH_CHECKLIST blocker #7).

## DMs

DMs are **plaintext at rest** in v1. Operators with database access
can read them. Treat:

- Database backups as containing private content.
- Logs as confidential — the codebase deliberately does **not** log
  DM bodies, but be careful adding new diagnostics around the DM path.
- GDPR exports as carrying the requesting user's full DM history.

E2EE for DMs is on the roadmap as a major feature, not a patch
(see `docs/architecture.md::Add E2EE DMs When`). Don't promise it
to users until the feature ships.

## Vault / NDA

Source: `backend/src/vault_nda.rs`.

The Vault is a tier of threads marked `is_vault_only=true`. Reading
them requires a current NDA signature. Implementation:

- Signatures are SHA-256 hashes of the NDA text **as the signer
  saw it**, plus a signature row referencing both the user and the
  NDA version.
- Version-bump contract: `signature_grants_access(signed_version,
  current_version)` returns true only when the major versions match.
  Tested in `vault_nda.rs::tests::contract_*`.
- List endpoints return 404 (not 403) for vault threads when the
  caller hasn't signed, so the existence of the thread isn't leaked.

## GDPR

Two endpoints (source: `backend/src/handlers/users.rs`):

- `GET /api/users/me/export` — returns a structured JSON bundle of
  every table that holds the requesting user's data (profile, posts,
  threads authored, DMs sent + received, flags filed + against,
  invitations, NDA signatures, API tokens, login history).
- `DELETE /api/users/me` — hard delete. Cascades through the schema
  via the `ON DELETE CASCADE` set up in
  `backend/migrations/0005_schema_integrity.sql`. The user's session
  cookie is cleared on the same response.

Both endpoints are per-user-rate-limited to prevent abuse.

## Moderation

Schema includes:

- `flags` table — any member can flag any content.
- `block` and `mute` primitives — scoped per-user.
- Moderation report queue (Sentinel Hub UI).
- `notifications` for member-visible mod actions.
- `admin_audit_log` table — every steward mutation should write a row.

Audit-log enforcement is convention today (no DB-level trigger).
Adding a trigger is a `schema-lead` change in `agent/owner-map.json`.

## Supply chain

Run by `just security` (see `justfile`):

- `cargo deny check` — license allowlist, multi-version warnings,
  source allowlist (crates.io only). Config in `backend/deny.toml`.
- `cargo audit` — RUSTSEC advisories. Config in `backend/.cargo/audit.toml`.
- `gitleaks` — secret-pattern scan. Config in `.gitleaks.toml`.
- `actionlint` — GitHub Actions linter.

Documented advisory ignores live in both `deny.toml` and `audit.toml`
with an expiration date. Currently:

- `RUSTSEC-2023-0071` (rsa Marvin sidechannel) — pulled by
  `sqlx-mysql` (we're Postgres-only, code is unreachable). Revisit
  2026-12-31.

## Logging + observability

- Structured JSON logs in prod via `LOG_FORMAT=json` (default text
  in dev).
- `x-trace-id` middleware threads a stable trace ID into every log
  span, returned to the client in the same header. Use it to grep
  the backend log for a specific request.
- `/metrics` endpoint exposes pool saturation + request counters in
  Prometheus text format.

### Still open

- No error aggregator (Sentry / similar) on either backend or
  frontend. Errors land in stderr / browser console only. Wiring is
  ~50 LoC each side once a provider is chosen.

## Disclosure

See [`SECURITY.md`](../SECURITY.md) for the public-facing report
process and SLA. Do **not** open a GitHub issue for a vulnerability —
use Private Vulnerability Reporting on the repo (also surfaced in
the issue-template chooser at
`.github/ISSUE_TEMPLATE/config.yml`).
