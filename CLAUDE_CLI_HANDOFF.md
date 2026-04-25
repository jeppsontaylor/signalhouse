# Claude CLI handoff prompt

Paste the prompt block below into a fresh `claude` CLI session at the repo
root. It picks up from where the sandboxed Cowork session left off:
runtime-validates the Phase 1–5 MSS rollout, fixes any compile/test failures,
generates the artifacts that need a real toolchain (insta `.snap` files,
`cargo public-api` baseline), and commits.

---

## Prompt to paste

````
You're picking up a finished MSS (Minimum Semantic Surface) rollout for Signal House — a Rust+Axum / React+TS codebase. The work is described in CHANGELOG.md (Phases 1–5) and ARCHITECTURE.md. The previous (sandboxed) Cowork session did all the editing and static verification, but it could not run cargo / npm / git commit, so YOU need to runtime-validate the work, fix any failures, then commit.

## What's already done (do not redo)

- agent/ directory with AGENTS.md, owner-map.json, test-map.json, proof-lanes.toml, generated-zones.toml, unsafe-ledger.toml, repair-packets/.
- justfile with lanes: fast, medium, deep, security, release, e2e, plus public-api, mutants, snap-review, loom, install-tools, audit-* helpers.
- backend/ converted to a Cargo workspace. New crates:
  - backend/crates/sh-domain — typed IDs, validated value objects, DomainError. Has 24 unit tests + 14 proptest integration tests.
  - backend/crates/sh-application — port traits scaffold (Clock, IdGen, *Repo) + AppError + in-memory fakes. 6 unit tests.
  - backend/xtask — dev task runner. cargo xtask audit-* / install-tools.
- backend/src/error.rs — ApiError with stable codes + 5 unit tests + 19 inline insta snapshot tests under `mod snapshots`.
- backend/src/request_id.rs — x-trace-id middleware + 4 unit tests.
- backend/src/ratelimit.rs — added 9 tests (concurrent capacity, IP bucket, XFF parsing, strict bucket).
- backend/src/vault_nda.rs — extracted signature_grants_access() helper + 3 version-bump contract tests.
- backend/src/main.rs — wired sh_domain, error, request_id; added /api/health/db and /metrics endpoints.
- backend/tests/loom_token_bucket.rs — gated by `#![cfg(loom)]`.
- frontend/ — added Vitest + MSW + @testing-library; src/types/branded.ts (TS mirror of sh-domain) + branded.test.ts (45 parity tests); src/test/{setup.ts, msw-server.ts}.
- .github/workflows/ci.yml — added security + structural-audits jobs; pinned all third-party actions to commit SHAs; added Vitest step to frontend job.
- .github/workflows/release.yml — new tag-triggered pipeline (public-api diff + CycloneDX SBOM + draft Release).
- backend/deny.toml + .gitleaks.toml + CODEOWNERS + SECURITY.md (rewritten) + ARCHITECTURE.md + CHANGELOG.md + refreshed README.md + CONTRIBUTING.md.
- agent/public-api/sh-domain.txt — PLACEHOLDER (you'll regenerate).

## What needs to happen (in order)

### Step 1 — Verify backend compiles

```sh
cd backend
cargo check --workspace --all-targets
```

Most likely failures and fixes:
- "couldn't find crate `sh_domain`" → confirm `sh-domain = { path = "crates/sh-domain" }` is in backend/Cargo.toml under [dependencies].
- sqlx 0.8 method mismatches in main.rs (health_db, metrics) — should be fine since I switched to reading DB_MAX_CONNECTIONS from env, but verify pool.size() and pool.num_idle() are correct sqlx 0.8 PgPool methods. If not, replace with whatever sqlx 0.8 exposes (consult docs.rs/sqlx).
- `EnvFilter` import in main.rs init_tracing — the tracing-subscriber feature `env-filter` is added; verify the import resolves.
- Edition 2024 anywhere — keep it; the project is on Rust 1.92 where 2024 edition is stabilised.

If anything fails, fix the SOURCE (not the test) and re-run.

### Step 2 — Run backend tests

```sh
cd backend
cargo test --workspace --locked
```

Expected first-run failures (these are NORMAL):

a) **All 19 inline insta snapshot tests in `src/error.rs::snapshots` will fail** with "snapshot not found" or "snapshot does not match". This is by design — insta needs to write the baselines on first run.

   To accept the freshly-generated snapshots:
   ```sh
   cargo install --locked cargo-insta   # if not installed
   cargo insta accept
   ```

   Then re-run `cargo test --workspace --locked` — all 19 should pass.

   **Audit step before accepting**: `cargo insta pending-snapshots` lists them. Confirm the JSON shape matches what you'd expect for each variant (`auth.unauthorized`, `vault.nda_not_signed`, etc.). The codes are part of the public API contract.

b) Property tests (`cargo test -p sh-domain --test properties`) might surface real bugs in the parsers. If a proptest fails, IT'S A REAL BUG — read the failing input and fix the parser in `backend/crates/sh-domain/src/values.rs`. Don't loosen the test.

c) Inline ratelimit concurrency test (`capacity_invariant_under_concurrent_threads`) is timing-sensitive. If it fails on a fast machine, the bucket might have refilled mid-test — adjust the tolerance window in the assertion (currently 18..=24 of 80 attempts; widen by ±2 if needed). Don't widen further than ±5.

### Step 3 — Generate the cargo-public-api baseline

The committed `agent/public-api/sh-domain.txt` is a placeholder. Replace it with the real output:

