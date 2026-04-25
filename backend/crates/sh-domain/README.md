# sh-domain

Pure domain types for Signal House — typed IDs, validated value objects,
`DomainError`. Zero dependencies on axum, sqlx, tokio, or any I/O framework.

## What's here

| Module | Contents |
|--------|----------|
| `ids` | `UserId`, `ThreadId`, `PostId`, `RoomId`, `InvitationId`, `TokenId`, `NdaSignatureId` — newtype `Uuid` wrappers with `serde(transparent)`. |
| `values` | `DisplayName`, `Username`, `RoomSlug`, `PostContent` — validated value objects with `parse(&str) -> Result<Self, DomainError>` constructors. |
| `error` | `DomainError` enum with stable `code()` strings (`validation.display_name_chars`, etc.). |

## Why a separate crate?

Three reasons:

1. **Speed.** Pure Rust, no I/O deps → compiles in seconds, tests in
   milliseconds. The `fast` proof lane runs `sh-domain` tests in well under
   the 30-second budget.
2. **Reuse.** Tools that don't need the HTTP server (the MCP binary, future
   CLI, future migration validator) can depend on `sh-domain` without
   pulling axum/tokio/sqlx.
3. **Lockdown.** `cargo public-api -p sh-domain` produces a clean baseline
   that doesn't drift on every handler change. CI compares against
   `agent/public-api/sh-domain.txt`.

## Adoption pattern

Existing handlers use `String` for IDs. We migrate one handler at a time:

```rust
// Before (still compiles, still works):
async fn get_user(Path(id): Path<String>) -> ... { ... }

// After:
use sh_domain::UserId;
async fn get_user(Path(id): Path<UserId>) -> ... { ... }
```

Both forms coexist. Don't churn the whole tree — adopt newtypes when you're
already touching a handler for another reason.

## Adding a new type

1. Decide it's a real domain concept, not a one-off.
2. Add the type to the appropriate module.
3. Re-export from `lib.rs`.
4. Add tests covering the boundary cases (empty, max+1, unicode, trim, serde).
5. Run `cargo public-api -p sh-domain > agent/public-api/sh-domain.txt`.
6. Open a PR — `@api-lead` review (see `agent/owner-map.json`).

## What does NOT belong here

- HTTP types (those live in `signalhouse-backend::error::ApiError`).
- Database row structs (those live in handlers, future `sh-adapters-postgres`).
- Use cases / services (future `sh-application`).
- Anything calling `tokio::spawn`, opening a TCP socket, or hitting disk.

If your code needs an `async fn`, it doesn't belong in this crate.
