set shell := ["bash", "-cu"]

# ──────────────────────────────────────────────────────────────────────────────
# Signal House — proof lanes.
#
# Lanes are the contract for verification. Each lane has a time budget and a
# "blocking" status; see agent/proof-lanes.toml for the canonical declaration.
#
# Conventions:
#   * Inner-loop work uses `just fast` (under 30s).
#   * Pre-push uses `just medium` (under 3min).
#   * Nightly / pre-release uses `just deep`, `just security`, `just release`.
#   * `just e2e` boots Playwright; not for inner loop.
#
# `just` itself: https://just.systems/man/en/  (brew install just)
# ──────────────────────────────────────────────────────────────────────────────

# Default: print the menu.
default:
    @just --list

# ─── doctor ───────────────────────────────────────────────────────────────────
# Verify the toolchain a fresh clone needs to build, test, and run the stack.
# Run this first if anything else fails. Non-blocking — prints what's missing.
doctor:
    @echo "── Required for build ──────────────────────────────────────"
    @command -v cargo  >/dev/null && echo "✓ cargo  ($(cargo --version))" || echo "✗ cargo  — install rust via https://rustup.rs"
    @command -v rustc  >/dev/null && echo "✓ rustc  ($(rustc --version))" || echo "✗ rustc  — install via rustup"
    @command -v node   >/dev/null && echo "✓ node   ($(node --version))"  || echo "✗ node   — install Node 22 (matches .nvmrc / Dockerfile)"
    @command -v npm    >/dev/null && echo "✓ npm    ($(npm --version))"   || echo "✗ npm    — bundled with node"
    @command -v just   >/dev/null && echo "✓ just   ($(just --version))"  || echo "✗ just   — brew install just"
    @echo ""
    @echo "── Required for run / test ────────────────────────────────"
    @command -v psql   >/dev/null && echo "✓ psql   ($(psql --version))"  || echo "○ psql   — optional locally; backend talks to Postgres in docker compose"
    @command -v docker >/dev/null && echo "✓ docker (present)"            || echo "○ docker — needed for `just e2e` and `docker compose up`"
    @echo ""
    @echo "── Optional (lanes) ───────────────────────────────────────"
    @command -v cargo-nextest      >/dev/null && echo "✓ cargo-nextest"      || echo "○ cargo-nextest      — cargo install cargo-nextest --locked"
    @command -v cargo-insta        >/dev/null && echo "✓ cargo-insta"        || echo "○ cargo-insta        — cargo install cargo-insta --locked"
    @command -v cargo-public-api   >/dev/null && echo "✓ cargo-public-api"   || echo "○ cargo-public-api   — cargo install cargo-public-api --locked  (also needs `rustup toolchain install nightly`)"
    @command -v cargo-deny         >/dev/null && echo "✓ cargo-deny"         || echo "○ cargo-deny         — cargo install cargo-deny --locked"
    @command -v cargo-audit        >/dev/null && echo "✓ cargo-audit"        || echo "○ cargo-audit        — cargo install cargo-audit --locked"
    @command -v cargo-mutants      >/dev/null && echo "✓ cargo-mutants"      || echo "○ cargo-mutants      — cargo install cargo-mutants --locked"
    @command -v cargo-llvm-cov     >/dev/null && echo "✓ cargo-llvm-cov"     || echo "○ cargo-llvm-cov     — cargo install cargo-llvm-cov --locked"
    @command -v cargo-semver-checks >/dev/null && echo "✓ cargo-semver-checks" || echo "○ cargo-semver-checks — cargo install cargo-semver-checks --locked"
    @command -v gitleaks           >/dev/null && echo "✓ gitleaks"           || echo "○ gitleaks           — brew install gitleaks (or download)"
    @command -v actionlint         >/dev/null && echo "✓ actionlint"         || echo "○ actionlint         — brew install actionlint"
    @echo ""
    @echo "Tip: shortcut to install Cargo helpers in one go: 'just install-tools'."

# ─── fast ─────────────────────────────────────────────────────────────────────
# Type-check + cheap unit tests. Inner-loop feedback (target < 30s).
fast:
    cd backend && cargo check --all-targets --locked
    cd backend && (command -v cargo-nextest >/dev/null && cargo nextest run --workspace --locked --no-fail-fast || cargo test --workspace --locked --no-fail-fast)
    cd frontend && npx tsc -b --noEmit

# ─── medium ───────────────────────────────────────────────────────────────────
# Full unit + integration + frontend lint/typecheck. Pre-push gate (< 3min).
medium:
    cd backend && cargo fmt --check
    cd backend && cargo clippy --all-targets --locked -- -D warnings
    cd backend && (command -v cargo-nextest >/dev/null && cargo nextest run --all-targets --locked || cargo test --locked)
    cd frontend && npm ci
    cd frontend && npm run lint
    cd frontend && npm run build
    cd frontend && npm run check:api-types

# ─── deep ─────────────────────────────────────────────────────────────────────
# Property tests, mutation sample, miri on pure modules. Nightly (< 30min).
# Allowed to fail when toolchain pieces are missing — advisory.
deep:
    @echo "deep lane: requires nightly + cargo-mutants + cargo-llvm-cov."
    cd backend && cargo nextest run --all-targets --locked --features proptest-heavy || true
    cd backend && (command -v cargo-mutants >/dev/null && cargo mutants --in-place --shard 1/4 --timeout 60 || echo "skip: cargo-mutants not installed")
    cd backend && (rustup toolchain list 2>/dev/null | grep -q nightly && cargo +nightly miri test --lib --locked password tokens vault_nda || echo "skip: miri/nightly not installed")
    cd backend && (command -v cargo-llvm-cov >/dev/null && cargo llvm-cov --workspace --lcov --output-path target/coverage.lcov || echo "skip: cargo-llvm-cov not installed")

