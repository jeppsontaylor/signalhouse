# Architecture

Cross-crate boxes-and-arrows view. For runtime / data-flow detail see
[docs/architecture.md](docs/architecture.md). For lane / proof-surface layout
see [agent/AGENTS.md](agent/AGENTS.md).

## Crate graph

```mermaid
flowchart LR
    subgraph backend["backend/  (Cargo workspace)"]
        domain["sh-domain<br/><i>typed IDs · value objects · DomainError</i><br/>NO i/o deps"]
        application["sh-application<br/><i>port traits · use-case shells</i><br/>Phase 5: scaffold only"]
        api["signalhouse-backend<br/><i>axum routes · handlers · main()</i><br/>API server bin"]
        mcp["signalhouse-mcp<br/><i>JSON-RPC 2.0 stdio</i><br/>16 tools"]
        xtask["xtask<br/><i>dev tasks (audit-unsafe, audit-lanes, …)</i>"]
    end

    subgraph frontend["frontend/  (Vite + React)"]
        types["src/types/branded.ts<br/><i>mirrors sh-domain</i>"]
        gen["src/api/generated.ts<br/><i>generated from openapi.json</i>"]
        client["src/api/client.ts"]
        ui["src/pages/, src/components/, src/context/"]
    end

    subgraph external[" "]
        pg[("Postgres 16<br/>(forward-only migrations)")]
        agentClient["MCP-speaking AI agents"]
        browser["Browser users"]
    end

    api -->|sqlx queries| pg
    api -->|emits| openapi["backend/openapi.json"]
    openapi -->|generates| gen
    api -.->|"adopts (Phase 6+)"| application
    application -.->|"depends on"| domain
    api -->|depends on| domain
    mcp -->|HTTP via ureq| api
    mcp <-->|stdio JSON-RPC| agentClient
    types -.->|"contract mirror"| domain
    client --> gen
    ui --> client
    ui --> types
    browser -->|HTTPS| api

    classDef pure fill:#e8f5e9,stroke:#2e7d32
    classDef io fill:#fff3e0,stroke:#e65100
    classDef gen fill:#e1f5fe,stroke:#0277bd,stroke-dasharray:5
    class domain,application pure
    class api,mcp io
    class openapi,gen gen
```

## Layer rules

| Layer | What it knows | What it doesn't |
|-------|---------------|-----------------|
| `sh-domain` | Types, validation rules, stable error codes | Anything async, any framework, any DB |
| `sh-application` | Use cases, port traits | Concrete adapters, axum, sqlx |
| `signalhouse-backend` | HTTP routes, axum extractors, sqlx, error mapping | Domain validation logic (delegates) |
| `signalhouse-mcp` | JSON-RPC 2.0 + stdio + ureq HTTP client | The Postgres pool, the JWT secret |

## Public API surface

Three contracts are locked:

1. **HTTP wire** — `backend/openapi.json` (generated), diff-checked in the `release` lane against frontend's `generated.ts`.
2. **Rust public API of `sh-domain`** — `agent/public-api/sh-domain.txt` (cargo-public-api baseline), diff-checked in `release`.
3. **Stable error codes** — every `ApiError` variant emits a `code` string captured by snapshot tests in `backend/src/error.rs::snapshots`. Listed in `agent/AGENTS.md` foot-guns.

A change to any of these triggers `@api-lead` review (see `agent/owner-map.json`).

## Crate addition policy

Adding a new workspace crate:

1. It must have a clear single responsibility that doesn't fit any existing crate.
2. Pure crates (no axum/sqlx/tokio) get stricter lints and a `cargo public-api` baseline.
3. New crate ⇒ add an entry to `agent/owner-map.json`, update this diagram.
4. If the crate becomes a public API surface, register a generated zone in `agent/generated-zones.toml`.

## What this diagram doesn't show

- The backend has internal modules (`auth`, `password`, `tokens`, `ratelimit`, `usage`, `cleanup`, `settings`, `vault_nda`, `request_id`, `error`) that don't yet have crate boundaries — they're modules within the `signalhouse-backend` crate. Phase 6+ will likely extract `sh-adapters-postgres`, `sh-adapters-jwt`, and `sh-adapters-argon2` from these.
- The Vault NDA legal text lives in `backend/src/vault_nda.rs` (not `sh-domain`) because it's owner-gated by `@security-lead` + `@legal-reviewer` and bumping its version invalidates every existing signature. Moving it across a crate boundary deserves a dedicated review window.

## Phase rollout map

The current state is the result of the MSS rollout described in
[`docs/adr/`](docs/adr/) (ADR for Phases 1–5). Future phases:

| Phase | Status | Headline |
|-------|--------|----------|
| 1 | ✅ shipped | `agent/` directory: AGENTS.md, owner-map, test-map, lanes, ledgers |
| 2 | ✅ shipped | Policy + Diagnostic: deny.toml, gitleaks, ApiError stable codes, x-trace-id |
| 3 | ✅ shipped | Contract: `sh-domain` crate, typed IDs, value objects, public-api lockdown |
| 4 | ✅ shipped | Proof: property tests, insta snapshots, loom scaffold, frontend Vitest |
| 5 | ✅ shipped | Workspace expansion (`sh-application`, `xtask`), release CI, /metrics, perf |
| 6 | future | Use-case extraction: handlers adopt `sh-application` services |
| 7 | future | Adapter split: `sh-adapters-postgres`, `sh-adapters-jwt`, `sh-adapters-argon2` |
| 8 | future | OpenAPI-fetch frontend client; delete hand-rolled `client.ts` |
| 9 | future | HA rate limiter (Redis adapter) when going multi-node |
