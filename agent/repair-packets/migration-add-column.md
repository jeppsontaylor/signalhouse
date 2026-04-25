# Repair packet: add a column to an existing table

Migrations are FORWARD-ONLY. Never edit a committed migration. Always add a
new file with the next sequential number.

## Steps

1. Find the next migration number:
   ```sh
   ls backend/migrations/ | sort -n | tail -1
   ```
   Use `NNNN+1`, four-digit zero-padded.

2. Create `backend/migrations/NNNN_add_<column>_to_<table>.sql`. Template:
   ```sql
   -- Add <column> to <table>.
   -- Backfill: <how existing rows get a value, or 'none required'>.
   -- Reversibility: <'safe to roll back by dropping column' or 'requires data migration'>.

   ALTER TABLE <table> ADD COLUMN IF NOT EXISTS <column> <type> <constraints>;
   ```

3. **If the column is `NOT NULL` without a default**, the migration must:
   - First add the column nullable.
   - Backfill in a single statement (or batched `UPDATE … WHERE id IN …`
     for large tables).
   - Then `ALTER COLUMN … SET NOT NULL`.

4. Avoid these footguns the existing migrations were scrubbed of:
   - **Do not** wrap the migration in `BEGIN; … EXCEPTION WHEN OTHERS …;`.
     Only `WHEN duplicate_object` for idempotent constraint additions.
   - **Do not** depend on triggers or extensions not declared in `0001_init.sql`.

5. Update the relevant Rust struct in `backend/src/models.rs`:
   - Add the new field with the matching type.
   - If sqlx is in offline mode, regenerate `.sqlx/`:
     ```sh
     cd backend && cargo sqlx prepare --workspace -- --all-targets
     ```

6. Update any handlers that select `*` or list explicit columns from the
   table. Grep:
   ```sh
   grep -rn "<table>" backend/src/handlers/
   ```

7. Add a test that the new column round-trips. Inline in the handler file
   or in `backend/src/models.rs` tests.

8. Run:
   ```sh
   just medium
   ```

9. **Owner-gated**: `backend/migrations/**` requires `@db-lead` and
   `@platform-lead` per `agent/owner-map.json`. Tag both reviewers.