```sh
cargo install --locked cargo-public-api   # if not installed
just public-api
git diff agent/public-api/sh-domain.txt
```

Confirm the new content lists all expected types (UserId, ThreadId, …, DisplayName, Username, RoomSlug, PostContent, DomainError + variants). Commit.

### Step 4 — Verify the workspace builds in release mode

```sh
cd backend
cargo build --workspace --release --locked
```

Smoke-check the binaries are produced:
```sh
ls -la target/release/signalhouse-backend target/release/signalhouse-mcp
```

### Step 5 — Frontend setup + tests

```sh
cd frontend
npm install                  # picks up new deps: vitest, msw, jsdom, testing-library, vitest coverage
npm run lint
npm run typecheck
npm test                     # 45 Vitest tests under src/types/branded.test.ts
npm run build
npm run check:api-types
```

If `npm test` hangs: vitest sometimes hangs on jsdom in certain setups. Add `--reporter=verbose` to see which test froze.

### Step 6 — Run all the lanes

```sh
cd /Users/bentaylor/Code/SignalHouse        # repo root
just fast
just medium
```

If `just` isn't installed: `brew install just` (macOS), `cargo install --locked just` (cross-platform).

`just security` is optional — needs cargo-deny / cargo-audit / gitleaks installed. Run if you want full validation:
```sh
cargo install --locked cargo-deny cargo-audit
brew install gitleaks                 # or download binary
just security
```

### Step 7 — Verify structural audits pass

```sh
bash scripts/audit_unsafe.sh
bash scripts/audit_lanes.sh
```

Both should print `ok`.

### Step 8 — Commit everything

`scripts/commit_and_push.sh` is ready to go. Run from repo root:

```sh
bash scripts/commit_and_push.sh           # commit only
# OR
bash scripts/commit_and_push.sh --push    # commit + push to current branch
```

The script:
- Removes any stale .git/index.lock.
- Untracks .DS_Store files.
- Verifies git config user.email is set.
- Stages everything.
- Refuses to commit if .env, *.log, private keys, or credential patterns are detected.
- Prompts for confirmation showing file count + stat.
- Commits with a comprehensive message (covers production hardening + 5-phase MSS rollout).

If you'd prefer phase-split commits instead of one comprehensive commit, do them BEFORE running the script:
```sh
git add agent/ scripts/audit_*.sh justfile .config/ backend/.config/
git commit -m "feat(mss): Phase 1 — Navigation surface (agent/ directory)"
git add backend/src/error.rs backend/src/request_id.rs backend/Cargo.toml backend/deny.toml .gitleaks.toml CODEOWNERS SECURITY.md .github/workflows/ci.yml
git commit -m "feat(mss): Phase 2 — Policy + Diagnostic surface"
# … etc.
```

### Step 9 — Confirm clean tree

```sh
git status
```

Expected output: `nothing to commit, working tree clean`.

## Definition of done

- [ ] `cargo check --workspace --all-targets` exits 0.
- [ ] `cargo test --workspace --locked` exits 0 (after `cargo insta accept` on first run).
- [ ] `cargo build --workspace --release --locked` produces both binaries.
- [ ] `cd frontend && npm install && npm run lint && npm test && npm run build && npm run check:api-types` all exit 0.
- [ ] `just fast` and `just medium` exit 0.
- [ ] `bash scripts/audit_unsafe.sh && bash scripts/audit_lanes.sh` both print `ok`.
- [ ] `agent/public-api/sh-domain.txt` contains the real cargo-public-api output (no longer the placeholder).
- [ ] `git status` shows a clean working tree.

## If something is genuinely broken

If a real bug shows up that wasn't anticipated:

1. Fix the source (don't loosen the test).
2. Add a regression test next to the fix.
3. Update `agent/test-map.json` if the new test covers a path that wasn't mapped.
4. If you add an `unsafe` block, add an entry to `agent/unsafe-ledger.toml` (the audit script will fail otherwise).
5. If you change a public item in sh-domain, regenerate the baseline (`just public-api`).

## What's intentionally NOT done (deferred to later phases)

- Handler refactor to adopt `crate::domain::UserId` / `sh_application::UserRepo` — Phase 6.
- Adapter crate split (`sh-adapters-postgres`, `-jwt`, `-argon2`) — Phase 7.
- OpenAPI-fetch frontend client swap — Phase 8.
- Cosign image signing in release.yml — needs prod GitHub OIDC config.
- AuthContext logout-clears-cache Vitest test — known gap, e2e covers it transitively.
- MCP server stdio harness test — known gap.

Don't attempt these unless explicitly asked.

## Reference docs

- agent/AGENTS.md — repo entry point.
- ARCHITECTURE.md — crate diagram.
- CHANGELOG.md — phase-by-phase narrative.
- agent/proof-lanes.toml — canonical lane declarations.

When in doubt, follow `agent/AGENTS.md`'s "Where to put X" table.

Begin by running Step 1 and report what fails. Continue iterating through Steps 1–9 until "Definition of done" is satisfied. Only commit (Step 8) once Steps 1–7 are green.
````

---

## Quick-fire usage

```sh
cd ~/Code/SignalHouse                    # or wherever the repo lives
claude                                   # start fresh CLI session
# paste the prompt above
```

The agent will work through Steps 1–9 in order, asking for confirmation only
when accepting insta snapshots (Step 2) and committing (Step 8). Expect the
full pass to take 5–15 minutes depending on whether you have the cargo
tooling pre-installed.
