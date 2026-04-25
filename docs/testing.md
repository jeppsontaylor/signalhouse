# Testing

## Local Verification

Backend:

```bash
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

Frontend:

```bash
cd frontend
npm ci
npm run lint
npm run build
npm run check:api-types
```

## Backend Integration Targets

Add integration coverage for:

- Invite claiming and signup races
- Login lockout windows and unknown-user timing behavior
- Vote transitions and changed-mind reactions
- API token scope denial on admin and write routes
- CSRF rejection for cookie-authenticated mutations
- GDPR export/delete behavior
- Migration idempotency against a fresh Postgres
- SSE notification persistence and reconnect behavior

## Playwright Standards

- Use `webServer` from Playwright config.
- Prefer role, label, and text locators.
- Do not use arbitrary sleeps.
- Use isolated seeded state per spec.
- Keep a small production smoke suite separate from broad development coverage.
- Retain traces/screenshots/video on retry/failure.

## Load/Security Checks

Target scenarios:

- Commons feed
- Thread create/reply
- DM send/list/read
- Login and lockout
- SSE reconnect bursts
- Invite validation abuse

Recommended tools: k6 or vegeta.
