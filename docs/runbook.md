# Runbook

Operational reference for deploying, observing, and recovering Signal
House. Owner: `@build-lead` for deploy/CI; `@security-lead` for
incident response.

For a fresh-clone toolchain check, run `just doctor`. For the
verification gates a deploy must pass, run `just medium` and
`just security`.

## Required production env

The backend panics at startup in release builds if any of these are
missing or weak. See `backend/src/main.rs::startup_validate`.

| Variable | Required | Notes |
|---|---|---|
| `DATABASE_URL` | yes | Postgres connection string |
| `JWT_SECRET` | yes | ≥ 32 bytes; rotate by issuing new tokens, old sessions expire naturally |
| `FRONTEND_ORIGIN` | yes (release) | Comma-separated list of trusted browser origins |
| `COOKIE_SECURE` | yes (prod) | `1` or `true` to set the `Secure` flag |
| `RUN_MIGRATIONS` | controlled | `1` only on deploys that intentionally run migrations |
| `SEED_ENABLED` | **must be unset** | Release builds **panic** if set; only used for dev fixtures |
| `LOG_FORMAT` | recommended | `json` for prod log aggregators (default `text` in dev) |

Optional tuning (see `.env.example` for the full list with defaults):

- `DB_MAX_CONNECTIONS` — pool size; tune from `/api/health/db`
  saturation numbers.
- `RATE_LIMIT_PER_MIN`, `STRICT_RATE_LIMIT_PER_MIN` — global rate caps.
- `TRUST_FORWARDED_FOR` — set to `1` only behind a trusted reverse
  proxy that strips and reissues `X-Forwarded-For`.
- `CSRF_TRUSTED_ORIGINS` — overrides `FRONTEND_ORIGIN` for CSRF check.
- `AVATAR_CDN_HOST` — comma-separated extra hosts for the avatar
  allowlist.
- `CLEANUP_ENABLED`, `CLEANUP_INTERVAL_MINUTES`, `CLEANUP_GRACE_DAYS`
  — token / usage row pruning loop.

## Deploy

1. Confirm CI is green on `main` (or your release branch).
2. Confirm any new migrations have been reviewed by `@schema-lead`.
3. Take a Postgres backup (`pg_dump` or whatever your hoster provides).
4. Deploy the backend image. First deploy after a migration runs with
   `RUN_MIGRATIONS=1`; subsequent rolling instances run unset.
5. Wait for `/api/health/db` to return 200 from the new instance
   before swinging traffic.
6. Deploy the frontend image (nginx serves the SPA + proxies `/api`).
7. Smoke test (see "Smoke checks" below).
8. Watch error logs and `/metrics` saturation for 15 min before
   declaring done.

## Smoke checks

Run against the deployed instance:

- `GET /api/health/db` → 200 with pool stats.
- `GET /metrics` → Prometheus text, no `db_unavailable` in scrape.
- Login flow via the UI.
- Create a thread + post a reply.
- Send a DM.
- Connect to SSE; observe a notification arrive within 5s.
- `POST /api/feedback` (member action; light path).

## Backups

- Take **automated daily Postgres backups**. Retention: 30 days
  rolling, plus a monthly forever.
- Keep at least one offsite copy.
- **Run a restore drill before inviting non-test users** and again
  every quarter. Untested backups are folklore.
- The MCP server binary is stateless; no backup needed.

## Steward password reset

Members can't reset their own password yet (no email). Process:

1. Verify the member out-of-band (DM, call, in-person).
2. Use `PUT /api/admin/users/:id/reset-password` (steward + admin
   scope required).
3. Tell the member to change the password immediately after login.
4. Record the reset in your admin notes channel until the audit log
   UI lands.

## Incident response

Triggers: a steward suspects abuse, an automated alert fires, a
member reports content exposure.

1. **Preserve evidence first.** Snapshot Postgres, save the relevant
   log window, screenshot the UI state. Don't fix-then-investigate
   for anything that might involve a malicious actor.
2. **Disable the attack surface:**
   - `UPDATE api_tokens SET revoked_at = NOW() WHERE id = $1;` to
     disable a compromised token.
   - `UPDATE users SET status = 'suspended' WHERE id = $1;` for a
     member.
   - For a global hold, set the global `synthetic_visible` toggle
     off (Sentinel Hub) to mute spam.
3. **Notify affected members.** For DM/Vault exposure, the affected
   user must be told within 72 hours per most jurisdictions.
4. **Postmortem.** Short, blameless, ends with a remediation list.
   File in `docs/incidents/YYYY-MM-DD-short-name.md`. Cross-link
   from `CHANGELOG.md`.

## Migrations

- Forward-only. Rolling back a deployed migration means writing a
  new migration that reverses it, never editing or deleting an
  existing one.
- Idempotent where possible (`IF NOT EXISTS`, `ADD COLUMN IF NOT
  EXISTS`). Migration `0001` is the historical exception.
- New migrations require `@schema-lead` review per
  `agent/owner-map.json`.
- Run `cargo run --bin signalhouse-backend -- --check-migrations` (or
  let `RUN_MIGRATIONS=1` apply them) before swinging traffic. The
  backend panics on startup if it sees an unknown migration in the
  DB (downgrade footgun).

## Cleanup loop

`backend/src/cleanup.rs` runs every `CLEANUP_INTERVAL_MINUTES` (default
60) and prunes:

- `api_tokens` rows past `CLEANUP_GRACE_DAYS` (default 30) since
  revocation or expiry.
- `api_token_usage` rows older than the same grace window.

Failures log a warning and don't crash the loop. Disable entirely
with `CLEANUP_ENABLED=0`.

## Where to look when something's wrong

| Symptom | First place to check |
|---|---|
| 500s on every request | `/api/health/db` — pool exhausted? Postgres down? |
| 401s after a deploy | `JWT_SECRET` rotated without warning? |
| CORS errors in browser | `FRONTEND_ORIGIN` matches the actual origin? |
| Slow SSE | single-node v1; check `notifications` table backlog |
| Logs missing trace IDs | `LOG_FORMAT=json` set? Older formatter doesn't emit trace_id |
| Sudden 429s | Rate limit triggered — check per-credential bucket and `TRUST_FORWARDED_FOR` |
