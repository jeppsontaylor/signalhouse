# Runbook

## Required Production Env

- `DATABASE_URL`
- `JWT_SECRET` with at least 32 bytes
- `FRONTEND_ORIGIN`
- `COOKIE_SECURE=1`
- `RUN_MIGRATIONS=1` during controlled deploys only

## Deploy Checklist

1. Confirm CI is green.
2. Confirm migrations have been reviewed.
3. Backup Postgres.
4. Deploy backend.
5. Deploy frontend.
6. Run smoke checks: health, login, commons, thread reply, DM send, SSE connect.
7. Confirm logs have no migration/auth errors.

## Backups

- Take automated daily Postgres backups.
- Keep at least one offsite copy.
- Run a restore drill before inviting non-test users.

## Steward Password Reset

1. Verify the member out-of-band.
2. Use the steward reset endpoint.
3. Tell the member to change the password immediately after login.
4. Record the reset in operational notes until admin audit UI lands.

## Incident Response

1. Preserve logs and database snapshots.
2. Disable compromised API tokens.
3. Suspend abusive users if needed.
4. Notify affected members for DM/Vault exposure.
5. Write a short postmortem with remediation tasks.
