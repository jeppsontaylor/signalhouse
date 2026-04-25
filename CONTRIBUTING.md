# Contributing

Thanks for helping make Signal House sturdy. The project values small,
reviewable changes, clear tests, and production-minded simplicity.

> **First stop for AI agents and new contributors:** read
> [`agent/AGENTS.md`](agent/AGENTS.md). It's the entry point that maps the
> repo, names the lanes, and tells you where things go.

## The loop

```bash
just fast       # type-check + cheap unit tests        (every save, <30s)
just medium     # full unit + integration + lint       (pre-push, <3min)
just security   # cargo-deny + audit + gitleaks        (on dep change)
just deep       # property + mutation + miri           (nightly)
just release    # public-api + semver + frontend       (tag cut)
just e2e        # Playwright across spec files         (pre-release)
```

`agent/proof-lanes.toml` is the canonical declaration; `justfile` and CI use
the same commands. If you change a lane, change both.

## Development flow

1. Branch from `main`.
2. Read the section of `agent/AGENTS.md` titled "Where to put X" to find the
   right home for your change.
3. If the change touches a path listed in `agent/owner-map.json`, request the
   listed owner. CI enforces.
4. Add or update tests for behaviour changes. The `agent/test-map.json` file
   tells you which lane covers what — match the existing pattern.
5. Before pushing: `just medium`. Before opening a PR: confirm CI's
   `security` and `structural-audits` jobs pass.
6. Update docs or ADRs (`docs/adr/`) when changing architecture, auth,
   privacy, deployment, or operating policy.
7. Update `CHANGELOG.md` under `## [Unreleased]`.

## Commit messages

We use [Conventional Commits](https://www.conventionalcommits.org/):

```
feat(domain): add ChannelId
fix(auth): tighten cookie SameSite to Strict
chore(deps): bump axum to 0.8.4
docs(architecture): describe sh-application port traits
test(ratelimit): add concurrent capacity invariant
refactor(handlers/posts): adopt sh-domain::PostContent
```

Scopes mirror the repo layout (`domain`, `application`, `auth`, `handlers/X`,
`ratelimit`, `vault-nda`, `frontend`, `ci`, `docs`, `agent`).

## Backend standards

- **Prefer Rust + Axum + Tokio + SQLx + Postgres-native features** before
  adding infrastructure (Redis, NATS, etc).
- Every mutating route must enforce `require_write` or stricter (see
  `backend/src/auth.rs`).
- Human-binding actions (sign NDA, change password, delete account) must be
  session-only — no API token can perform them.
- Steward/admin routes use `require_steward_session` or
  `require_steward_or_admin_token`. Never short-circuit either.
- New handlers should return `ApiResult<T>` (from `crate::error`) so JSON
  errors carry stable `code` strings. Existing `Result<_, StatusCode>`
  handlers keep working — convert them when you touch them for another reason.
- New domain validation lives in `backend/crates/sh-domain/`. Adding a
  public item there is a public-API change (`@api-lead` review).
- Adding `unsafe { … }` requires an entry in `agent/unsafe-ledger.toml`
  (`@security-lead` review). CI fails undeclared `unsafe`.
- Migrations are forward-only. Never edit a committed migration; add a new
  numbered file. See `agent/repair-packets/migration-add-column.md`.

## Frontend standards

- API shapes come from `frontend/src/api/generated.ts` (regenerated from
  `backend/openapi.json`). Don't hand-edit the generated file.
- New unit tests are co-located: `Component.test.tsx` next to `Component.tsx`.
  Run with `npm test` or `cd frontend && npm test`.
- Branded types (`frontend/src/types/branded.ts`) mirror Rust `sh-domain`.
  Use them for new components; the existing UI keeps using `string` for IDs
  until touched for another reason.
- Use TanStack Query invalidation for realtime updates.
- Avoid arbitrary waits in Playwright. Use role/label locators and retrying
  assertions.

### Regenerating the npm lockfile

`frontend/package-lock.json` must include platform-specific optional
dependencies for **every** OS the project might run on (Linux for CI,
macOS / Windows for contributors, plus all `@esbuild/*` and
`@rollup/rollup-*` binaries). Plain `npm install` on macOS only fetches
your host platform's binaries, then drops the others — which silently
breaks `npm ci` on the Linux runner.

To regenerate the lockfile correctly, do it inside the same Linux image
CI uses:

```bash
docker run --rm -v "$PWD/frontend:/app" -w /app node:22-alpine \
  sh -c "rm -rf node_modules package-lock.json && npm install --include=optional"
```

Then commit the lockfile **without** running `npm install` locally
afterwards. To install dependencies locally, use `npm ci` (which doesn't
mutate the lockfile).

`frontend/.npmrc` already sets `optional=true` and `engine-strict=false`
to reduce footguns, but the Docker step is still required for any
intentional dependency change.

## Commit hygiene

- Do not commit secrets, local `.env` files, generated `target/`,
  `frontend/dist/`, `frontend/coverage/`, or `mutants.out/`.
- Keep migrations forward-only.
- Include docs for new operational knobs (env vars, feature flags).
- Update `agent/AGENTS.md` foot-guns when you discover a non-obvious gotcha
  while debugging.

## Sensitive paths

Editing any of these requires explicit owner approval (CI enforces):

- `backend/src/vault_nda.rs` — NDA legal text. Bumping `VAULT_NDA_VERSION`
  invalidates every existing signature. Use
  `agent/repair-packets/bump-nda-version.md`.
- `backend/migrations/**` — forward-only schema.
- `backend/src/auth.rs`, `backend/src/password.rs`, `backend/src/tokens.rs`,
  `backend/src/ratelimit.rs` — auth + abuse-mitigation surface.
- `backend/deny.toml`, `.gitleaks.toml`, `agent/owner-map.json`,
  `agent/unsafe-ledger.toml` — escalation gates themselves.
- `LICENSE`, `SECURITY.md` — legal/policy.

Full list in [`agent/owner-map.json`](agent/owner-map.json).

## Reporting security issues

See [`SECURITY.md`](SECURITY.md). Please do not open a public issue for an
exploitable finding.
