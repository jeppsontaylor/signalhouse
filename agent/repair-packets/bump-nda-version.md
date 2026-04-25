# Repair packet: bump NDA version

> **DANGER.** Changing the NDA text invalidates every existing signature for
> Vault access. Users who signed v1 lose Vault access until they re-sign v2.
> This is the intended behavior — but it's a customer-visible event. Coordinate
> with the team before merging.

## Owner gate

`backend/src/vault_nda.rs` requires both `@security-lead` AND `@legal-reviewer`
approval (see `agent/owner-map.json`). Do NOT self-approve.

## Steps

1. Confirm the change is necessary. Cosmetic edits (whitespace, typos)
   should be batched until a substantive change forces a version bump.

2. Edit the canonical text in `backend/src/vault_nda.rs`:
   - The text constant (typically `NDA_TEXT_V<N>` or similar).
   - The version constant (`NDA_VERSION` → bump to `"v2"` etc.).
   - The hash function continues to compute SHA-256 over the text — do
     NOT cache the hash; let it be derived.

3. Add the new text alongside the old. Keep prior versions reachable so
   audit/legal can re-derive any historic signature's signed text.
   Suggested:
   ```rust
   pub const NDA_TEXT_V1: &str = "…";
   pub const NDA_TEXT_V2: &str = "…";
   pub const NDA_VERSION: &str = "v2";
   pub const CURRENT_NDA_TEXT: &str = NDA_TEXT_V2;
   ```

4. Update `is_signer` so it returns `vault_access = true` only when the
   user's signed version equals `NDA_VERSION`. Older signatures are valid
   record but do NOT grant access.

5. Migration: add a row to `vault_nda_versions` (if the table tracks
   versions explicitly), OR rely on `signed_text_hash` already being
   stored per-signature. Check `backend/migrations/0009_vault_nda.sql`
   for the schema.

6. UI: confirm `frontend/src/pages/VaultNdaPage.tsx` displays the current
   text from the API (it should — never hardcode legal text in the UI).

7. Tests:
   - `backend::vault_nda::tests::*` must include a case proving that a
     v1 signer's `vault_access` flips to `false` after the version bump.
   - `frontend/e2e/vault_nda.spec.ts` must cover the re-sign flow.

8. Comms (out of band, not in this repo):
   - Draft a notice for affected members.
   - Capture the diff (before/after text + hash) in
     `docs/legal/vault-nda-v<N>.md` for the legal record.

9. Run:
   ```sh
   just medium
   just e2e
   just release
   ```

10. Tag `@security-lead` and `@legal-reviewer` for approval.
