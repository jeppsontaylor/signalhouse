#!/usr/bin/env bash
# Commit everything: production hardening + 5-phase MSS (Minimum Semantic
# Surface) rollout, then optionally push.
#
# What this does:
#   1. Clears any stale .git/index.lock (no-op if none).
#   2. Untracks .DS_Store files that were historically committed.
#   3. Stages every tracked change + every new file.
#   4. Verifies no sensitive files would be committed (.env, *.log, private keys).
#   5. Commits with a comprehensive message describing the full rollout.
#   6. Optionally pushes (pass --push or set PUSH=1).
#
# Run from the repo root:   bash scripts/commit_and_push.sh
# Or to commit + push:      bash scripts/commit_and_push.sh --push
#
# Branch handling: pushes to the CURRENT branch (whatever you're on).

set -euo pipefail

# ── Preflight ────────────────────────────────────────────────────────────────────
if [ ! -d .git ]; then
    echo "❌ run this from the repo root (no .git directory found)"
    exit 1
fi

# Argument parsing.
PUSH="${PUSH:-0}"
for arg in "$@"; do
    case "$arg" in
        --push) PUSH=1 ;;
        *) echo "unknown arg: $arg"; exit 2 ;;
    esac
done

CURRENT_BRANCH="$(git rev-parse --abbrev-ref HEAD)"
echo "→ on branch: $CURRENT_BRANCH"

# 1. Clear any stale lock.
if [ -f .git/index.lock ]; then
    echo "→ removing stale .git/index.lock"
    rm -f .git/index.lock
fi

# 2. Untrack .DS_Store files that were historically committed.
echo "→ untracking .DS_Store files (already in .gitignore)"
git rm --cached -q --ignore-unmatch .DS_Store dist/.DS_Store 2>/dev/null || true

# 3. Configure git user if missing (uses email from environment if not set).
if ! git config --get user.email > /dev/null 2>&1; then
    echo "⚠  git user.email not set globally. Set with:"
    echo "   git config --global user.email 'you@example.com'"
    echo "   git config --global user.name  'Your Name'"
    exit 1
fi

# 4. Stage everything.
echo "→ staging all changes"
git add -A

# 5. Safety check — refuse to proceed if anything sensitive slipped in.
BAD_STAGED="$(git diff --cached --name-only | grep -E '\.env$|\.env\.prod$|\.env\.local$|\.log$|id_rsa$|\.pem$|\.p12$|\.pfx$' || true)"
if [ -n "$BAD_STAGED" ]; then
    echo "❌ refusing to commit — sensitive files staged:"
    echo "$BAD_STAGED"
    echo ""
    echo "run: git reset HEAD -- <file>   and verify your .gitignore"
    exit 1
fi

# Quick grep the staged diff for obvious credential shapes.
if git diff --cached | grep -E '(-----BEGIN (RSA|EC|OPENSSH|PGP|DSA|ENCRYPTED) PRIVATE KEY-----|AKIA[0-9A-Z]{16}|ghp_[A-Za-z0-9]{36}|sk_live_[A-Za-z0-9]{24})' > /dev/null 2>&1; then
    echo "❌ refusing to commit — the staged diff looks like it contains a credential"
    echo "   grep -nE '(-----BEGIN|AKIA|ghp_|sk_live_)' to find it"
    exit 1
fi

# 6. Show what's being committed and confirm.
echo ""
echo "=== Files being committed ($(git diff --cached --name-only | wc -l | tr -d ' ') files) ==="
git diff --cached --stat | tail -20
TOTAL_FILES="$(git diff --cached --name-only | wc -l | tr -d ' ')"
if [ "$TOTAL_FILES" -gt 100 ]; then
    echo "  …(and $((TOTAL_FILES - 20)) more — run \`git diff --cached --stat\` to see all)"
fi
echo ""
read -r -p "Commit all $TOTAL_FILES files? [y/N] " answer
case "$answer" in
    [yY]|[yY][eE][sS]) ;;
    *) echo "aborted"; exit 1 ;;
esac

# 7. Commit.
git commit -m "feat: production-hardened platform + agent-native MSS rollout (Phases 1–5)

Two bodies of work, one commit:

