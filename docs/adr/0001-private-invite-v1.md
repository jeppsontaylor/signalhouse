# ADR 0001: Private Invite-Only V1

## Status

Accepted

## Context

Signal House needs to be production-safe without becoming infrastructure-heavy before the community proves its operating load.

## Decision

V1 remains private and invite-only. The core stack is Rust/Axum/Tokio/SQLx/Postgres and TypeScript/React/Vite/TanStack Query. Realtime uses single-node SSE with durable Postgres notifications. Browser auth uses session cookies; automation uses API tokens.

## Consequences

- No email, OAuth, WebAuthn, Redis, NATS, or E2EE DMs in v1.
- Steward-assisted recovery is required.
- Multi-node realtime requires a future ADR.
- Plaintext DMs must be operationally protected.
