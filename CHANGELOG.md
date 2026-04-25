# Changelog

All notable changes to Signal House are recorded here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Security

- **Pepper added to password hashing.** Beyond per-row argon2id salts,
  passwords are HMAC-SHA256'd with a process-wide `PASSWORD_PEPPER`
  env var BEFORE being argon2id-hashed. The pepper is stored OUTSIDE
  the database, so an attacker who steals only the database can't
  crack passwords at all — they're missing the secret needed to
  reconstruct the input. Versioned hash format (`v2$$<phc>` for
  peppered, raw PHC for legacy) with transparent on-login rehash, so
  existing users upgrade silently the next time they sign in. Release
  builds panic if `PASSWORD_PEPPER` is missing or shorter than 32
  bytes — operators can't accidentally ship without it.

### Added

- **Scrappy out-of-band password reset via LinkedIn DM** (no email,
  no SMTP). Closes LAUNCH_CHECKLIST blocker #1's last open piece for
  the limited launch.
  - User: `POST /api/auth/request-password-reset` with their username
    → backend creates a `pending` row in the new
    `password_reset_requests` table (migration `0012`). Always returns
    202 to prevent username enumeration; per-IP rate-limited.
  - User: messages a steward via LinkedIn DM out-of-band.
  - Steward: opens Sentinel Hub → "Password reset queue" panel
    (`AdminPage.tsx::PasswordResetQueue`) → clicks each row's
    "LinkedIn ↗" to verify identity → clicks Approve.
  - Backend: generates a 32-byte cryptographically random code,
    base64url-encoded, returns it ONCE to the steward (also recorded
    as a sha256 hash in the row). Plaintext is **never** persisted,
    **never** logged.
  - Steward: copies the revealed code from the green confirmation
    panel and DMs it to the user via LinkedIn.
  - User: enters username + code + new password on `/reset-password`
    → backend looks up the matching approved row, validates expiry
    (24h), rehashes via the v2 (peppered) format, marks the row used.
  - Concurrent submits race-safe via single-statement claim
    (UPDATE … WHERE id = (SELECT … LIMIT 1) RETURNING).
  - Successful normal login on the same account also supersedes any
    pending/approved reset request — closes the small window where a
    code stays valid after a user remembers their password.
  - 4 new backend handlers (`request_reset`, `reset_password`,
    `admin_list_pending`, `admin_approve`, `admin_reject`) plus 2 new
    frontend pages (`/forgot-password`, `/reset-password`) and the
    Sentinel Hub queue panel. 6 new backend tests for the truncate
    helper + sha256 + base64url alphabet/length contracts.
  - LandingPage gains a "Forgot your password?" link beneath the
    sign-in form.

