# AGENTS.md — Signal House

> **Audience:** AI coding agents and humans landing in this repo cold.
> **Goal:** Ship a verified change in one session without asking a human for context.
> **Source of truth:** This file is the entry point. If anything below disagrees with the code, the code wins — open an issue and fix this file.

---

## TL;DR

Signal House is an invite-only social network for software founders and operators. Backend: Rust + Axum + sqlx + Postgres. Frontend: React 19 + TypeScript + Vite. Two binaries ship from the backend crate: `signalhouse-backend` (HTTP API) and `signalhouse-mcp` (Model Context Protocol stdio server). Auth is username + password (argon2id) issuing a JWT cookie + Bearer fallback, plus per-user API tokens (`shp_…`) for agents. A "Vault" tier (NDA-gated) hides selected threads behind a SHA-256-anchored signature.

Production-ready as of 2026-04. Currently single-instance (DashMap rate limiter, in-process cache).

---

## Repo map

```
backend/                   # Rust workspace root (Phase 3 split: more crates land in Phase 5)
  Cargo.toml               # [workspace] + [package]; resolver=3
  crates/
    sh-domain/             # PURE domain types: typed IDs, validated value
                           # objects, DomainError. Zero I/O deps. Public API
                           # locked via cargo-public-api.
    sh-application/        # Port traits (Clock, IdGen, *Repo) + AppError +
                           # in-memory fakes. Phase 5 SCAFFOLD — no handler
                           # adopts these yet.
  xtask/                   # `cargo xtask <subcommand>` dev task runner —
                           # audit-unsafe, audit-lanes, audit-generated,
                           # install-tools.
  src/
    main.rs                # axum app wiring, CORS, security headers, graceful shutdown
    auth.rs                # JWT cookie + Bearer + API-token resolution; AuthUser extractor
    error.rs               # ApiError + stable error codes (auth.unauthorized, etc.)
    request_id.rs          # x-trace-id middleware + tracing span propagation
    password.rs            # argon2id hashing + policy (8–128 chars)
    tokens.rs              # API token mint/hash, Scope enum
    ratelimit.rs           # DashMap token-bucket per credential + per IP
    usage.rs               # per-token hour-bucketed usage analytics
    cleanup.rs             # background sweep for expired tokens / old usage rows
    settings.rs            # app_settings (k/v) with 30s in-memory cache
    vault_nda.rs           # canonical NDA text (legal) + SHA-256 anchor + is_signer
    db.rs / events.rs / models.rs / seed.rs
    handlers/              # one file per resource (auth, users, threads, posts, dms,
                           # invites, rooms, flags, feedback, tokens, vault_nda,
                           # settings, openapi, events)
    bin/mcp_server.rs      # signalhouse-mcp binary (JSON-RPC over stdio, 16 tools)
  migrations/              # forward-only SQL, numbered 0001..NNNN
  openapi.json             # GENERATED — emitted by handlers; do not hand-edit

frontend/                  # React + TypeScript + Vite
  src/
    api/
      client.ts            # hand-rolled fetch wrapper (will shrink to OpenAPI fetch)
      generated.ts         # GENERATED via scripts/generate-api-types.mjs from openapi.json
    pages/                 # route components
    components/            # reusable UI (badges, modals, lists)
    context/               # AuthContext, etc.
    types/index.ts         # UI-only types (API types live in api/generated.ts)
  e2e/                     # Playwright specs (flows, coverage, production, vault, synthetic)

agent/                     # ← you are here. Machine-readable repo metadata.
  AGENTS.md                # this file
  owner-map.json           # path globs → required reviewers
  test-map.json            # path globs → which lane covers them
  proof-lanes.toml         # named lanes (fast/medium/deep/security/release)
  generated-zones.toml     # files agents must NOT hand-edit
  unsafe-ledger.toml       # every `unsafe` block in source, with rationale
  repair-packets/          # canned recipes for common changes

docs/                      # human-readable architecture, runbook, security, testing
.config/nextest.toml       # cargo-nextest profiles
justfile                   # entry point for proof lanes — `just fast`, `just medium`, …
```

---

## The loop

Every change runs at least one named lane before commit. Lanes are defined twice: declaratively in `agent/proof-lanes.toml` (machine-readable) and operationally in `justfile` (executable). They MUST stay in sync — `agent/proof-lanes.toml` is the contract.

| Lane | Command | Budget | When to run |
|------|---------|--------|-------------|
| fast | `just fast` | < 30 s | Every save. Type-check + cheap unit tests. |
| medium | `just medium` | < 3 min | Before push. Full unit + integration + frontend lint/typecheck. |
| deep | `just deep` | < 30 min | Nightly / before release. Property tests, mutation sample, miri. |
| security | `just security` | < 2 min | On dependency change. cargo-deny, cargo-audit, gitleaks. |
| release | `just release` | < 5 min | Tag cut. public-api diff, semver-checks, OpenAPI parity, frontend build. |
| e2e | `just e2e` | < 5 min | Before release. Playwright across the 5 spec files. |

If a lane fails, **read the failure, fix the cause, rerun the same lane.** Don't escalate to a wider lane to "see if it still fails" — wider lanes hide signal.

---

## Where to put X