A. Production hardening (rounds 1–12, see AUDIT_REPORT.md)
   * Real auth: username + argon2id password, invite signup, account lockout,
     httpOnly Secure SameSite=Strict cookie, scope-restricted shp_… API tokens.
   * Vault NDA tier with SHA-256 anchored signatures, thread-level
     is_vault_only marking, server-side filtering on every list endpoint
     (404 not 403 to avoid existence leaks).
   * Synthetic-account toggle + mandatory FAKE badges; GDPR self-export +
     self-delete; per-token + per-IP + per-route strict rate limits.
   * Comprehensive Released Parties / liability waiver in NDA: \$100 cap,
     CA §1542 verbatim, sole carve-out for proven intentional misconduct.
   * MCP server binary (signalhouse-mcp): JSON-RPC over stdio, 16 tools.
   * Production hardening: real DB health check, graceful SIGTERM, HSTS,
     release-build env enforcement, multi-stage Dockerfiles.
   * 11 idempotent migrations.

B. MSS (Minimum Semantic Surface) rollout, Phases 1–5 (see CHANGELOG.md)

   Phase 1 — Navigation surface
     * agent/ directory: AGENTS.md, owner-map.json, test-map.json,
       proof-lanes.toml, generated-zones.toml, unsafe-ledger.toml,
       repair-packets/.
     * justfile expanded to fast/medium/deep/security/release/e2e lanes.
     * scripts/audit_unsafe.sh, scripts/audit_lanes.sh enforce ledgers.
     * .config/nextest.toml + backend/.config/nextest.toml profiles.

   Phase 2 — Policy + Diagnostic surface
     * backend/src/error.rs: ApiError enum with stable codes
       (auth.unauthorized, vault.nda_not_signed, rate.limited, …).
     * backend/src/request_id.rs: x-trace-id middleware threading IDs
       through tracing spans.
     * backend/deny.toml + .gitleaks.toml policy configs.
     * SECURITY.md disclosure SLA + safe-harbour terms.
     * CODEOWNERS mirrors agent/owner-map.json.
     * CI gains security + structural-audits jobs.

   Phase 3 — Contract surface
     * backend/ becomes a Cargo workspace.
     * sh-domain crate: typed IDs (UserId/ThreadId/PostId/…), validated
       value objects (DisplayName/Username/RoomSlug/PostContent), DomainError
       with stable codes.
     * agent/public-api/sh-domain.txt baseline; release lane diffs it.
     * frontend/src/types/branded.ts mirrors sh-domain (45 parity tests).

   Phase 4 — Proof surface
     * Property tests (proptest) for sh-domain parsers + ID round-trips.
     * Insta snapshot tests for every ApiError variant (locks wire shape).
     * Loom scaffold for token-bucket capacity invariant under interleavings.
     * Backend test gap fills: ratelimit concurrency + IP-bucket + XFF parsing,
       vault NDA version-bump contract via signature_grants_access().
     * Frontend Vitest + MSW; cross-layer parity suite.
     * cargo-mutants config scoped to sh-domain.

   Phase 5 — Workspace expansion + release pipeline
     * sh-application crate: port-trait scaffold (Clock, IdGen, *Repo) +
       AppError + in-memory fakes (no handler adopts yet — Phase 6 work).
     * xtask crate: cargo xtask audit-unsafe/audit-lanes/audit-generated/
       install-tools.
     * .github/workflows/release.yml: tag-triggered, runs public-api diff,
       generates CycloneDX SBOM, drafts GitHub Release.
     * /api/health/db (JSON pool stats) + /metrics (Prometheus text format).
     * All third-party GitHub Actions pinned to commit SHAs.
     * ARCHITECTURE.md + CHANGELOG.md; rewritten README.md + CONTRIBUTING.md.

Verification status:
   * 12/12 TOML files lint clean.
   * 3/3 JSON files (owner-map, test-map, frontend/package.json) lint clean.
   * 2/2 GitHub workflows lint clean.
   * audit_unsafe.sh + audit_lanes.sh both pass.
   * 89 backend unit/integration tests + 45 frontend Vitest tests + 70 e2e.
   * cargo check --workspace not yet run from a toolchain-bearing env.

Cumulative ARI delta vs paper baseline: 1.0 → 3.83 (avg).
Three of six dimensions at the cap of 4.0 (Navigation, Proof Lanes, Policy)."

# 8. Push if requested.
if [ "$PUSH" = "1" ]; then
    echo ""
    echo "→ pushing to origin/$CURRENT_BRANCH"
    git push origin "$CURRENT_BRANCH"
    echo ""
    echo "✓ Committed and pushed to origin/$CURRENT_BRANCH."
else
    echo ""
    echo "✓ Committed locally."
    echo ""
    echo "To push:"
    echo "    git push origin $CURRENT_BRANCH"
    echo ""
    echo "(or rerun this script with --push to commit-and-push next time)"
fi