- Phase 5f — close two more LAUNCH_CHECKLIST gaps without forcing an
  external-provider choice on fork recipients.
  - **Client-side error reporter** (closes blocker #11 the
    provider-agnostic way). Backend `POST /api/client-errors` accepts
    `{message, stack?, url?, user_agent?, app_version?, context?}`,
    truncates oversized fields, and emits a structured
    `target=client_error` `tracing::error!` so JSON-mode operators
    get a parse-friendly event. NO auth required (so pre-login crashes
    report); per-IP rate-limited via the existing
    `enforce_unauth_ip_limit`. `frontend/src/utils/reportError.ts`
    wires it: `sendBeacon` with `fetch` fallback, 500-entry dedupe
    ring so a render loop can't fire 60 reports per second. Hooked
    from `ErrorBoundary.componentDidCatch` and from
    `window.onerror` + `unhandledrejection` listeners installed in
    `main.tsx`. Replace the handler with a Sentry/Honeycomb/Datadog
    drop-in when ready — the frontend contract doesn't change.
  - **`/privacy` and `/terms` placeholder pages** (closes blocker
    #13 with a clearly-marked stub). `frontend/src/pages/LegalPage.tsx`
    renders structurally-complete GDPR-aligned templates with a
    prominent "Placeholder text — REPLACE BEFORE PRODUCTION" banner
    on every page so operators can't ship the boilerplate by
    accident. LandingPage footer adds Privacy / Terms / Security
    links.
  - 7 new vitest cases for `reportError` + 3 new backend tests for
    the truncate helper. Total: 71 vitest + 198 backend.

### Security

- Phase 5e — security review followups.
  - **Avatar URL allowlist tightened**: removed apex `linkedin.com` and `github.com` from `AVATAR_ALLOWED_HOSTS`. The apexes also serve user-controlled content (`gist.github.com`, `raw.githubusercontent.com`, public profile pages) which we don't want as image sources. The specific avatar-serving subdomains (`media.licdn.com`, `static.licdn.com`, `avatars.githubusercontent.com`) remain allowed.
  - **`ratelimit.rs::tests::client_ip_*`** env-var mutations now serialise through a module-local `ENV_LOCK: Mutex<()>` (mirrors the pattern in `cleanup.rs::tests`). Closes a parallel-test race against `TRUST_FORWARDED_FOR` that could trigger Rust 1.85+ env-mutation UB in test runs.

### Added

- Phase 5d — fork-readiness round 3.
  - `cargo audit` now runs cleanly with one documented advisory ignore
    (`RUSTSEC-2023-0071` — rsa Marvin sidechannel, unreachable code path
    via `sqlx-mysql`; we're Postgres-only). Ignore expires 2026-12-31.
  - `cargo deny check` clean across advisories, bans, licenses, and
    sources after declaring `LicenseRef-SignalHouse-Proprietary` as a
    first-party exception, allowing `CDLA-Permissive-2.0` (used by
    `webpki-roots`), and pinning the `sh-domain` path dep to a version
    so it's not flagged as a wildcard.
  - `backend/.cargo/audit.toml` documents the advisory ignore in sync
    with `deny.toml`.
  - Substantial expansion of `docs/security.md` (~250 lines: threat
    model, auth posture, rate limits, HTTP headers, avatar allowlist,
    DM/Vault/NDA model, GDPR endpoints, supply-chain gates, disclosure
    pointer).
  - `docs/runbook.md` rewritten with explicit env-var table,
    smoke-check list, incident-response procedure, migration policy,
    cleanup loop description, and a "where to look when something's
    wrong" symptom→fix table.
  - `docs/testing.md` rewritten to reference the actual `just` lanes
    + budgets, list integration coverage gaps a fork-recipient
    should plug, and document the snapshot acceptance flow.

### Changed

- `backend/Cargo.toml` root crate now sets `license.workspace = true`
  so cargo-deny no longer reports it as unlicensed.
- `backend/deny.toml` license allowlist gains `CDLA-Permissive-2.0`;
  exceptions list adds first-party crates under
  `LicenseRef-SignalHouse-Proprietary`; multi-version skip list pruned
  to only crates that actually duplicate today.

- Phase 5c — fork-readiness round 2.
  - Avatar URL allowlist validation (`backend/src/handlers/users.rs::validate_avatar_url`) — closes LAUNCH_CHECKLIST blocker #7. HTTPS-only, host on a small allowlist (linkedin.com, media.licdn.com, gravatar.com, GitHub avatars) with subdomain match + optional `AVATAR_CDN_HOST` env extension. 8 unit tests.
  - `just doctor` recipe — one-command toolchain check for new clones (cargo, rustc, node, npm, just, psql, docker + every optional cargo helper).
  - `.vscode/settings.json` and `.vscode/extensions.json` so first-clone VS Code users get rust-analyzer + clippy + ESLint fix-on-save + workspace-aware hidden folders out of the box.
  - `.nvmrc` + `package.json` `engines` field pinning Node >=22 (matches CI + Dockerfile).
  - `.github/ISSUE_TEMPLATE/bug_report.yml` and `feature_request.yml` (replaces minimal `.md` stubs) — YAML form templates with severity dropdowns, scope estimates, surface-impact checkboxes.
  - `.github/ISSUE_TEMPLATE/config.yml` — disables blank issues, surfaces the security-disclosure path (private vulnerability reporting) above all templates.
  - `.github/pull_request_template.md` rewritten with explicit lane checkboxes, owner-routing surface-impact section, risk + rollback, and linked-issue placeholder.

### Changed

- `LAUNCH_CHECKLIST.md` reconciled against the current branch — every blocker that's been shipped is now marked ✅ with file/path pointers; only the genuinely-open items keep a status emoji. README banner updated to match (HSTS was incorrectly listed as open; it's been implemented as `max-age=63072000; includeSubDomains; preload`).
- `backend/src/handlers/auth.rs` module-doc no longer claims HSTS is missing.

### Fixed

- `just doctor` recipe initially had backticks in an `@echo` that accidentally exec'd `just install-tools` as a side effect; switched to single quotes.

- Phase 5b — runtime verification + fork-readiness pass.
  - All 187 backend tests now pass under `cargo test --workspace --locked`; insta baselines for `ApiError` accepted (20 `.snap` files committed under `backend/src/snapshots/`).
  - Real `cargo-public-api` baseline written to `agent/public-api/sh-domain.txt` (replaces placeholder; ~898 lines, 381 public items).
  - 61 Vitest cases pass; coverage config moved to dedicated `frontend/vitest.config.ts` to work around vite 8 / vitest 2 type-resolution clash.
  - `.github/dependabot.yml` covering Cargo, npm, and GitHub Actions on a weekly Monday cadence with grouped minor/patch updates.
  - Prominent README banner clarifying the demo / not-yet-production-deployable status (auth gaps, missing email column, no HSTS).
  - `backend/src/handlers/auth.rs` module-doc enumerates the four remaining auth gaps (no email, no self-serve reset, no OAuth/passkey, no edge HSTS).

### Changed

- `LICENSE` — proprietary terms made explicit (named-developer share, no public redistribution, replace with OSS license if/when public).
- `backend/Cargo.toml` workspace license changed from `MIT` to `LicenseRef-SignalHouse-Proprietary` so SBOMs and metadata reflect actual terms.
- `justfile` `fast` lane: drop `--lib --bins` filter (signalhouse-backend is bin-only; `--lib` errored). Now runs full workspace tests.
- Inherit `[workspace.lints]` into the root `signalhouse-backend` package via `[lints] workspace = true`; declare `cfg(loom)` as a known cfg so `loom_token_bucket.rs` doesn't trip `unexpected_cfgs`.
- `agent/unsafe-ledger.toml` audit script (`scripts/audit_unsafe.sh`) now uses POSIX-portable `[[:space:]]` so it works under BSD sed on macOS.
- `ApiError` enum + `code` constants + `ApiResult` alias marked `#[allow(dead_code)]` with a why-comment until handlers migrate to them in Phase 6.

### Fixed

- `prop_assert_eq!` / `prop_assert!` calls in `crates/sh-domain/tests/properties.rs` switched from format-arg captures to explicit positional args (proptest macros can't expand format-arg captures).
- Borrow-checker error in `ratelimit.rs` test helper `header_map`: convert `&str` to `HeaderName::from_bytes` before insertion.
- Test parallelism race on `CLEANUP_ENABLED` env var in `cleanup.rs::tests` — env-touching tests now serialize through a `Mutex<()>`.
- Frontend lockfile regenerated with `--include=optional` so `npm ci` (used by `just medium`) succeeds for all platform-specific esbuild binaries.

### Earlier — Phase 5 (workspace expansion + release pipeline)

- Phase 5 — workspace expansion + release pipeline.
  - New `sh-application` crate: port-trait scaffold (Clock, IdGen, UserRepo, ThreadRepo, PostRepo). No adapters wired yet.
  - New `xtask` crate: Rust-based dev task runner (`cargo xtask audit-unsafe / audit-lanes / install-tools`).
  - New `.github/workflows/release.yml`: tag-triggered release pipeline. Runs `public-api` diff, generates a CycloneDX SBOM, drafts a GitHub Release.
  - `/metrics` endpoint: Prometheus-format counters/gauges (request count, in-flight, db-pool saturation).
  - `/health/db` upgraded to report pool saturation (`active`, `idle`, `max`).
  - `ARCHITECTURE.md`: cross-crate mermaid diagram + layer rules.
  - This `CHANGELOG.md` (Keep a Changelog format).

### Changed

- All third-party GitHub Actions in `.github/workflows/` pinned to commit SHAs.
- `README.md` rewritten for clarity; points new contributors at `agent/AGENTS.md`.
- `CONTRIBUTING.md` expanded with the conventional-commits + lane-discipline rules.

### Phase 4 — Proof surface (shipped)

- Property tests for `sh-domain` parsers (`tests/properties.rs`, proptest).
- Insta snapshot tests for every `ApiError` variant (`src/error.rs::snapshots`).
- Loom scaffold for token-bucket capacity invariant (`tests/loom_token_bucket.rs`).
- Backend test gap fills: ratelimit concurrency, IP-bucket, `client_ip` XFF parsing, vault NDA version-bump contract.
- Frontend Vitest + MSW wired; 45-test parity suite for `branded.ts` parsers vs Rust `sh-domain`.
- `cargo-mutants` config scoped to `sh-domain`; `just mutants` recipe.

### Phase 3 — Contract surface (shipped)

- `backend/` becomes a Cargo workspace; `[workspace.package]` shared edition/MSRV/license.
- New `sh-domain` crate: typed IDs (`UserId`/`ThreadId`/…), validated value objects (`DisplayName`/`Username`/`RoomSlug`/`PostContent`), `DomainError` with stable codes.
- `cargo-public-api` baseline at `agent/public-api/sh-domain.txt`; `release` lane diffs.
- Frontend mirror: `frontend/src/types/branded.ts` with branded ID types and parser parity.

### Phase 2 — Policy + Diagnostic (shipped)

- `backend/src/error.rs`: `ApiError` enum with stable `code` strings + JSON `IntoResponse`.
- `backend/src/request_id.rs`: middleware that mints/propagates `x-trace-id` and threads it through tracing spans.
- `backend/deny.toml`: cargo-deny config (license allowlist, advisories, dep bans, source restrictions).
- `.gitleaks.toml`: secret scanner config with allowlists.
- `SECURITY.md` rewritten with disclosure SLA + safe-harbour terms.
- `CODEOWNERS` mirrored against `agent/owner-map.json` (role-aliased for the post-team-growth case).
- CI gains `security` + `structural-audits` jobs.

### Phase 1 — Navigation surface (shipped)

- `agent/` directory established:
  - `AGENTS.md` — repo TL;DR + repo map + the loop + where-to-put-X + foot-guns.
  - `owner-map.json` — path-glob → required reviewers.
  - `test-map.json` — path-glob → covering lanes/tests.
  - `proof-lanes.toml` — declarative lane contract (fast/medium/deep/security/release/e2e).
  - `generated-zones.toml` — files agents must NOT hand-edit.
  - `unsafe-ledger.toml` — every `unsafe` block, audited.
  - `repair-packets/` — canned recipes for common changes.
- `justfile` expanded to expose all lanes + audit/install helpers.
- `.config/nextest.toml` (mirrored at `backend/.config/nextest.toml`): default + ci + deep profiles.
- `scripts/audit_unsafe.sh` and `scripts/audit_lanes.sh`: enforce ledger and lane consistency.

---

## [0.1.0] — 2026-04 production cut (pre-MSS)

The initial pre-MSS production-ready release captured by `AUDIT_REPORT.md` and
`LAUNCH_CHECKLIST.md`. Major capabilities at this version: invite-only signup,
username/password auth (argon2id), httpOnly cookie + Bearer + API tokens with
per-token rate limiting, posts/threads/rooms, DMs (with `members_only` NDA gate),
Vault NDA tier with SHA-256 anchored signatures, GDPR self-export and self-delete,
admin synthetic-account toggle, MCP server binary with 16 tools.

[Unreleased]: https://github.com/bentaylor/signal-house/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/bentaylor/signal-house/releases/tag/v0.1.0