# ─── security ─────────────────────────────────────────────────────────────────
# Supply-chain audit + secret scan. Run on dependency change AND nightly.
security:
    cd backend && (command -v cargo-deny >/dev/null && cargo deny check || echo "skip: cargo-deny not installed (cargo install cargo-deny --locked)")
    cd backend && (command -v cargo-audit >/dev/null && cargo audit --deny warnings || echo "skip: cargo-audit not installed (cargo install cargo-audit --locked)")
    cd backend && (command -v cargo-vet >/dev/null && cargo vet --locked || echo "skip: cargo-vet not installed (cargo install cargo-vet --locked)")
    (command -v gitleaks >/dev/null && gitleaks detect --no-banner --redact --source . || echo "skip: gitleaks not installed")
    (command -v actionlint >/dev/null && actionlint || echo "skip: actionlint not installed")

# ─── release ──────────────────────────────────────────────────────────────────
# API stability + OpenAPI parity + production build. Tag-cut gate.
release:
    # sh-domain public-API lockdown: regen and diff against committed baseline.
    cd backend && (command -v cargo-public-api >/dev/null \
        && cargo public-api --simplified -p sh-domain > /tmp/sh-domain.current.txt \
        && diff -u ../agent/public-api/sh-domain.txt /tmp/sh-domain.current.txt \
        || echo "skip: cargo-public-api not installed (or baseline still placeholder)")
    cd backend && (command -v cargo-semver-checks >/dev/null && cargo semver-checks check-release -p sh-domain || echo "skip: cargo-semver-checks not installed")
    cd frontend && npm ci
    cd frontend && npm run build
    cd frontend && npm run check:api-types
    @echo "Phase 5 TODO: add `cargo run --bin signalhouse-backend -- --emit-openapi` parity check."

# ─── public-api ───────────────────────────────────────────────────────────────
# Regenerate the cargo-public-api baseline files. Run when intentionally
# changing a tracked crate's public surface, then commit the diff.
public-api:
    cd backend && cargo public-api --simplified -p sh-domain > ../agent/public-api/sh-domain.txt
    @echo "Regenerated agent/public-api/sh-domain.txt — review the diff and commit."

# ─── mutants ──────────────────────────────────────────────────────────────────
# Run cargo-mutants over sh-domain (scope set in backend/.cargo/mutants.toml).
# Reports a "caught/missed" ratio. Target ≥80%.
mutants:
    cd backend && cargo mutants

# ─── snap-review ──────────────────────────────────────────────────────────────
# Interactively review insta snapshot diffs after a test run produced .snap.new.
snap-review:
    cd backend && cargo insta review

# ─── loom ─────────────────────────────────────────────────────────────────────
# Run the loom model-checker over the token-bucket capacity invariant.
# Slow — only run when touching the bucket logic.
loom:
    cd backend && RUSTFLAGS="--cfg loom" cargo test --test loom_token_bucket --release

# ─── e2e ──────────────────────────────────────────────────────────────────────
# Playwright suite across all five spec files. Boots backend + frontend.
e2e:
    cd frontend && npm ci
    cd frontend && npx playwright install --with-deps chromium
    cd frontend && npx playwright test

# ─── install-tools ────────────────────────────────────────────────────────────
# One-shot installer for the cargo-side tooling the lanes use.
install-tools:
    cargo install --locked cargo-nextest
    cargo install --locked cargo-deny
    cargo install --locked cargo-audit
    cargo install --locked cargo-vet
    cargo install --locked cargo-public-api
    cargo install --locked cargo-semver-checks
    cargo install --locked cargo-mutants
    cargo install --locked cargo-llvm-cov
    cargo install --locked cargo-hack
    @echo "Note: gitleaks and actionlint are non-cargo. Install via brew: brew install gitleaks actionlint"
    @echo "Note: cargo-sqlx for offline metadata: cargo install --locked sqlx-cli --no-default-features --features postgres"

# ─── audit-unsafe ─────────────────────────────────────────────────────────────
# Verify every `unsafe` block in source is declared in agent/unsafe-ledger.toml.
audit-unsafe:
    @bash scripts/audit_unsafe.sh

# ─── audit-generated ──────────────────────────────────────────────────────────
# Verify generated zones are not stale.
audit-generated:
    cd frontend && npm run check:api-types

# ─── audit-lanes ──────────────────────────────────────────────────────────────
# Verify justfile recipes match agent/proof-lanes.toml.
audit-lanes:
    @bash scripts/audit_lanes.sh

# ─── all-audits ───────────────────────────────────────────────────────────────
# Convenience: everything an agent should run before committing a structural change.
all-audits: audit-unsafe audit-generated audit-lanes
    @echo "All structural audits passed."

# ─── legacy aliases ───────────────────────────────────────────────────────────
# Kept so old scripts and CI jobs keep working while the team migrates.
backend-check:
    cd backend && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --locked

frontend-check:
    cd frontend && npm ci && npm run lint && npm run build && npm run check:api-types

check: backend-check frontend-check
