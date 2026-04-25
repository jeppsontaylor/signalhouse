# sh-application

Application-layer port traits — the seam between `sh-domain` (pure types)
and concrete adapters (sqlx, jwt, argon2, …) in `signalhouse-backend`.

## Status: scaffold only

Phase 5 ships:

- Trait definitions: `Clock`, `IdGen`, `UserRepo`, `ThreadRepo`, `PostRepo`.
- Production wirings: `SystemClock`, `Uuidv4Gen`.
- Test fakes: `FixedClock`, `ConstantIdGen`, `InMemoryUserRepo`,
  `InMemoryThreadRepo`, `InMemoryPostRepo`.
- `AppError` with stable `code()` strings.

**No production handler uses any of this yet.** The seam exists so Phase 6
can adopt them incrementally without inventing the trait shape under
deadline pressure.

## Adoption pattern (Phase 6 preview)

```rust
// Today (Phase 5):
async fn create_post(
    State(pool): State<PgPool>,
    AuthUser(user): AuthUser,
    Json(body): Json<CreatePostRequest>,
) -> Result<Json<Post>, ApiError> {
    // sqlx queries inline …
}

// Tomorrow (Phase 6):
async fn create_post<R>(
    State(repo): State<R>,
    AuthUser(user): AuthUser,
    Json(body): Json<CreatePostRequest>,
) -> Result<Json<Post>, ApiError>
where R: PostRepo + UserRepo
{
    use_cases::posts::create(&repo, user.id, body.thread_id, body.content).await?
}
```

The `use_cases` module hasn't landed yet. When it does, every test for it
runs against `InMemoryPostRepo` instead of needing a live Postgres.

## Layering rules

```text
sh-domain      pure types, validators, error codes  (no async)
    ↑
sh-application port traits (this crate; only async-trait + sh-domain, no I/O)
    ↑
signalhouse-backend adapters + axum routing + sqlx queries
```

This crate must NOT depend on:

- `axum`, `tokio` (beyond `macros + rt` for tests), `sqlx`, `reqwest`, `tower`.
- Anything that opens a TCP socket or spawns a runtime task.

If your code needs an `async fn` that does I/O, the trait belongs here; the
implementation belongs in `signalhouse-backend` (or a future
`sh-adapters-postgres` crate in Phase 7).
