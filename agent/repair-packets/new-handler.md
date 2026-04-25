# Repair packet: new HTTP handler

Adding a new HTTP route to the backend.

## Inputs you need

- The **resource** name (e.g. `widgets`).
- The **method + path** (e.g. `GET /api/widgets/{id}`).
- The **auth requirement** (anonymous / authenticated user / steward / admin token).
- The **request body** shape (if any) and the **response** shape.

## Steps

1. Decide if the resource already has a handler file. If yes, edit
   `backend/src/handlers/<resource>.rs`. If no, create it AND add
   `pub mod <resource>;` to `backend/src/handlers/mod.rs`.

2. Add a handler function:
   - Use `AuthUser` extractor for any authenticated route.
   - Use `RequireSteward` (or the appropriate helper from `auth.rs`) for elevated routes.
   - Return `Result<Json<T>, ApiError>` so error mapping is uniform.
   - Sqlx queries: prefer `query_as!` for compile-time checking.

3. Wire the route in `backend/src/main.rs`:
   - Add to the appropriate `Router::new()...nest("/api", …)` chain.
   - Keep the file alphabetically sorted within its scope group.

4. Add request/response types to `backend/src/models.rs` (or co-locate if
   they're handler-private).

5. Add OpenAPI metadata. Today this means editing `backend/openapi.json`
   directly (will become `#[utoipa::path]` macros after Phase 3).
   Match the schema shape exactly — `npm run check:api-types` will diff.

6. Regenerate the frontend types:
   ```sh
   cd frontend && npm run generate:api-types
   ```
   Commit the updated `frontend/src/api/generated.ts`.

7. Add at least one test. Choose:
   - **Unit** (preferred for pure logic): inline `#[cfg(test)]` module in
     the handler file.
   - **e2e** (preferred for happy-path API contract): add a case to
     `frontend/e2e/coverage.spec.ts`.

8. Update `agent/test-map.json` so the new handler path maps to the right
   lane and named tests.

9. Run the appropriate lane:
   ```sh
   just medium
   ```

10. If the route handles credentials, secrets, or NDA-gated data, also run:
    ```sh
    just security
    ```
    and request `@security-lead` review.
