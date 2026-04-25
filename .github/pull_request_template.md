<!--
Thanks for sending a change. Keep the title under 70 chars; put detail here.
Conventional Commits prefixes (feat:/fix:/chore:/docs:/refactor:/test:) are
encouraged but not enforced. See CONTRIBUTING.md.
-->

## Summary

<!-- 1–3 bullets on what changed and *why*. The "what" is the diff; the
"why" is what reviewers care about. -->

-

## Test plan

<!-- Which lanes did you run, and what did they prove? Check what applies. -->

- [ ] `just fast` (cargo check + nextest + frontend tsc)
- [ ] `just medium` (fmt + clippy + full tests + frontend lint/build/types)
- [ ] `just security` (deny + audit + gitleaks)
- [ ] Manual UI walkthrough — what flow did you exercise?
- [ ] Migration reviewed (forward-only, idempotent, see `agent/owner-map.json`)

## Surface impact

<!-- Tick anything you touched. Each one has owner-approval routing in
agent/owner-map.json + CODEOWNERS. -->

- [ ] Public API contract (sh-domain pub items, OpenAPI shape, ApiError codes) → security-lead + api-lead
- [ ] Database schema (migrations, FKs, RLS) → schema-lead
- [ ] Auth / NDA / rate limit → security-lead
- [ ] CI / release workflow → build-lead
- [ ] Pure docs / agent/ scaffolding → no review gate

## Risk + rollback

<!-- One sentence each. If "low risk", say so. If risky, say what could go
wrong and how to undo without losing data. -->

- **Risk:**
- **Rollback:**

## Linked issues

<!-- "Closes #123" autoresolves on merge. -->

Closes #
