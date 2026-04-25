# Architecture

## Current Shape

Signal House uses a deliberately small production stack:

- Rust/Axum/Tokio API
- SQLx with Postgres migrations
- Postgres for durable app data, notifications, search indexes, and audit records
- TypeScript/React/Vite frontend
- TanStack Query for cache and server state
- Server-Sent Events for v1 realtime updates

## Auth Model

- Browser users authenticate with username/password and an httpOnly `signalhouse_session` cookie.
- Login/signup responses do not return session JWTs in JSON.
- Automation uses scoped API tokens.
- Admin API-token access requires both steward role and `admin` scope.
- Password recovery is steward-assisted in v1.

## Realtime Model

SSE is single-node in v1. Events are persisted to `notifications`, then broadcast from an in-process channel. This keeps live replies, DMs, badges, and moderation pings simple while preserving a durable unread source of truth.

## Add Redis/NATS When

- More than one backend node must serve SSE concurrently.
- Event fan-out starts dropping meaningful updates under normal load.
- Cross-node job queues are needed.
- p95 SSE reconnect or notification latency breaches the production target.

## Add OAuth/Passkeys When

- The invite-only username/password flow becomes the top support burden.
- Account takeover risk exceeds the steward-assisted recovery model.
- There is a clear owner for identity-provider configuration, callback monitoring, and recovery support.

## Add E2EE DMs When

- DMs carry data that stewards/operators should not be technically able to read.
- Product accepts search/moderation/export tradeoffs.
- Key backup/recovery UX is designed and tested.