| You want to add… | Put it in… | Then run |
|---|---|---|
| A new HTTP route | `backend/src/handlers/<resource>.rs` and wire in `backend/src/main.rs`. Return `ApiResult<T>` from `crate::error` instead of `Result<_, StatusCode>`. | `just medium` + regenerate `openapi.json` |
| A new domain ID or value object | `backend/crates/sh-domain/src/{ids,values}.rs`, regen `agent/public-api/sh-domain.txt` | `just fast` + `just public-api` |
| A new model with persistence | `backend/src/models.rs` (handler-side row struct) | `just medium` |
| A new SQL column | New migration `backend/migrations/NNNN_<verb>_<noun>.sql` (forward-only) | `just medium` |
| Password / token / auth logic | Existing `password.rs` / `tokens.rs` / `auth.rs` — DO NOT fork | `just medium` + `just security` |
| A new MCP tool | `backend/src/bin/mcp_server.rs` `dispatch_tool` match arm + tools list | `just medium` + manual stdio test |
| NDA legal text edit | `backend/src/vault_nda.rs` — **see repair-packet `bump-nda-version.md`** | Mandatory `@security-lead` review |
| New React page | `frontend/src/pages/<Name>Page.tsx` + add route in `App.tsx` | `just medium` + add Playwright coverage |
| New UI component | `frontend/src/components/` | `just medium` |
| Shared API type | DON'T hand-edit `api/generated.ts`. Change the backend, regenerate. | `just medium` |
| New test for a regression | Inline `#[cfg(test)]` module next to the code, OR add to e2e specs | `just fast` (unit) / `just e2e` |
| Property test for sh-domain | New file under `backend/crates/sh-domain/tests/` (proptest) | `cargo nextest run -p sh-domain` |
| Snapshot test for an error variant | Inline in `backend/src/error.rs::snapshots`; review accepted changes with `just snap-review` | `just fast` |
| Frontend unit test | Co-located `*.test.ts(x)` next to the source under `frontend/src/` | `cd frontend && npm test` |
| Concurrency model test | New `backend/tests/loom_<thing>.rs` gated by `#![cfg(loom)]`; run with `just loom` | `just loom` |
| New dependency | Add carefully. CI runs `cargo deny` / `cargo audit` / npm audit. | `just security` |

---

## Don't touch without owner approval

These paths are owner-gated in `agent/owner-map.json`. CI will fail an unowned change.

- `backend/migrations/**` — forward-only schema, requires DB review
- `backend/src/vault_nda.rs` — legal text; bumping the version invalidates every prior signature
- `backend/src/auth.rs` and `backend/src/password.rs` — auth surface
- `backend/openapi.json` — generated; if it drifts, the backend changed
- `agent/owner-map.json`, `agent/unsafe-ledger.toml` — escalation gates themselves
- `LICENSE`, `SECURITY.md`, `CODEOWNERS`

---

## Common foot-guns

1. **Leaking `password_hash` in JSON.** `User` carries `password_hash: String` for sqlx but it's marked `#[serde(skip_serializing, skip_deserializing)]`. New fields touching credentials need the same skip.
2. **Forgetting to bump NDA version.** Editing the text in `vault_nda.rs` without bumping `NDA_VERSION` makes the SHA-256 hash drift and locks every signed user out of Vault. **Use `agent/repair-packets/bump-nda-version.md`.**
3. **Using `EXCEPTION WHEN OTHERS` in migrations.** Migration 0005 was scrubbed of this; only narrow `WHEN duplicate_object` is allowed (constraint additions).
4. **Editing `frontend/src/api/generated.ts` by hand.** It's clobbered by `npm run generate:api-types`. Change the backend handler, then regenerate.
5. **Adding `unsafe { … }` without an entry in `agent/unsafe-ledger.toml`.** CI fails on undeclared unsafe.
6. **DM permission of `members_only` requires the *sender* to have signed the NDA** — not just the recipient. Regression test exists; don't break it.
7. **Auth cookie + Bearer + API token are tried in that order** in `AuthUser::from_request_parts`. Adding a fourth source means updating the table-driven tests.
8. **`dm_permission`, `vault_filter_mode`, `synthetic_visible` are runtime-toggleable.** Don't hardcode their behavior — read from `app_settings`.
9. **New error variants need a stable code.** Don't reuse `ApiError::Internal(String)` for an error you can name — add a variant + a code in `error::code` so agents can pattern-match. Adding/changing a code is a public-API change; see `agent/owner-map.json`.
10. **Every error response carries `x-trace-id`.** When asking a user for a bug report, ask them to quote that header value — every log line during the request carries the same id via the tracing span set by `request_id::trace_id_layer`.

---

## Stop and ask

Open an issue (or in a single-shot context, refuse and explain) if a request would:

- Edit the canonical NDA legal text in `vault_nda.rs`.
- Change the password hashing algorithm or argon2 cost parameters.
- Add or weaken an authorization check in `auth.rs`.
- Introduce an `unsafe` block.
- Modify a committed migration (vs. adding a new one).
- Reduce test coverage of `password.rs`, `tokens.rs`, `auth.rs`, `ratelimit.rs`, `vault_nda.rs`.
- Add a third-party dependency outside the licenses allowed in `deny.toml` (TBD, Phase 2).
- Bump the OpenAPI shape without regenerating `frontend/src/api/generated.ts`.

---

## Quickstart for agents

1. Read this file.
2. Skim `docs/architecture.md` (3 min) for the conceptual model.
3. `just fast` to confirm a clean baseline.
4. Find the work in `agent/test-map.json` to know which lane to run after the change.
5. Make the change.
6. Run the lane the test-map tells you to.
7. If you touched a file in `agent/owner-map.json`, request the listed owner.
8. If you added `unsafe`, update `agent/unsafe-ledger.toml`.
9. Commit with a Conventional Commits prefix (`feat:`, `fix:`, `chore:`, `docs:`, `test:`, `refactor:`).
