# Testing

## Lanes

The canonical verification surface lives in `justfile`. Lanes have
fixed time budgets — see `agent/proof-lanes.toml` for the contract.

| Lane | Budget | What it runs | When to run |
|---|---|---|---|
| `just doctor` | <5s | Toolchain check (cargo, rustc, node, etc.) | First on a fresh clone |
| `just fast` | <30s | `cargo check` + nextest + `tsc -b --noEmit` | Inner loop / on save |
| `just medium` | <3min | fmt + clippy + full backend + frontend lint/build/types | Pre-push |
| `just security` | <2min | cargo-deny + cargo-audit + gitleaks + actionlint | On dep change + nightly |
| `just deep` | <30min | proptest heavy + mutation + miri + coverage | Nightly / pre-release |
| `just release` | <5min | public-API diff + semver + frontend production build | Tag cut |
| `just e2e` | varies | Playwright across all spec files | Pre-release |

CI runs the same recipes; nothing in CI is unreachable from a local
clone.

## Backend

Unit tests live next to the code (`#[cfg(test)] mod tests`).
Integration tests live in `backend/tests/`. Snapshot baselines for
`ApiError` JSON shapes are committed under `backend/src/snapshots/`
and regenerated with `cargo insta accept` when intentional.

Property tests for the `sh-domain` parsers live in
`backend/crates/sh-domain/tests/properties.rs` (proptest). A loom
scaffold for the token-bucket capacity invariant is in
`backend/tests/loom_token_bucket.rs` (`#![cfg(loom)]`-gated; run with
`RUSTFLAGS="--cfg loom" cargo test --test loom_token_bucket --release`).

### Integration coverage to add

These are the gaps a fork-recipient should plug before going live:

- Invite claim race (two parallel signups, one code).
- Login lockout behaviour across the 15-min window.
- Username-enumeration constant-time-ish behavior on missing user.
- Vote transitions and changed-mind reactions.
- API token scope denial on admin and write routes.
- CSRF rejection for cookie-authenticated mutations.
- GDPR export / delete cascading correctness.
- Migration idempotency against a fresh Postgres (use `sqlx::test`
  or `testcontainers`).
- SSE notification persistence + reconnect resume.

## Frontend

- **Unit/component:** Vitest under `frontend/src/**/*.test.{ts,tsx}`.
  Mocked HTTP via MSW (`frontend/src/test/msw-server.ts`). Run via
  `npm test` or covered by `just fast` (typecheck only) and
  `just medium` (build + lint).
- **Cross-layer parity:** `frontend/src/types/branded.test.ts` mirrors
  the `sh-domain` parser invariants in TypeScript so the frontend
  branded-id rules can't drift from the Rust source.
- **End-to-end:** Playwright in `frontend/e2e/`. `webServer` boots
  `vite dev` automatically. Coverage spec, production smoke spec,
  vault NDA spec, synthetic-account spec, and the broad flows spec.

### Playwright standards

- Locate by role / label / text first; `getByTestId` is a last resort.
- No arbitrary `waitForTimeout`. If you need to wait, wait for an
  observable condition.
- Each spec seeds isolated state.
- Keep the production-smoke suite separate from broad development
  coverage — they have different reliability requirements.
- Traces, screenshots, and video are retained on retry/failure
  (configured in `frontend/playwright.config.ts`).

## Coverage

Backend coverage runs in the `deep` lane via `cargo-llvm-cov`
(`target/coverage.lcov`). Frontend coverage lives behind
`npm run test:coverage` (writes to `frontend/coverage/`). Neither is
gated; use them as an exploratory tool, not a CI threshold (gating on
coverage drives counterproductive testing patterns).

## Load + abuse simulation

Recommended before opening invites to non-trusted networks:

- Commons feed scroll
- Thread create + reply burst
- DM send / list / read
- Login + lockout
- SSE reconnect storm
- Invite-validation enumeration

Tools: `k6` for scripted load, `vegeta` for raw throughput, `wrk` for
HTTP-level numbers. Capture results in `docs/load-tests/` so the
next person isn't starting from scratch.

## Snapshots

Snapshot tests are committed under `backend/src/snapshots/`. They
lock the wire shape of every `ApiError` variant. To intentionally
change an error shape:

```bash
cd backend
cargo test  # snapshots fail with diff
cargo insta review  # accept or reject each
```

The committed `.snap` is part of the public API contract — bumping it
deserves the same review as any pub-item change.
