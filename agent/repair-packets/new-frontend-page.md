# Repair packet: new React page + route

## Steps

1. Create the page component at `frontend/src/pages/<Name>Page.tsx`.
   - Default-export a function component.
   - Use TanStack Query hooks for data; never `useEffect(fetch …)`.
   - Use the typed client from `frontend/src/api/client.ts`. If the
     endpoint is missing, add the handler first
     (see `repair-packets/new-handler.md`).

2. Wire the route in `frontend/src/App.tsx` (or the router file currently
   in use). Match existing route patterns:
   - Auth-gated routes go inside the `<RequireAuth>` boundary.
   - NDA-gated routes go inside the `<RequireVaultAccess>` boundary
     (look for VaultBadge usage as a hint).

3. Add navigation entry where appropriate (sidebar, header — look at
   adjacent pages for the pattern).

4. Loading / error / empty states: never leave a page that fetches data
   without all three. Use the existing `<Spinner>` and `<ErrorBoundary>`.

5. TypeScript:
   - Use the types from `frontend/src/api/generated.ts` for API data.
   - UI-only types go in `frontend/src/types/index.ts`.
   - Run `tsc -b --noEmit` to confirm no errors.

6. Add at least one e2e case:
   - Pick the spec file by intent: `flows.spec.ts` (happy paths),
     `coverage.spec.ts` (edge cases), `vault_nda.spec.ts` /
     `synthetic.spec.ts` (feature-specific), `production.spec.ts`
     (smoke).

7. Update `agent/test-map.json` with the new page path.

8. Run:
   ```sh
   just medium
   just e2e
   ```
