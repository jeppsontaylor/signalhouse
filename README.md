# Signal House

A private, invite-only social network for high-trust community discussion,
product feedback, DMs, and steward-led moderation.

> ## ⚠️ Reference implementation — not yet production-deployable
>
> Treat this repo as a **reference implementation** intended for review,
> forking, and prototyping. The domain model, handlers, contract surface,
> ratelimiter, NDA flow, MCP server, and frontend are wired end-to-end and
> exercised by ~250 tests.
>
> What's already production-grade:
>
> - Real auth (username + argon2id password, invite-required signup, account
>   lockout) and per-IP rate limits on `/auth/login`, `/auth/signup`, and
>   `/invites/:code`.
> - HTTPS posture: HSTS (`max-age=63072000; includeSubDomains; preload`),
>   X-Frame-Options DENY, X-Content-Type-Options nosniff, Referrer-Policy,
>   CSP, and COOKIE_SECURE-gated session cookies.
> - GDPR endpoints: `GET /api/users/me/export` and `DELETE /api/users/me`.
> - `SEED_ENABLED` and `FRONTEND_ORIGIN` panic guards in release builds.
> - `robots.txt` blocks all crawlers (invite-only).
>
> What's still open before any user-facing deployment (see
> [`LAUNCH_CHECKLIST.md`](LAUNCH_CHECKLIST.md) for the full list):
>
> - **No email verification or self-serve password reset** — no email column
>   on `users`; password reset goes through the Steward console. Add an
>   email provider + verification flow before onboarding strangers.
> - **Privacy policy / Terms of Service** — neither exists; required by most
>   jurisdictions, strictly required for EU users.
>
> Security posture and disclosure process: [`SECURITY.md`](SECURITY.md).
> Audit history: [`AUDIT_REPORT.md`](AUDIT_REPORT.md).

## Stack

- **Backend** — Rust 2024, Axum 0.8, Tokio, SQLx 0.8, Postgres 16
- **Frontend** — React 19, TypeScript 6, Vite 8, TanStack Query 5
- **Realtime v1** — single-node SSE backed by durable Postgres notifications
- **Auth v1 (mock — see banner above)** — invite handle → 30-day JWT,
  httpOnly session cookies for browsers, scoped `shp_…` API tokens for agents
- **MCP** — `signalhouse-mcp` binary speaks JSON-RPC 2.0 over stdio (16 tools)

## Quick start

```bash
# 1. Env setup.
cp .env.example .env

# 2. Start Postgres.
docker compose up -d db

# 3. Backend (with migrations on first run).
cd backend
RUN_MIGRATIONS=1 cargo run --bin signalhouse-backend

# 4. Frontend.
cd ../frontend
npm ci
npm run dev
```

The backend listens on `:3001`, the frontend on `:5173`.

## The verification loop

Use `just` for the canonical lanes (install via `brew install just`):

```bash
just fast       # type-check + cheap unit tests (<30s)        — every save
just medium     # full unit + integration + frontend lint     — pre-push
just security   # cargo deny / audit / gitleaks               — on dep change
just deep       # property + mutation + miri                  — nightly
just release    # public-api + semver + frontend build        — tag cut
just e2e        # Playwright across all spec files            — pre-release
```

`just` is a thin wrapper around the recipes; the canonical declaration is
`agent/proof-lanes.toml` and CI uses the same commands.

## For agents

Read `agent/AGENTS.md` first — that's the entry point for any AI coding
agent (or human) landing in the repo cold. It points at:

- the repo map,
- where to put new code,
- which lane to run after changing what,
- which paths require owner approval,
- common foot-guns to avoid.

Pre-canned recipes for common changes live under `agent/repair-packets/`.

## Docs

- [Architecture](ARCHITECTURE.md) — the cross-crate diagram and contract layer.
- [Detailed architecture](docs/architecture.md) — runtime + data flow.
- [Testing](docs/testing.md) — the test pyramid.
- [Security](docs/security.md) — auth, NDA, rate-limit posture.
- [Runbook](docs/runbook.md) — deploy, rollback, incident response.
- [Changelog](CHANGELOG.md) — Keep-a-Changelog format.
- [ADRs](docs/adr/) — architectural decisions.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). TL;DR: read `agent/AGENTS.md`, run
`just medium` before pushing, follow Conventional Commits, owners listed in
`agent/owner-map.json` may be required for sensitive paths.

## Operating model

V1 is intentionally simple: one backend node, Postgres as the durable system
of record, no Redis/NATS/OAuth/email/passkeys yet, steward-assisted recovery.
Heavier infrastructure lands only when the triggers in `docs/architecture.md`
are met.

## License

Proprietary — see [LICENSE](LICENSE). Source has been shared with named
developers for review and prototyping; redistribution or public posting
requires written permission from the Signal House stewards.
