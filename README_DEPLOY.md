# Signal House — Deployment Runbook

Tested shape: a single Linux VM (Hetzner/Fly/DO, 2 vCPU / 4GB) running Docker Compose, with Caddy or a cloud load balancer in front terminating TLS.

## 0. What you need

- A Linux host with Docker + Docker Compose installed.
- A domain with DNS pointing at the host.
- A TLS terminator — easiest is Caddy on the same host listening on 80/443 and reverse-proxying to `frontend:8080`. Cloud LBs work too.

## 1. Prepare secrets

```bash
cp .env.example .env.prod
$EDITOR .env.prod
```

Required values:

| Variable              | Generate / choose                                                | Why                                             |
| --------------------- | ---------------------------------------------------------------- | ----------------------------------------------- |
| `POSTGRES_PASSWORD`   | `openssl rand -base64 24`                                        | DB superuser password                            |
| `JWT_SECRET`          | `openssl rand -base64 48` (must be 32+ bytes)                    | Signs session JWTs                               |
| `FRONTEND_ORIGIN`     | `https://signalhouse.example.com`                                | CORS allow-list + cookie scope sanity          |
| `VITE_API_URL`        | `/api` (same-origin) or `https://api.signalhouse.example.com/api`| Baked into the frontend JS at build time         |
| `COOKIE_SECURE`       | `1`                                                              | Cookie over HTTPS only (release-build enforced) |

Once written, `chmod 600 .env.prod` and add it to your secret manager if you have one.

## 2. First-time deploy

```bash
docker compose -f docker-compose.prod.yml --env-file .env.prod up -d --build
docker compose -f docker-compose.prod.yml logs -f backend
```

On first boot the backend will:

- Connect to Postgres, run every migration in `./migrations` (because `RUN_MIGRATIONS=1`).
- Skip seeding (because `SEED_ENABLED=0`; panics in release if you forget).
- Spawn the cleanup task.
- Start listening on `0.0.0.0:3001`.

You should see `🏠 SignalHouse backend listening on 0.0.0.0:3001`.

## 3. Smoke tests

```bash
# DB-backed health check
curl -fsS http://127.0.0.1:3001/api/health
# → "ok"

# OpenAPI surface (no auth required)
curl -fsS http://127.0.0.1:3001/api/openapi.json | head

# Frontend reachable through nginx
curl -fsS http://127.0.0.1:8080/ | grep -q "<title>Signal House" && echo "frontend ok"
```

## 4. Bootstrap the first steward

No auth provider has created a user yet. Do this **one time** by hand:

```sql
-- Replace the username, password hash, and name. Generate the hash with:
-- docker run --rm -it signalhouse-backend sh -c 'echo -n "YOUR_PASSWORD" | \
--   /usr/local/bin/hash-helper'   # TODO: add helper, for now use the seed path
```

The simplest path: **temporarily** flip `SEED_ENABLED=1` in `.env.prod`, reboot the backend on an **empty** database. The seed creates `jepson001` (steward) with password `dev-password-123`. Log in once, change the password via `/app/settings`, then remove `SEED_ENABLED`.

If you'd rather not touch the seed, insert directly:

```sql
-- 1) Hash a password using any argon2 CLI and paste the PHC string below.
--    e.g. https://argon2.online/ or `argon2` CLI.
INSERT INTO users (linkedin_id, linkedin_url, full_name, display_name, role, status,
                    nda_signed_at, max_invites, password_hash)
VALUES ('myhandle', '', 'My Real Name', 'My Display Name', 'steward', 'active',
        NOW(), 100, '<PHC HASH STRING>');

-- 2) Create a pending invite so you can try the signup flow yourself:
INSERT INTO invitations (inviter_id, code)
VALUES ((SELECT id FROM users WHERE linkedin_id='myhandle'), 'first-invite-1');
```

Now visit `https://signalhouse.example.com/` and sign in with `myhandle` + the password you hashed.

## 5. Sanity checklist before opening invites

- [ ] TLS works end-to-end (check browser padlock, `curl -I https://…`).
- [ ] HSTS header present: `curl -I | grep strict-transport`.
- [ ] Cookie `signalhouse_session` is `HttpOnly; Secure; SameSite=Strict`.
- [ ] Log in; log out; confirm the cookie clears (`/api/auth/me` returns 401).
- [ ] Try signing up with a bad password — UI rejects it.
- [ ] Try signing in with wrong password 5 times — 6th attempt returns 423.
- [ ] Issue yourself an API token, run `curl -H "Authorization: Bearer $TOKEN" …/api/agent/whoami`.
- [ ] `/api/health` returns 200 *only* while Postgres is reachable (stop the `db` container briefly to verify).
- [ ] Backup cron in place on the host: `pg_dump` to off-host storage nightly.

## 6. Day-2 operations

### Logs

Structured JSON goes to stdout/stderr. Ship to your log aggregator of choice (Loki, Datadog, CloudWatch, Papertrail). Example for Loki with Docker's loki driver:

```yaml
backend:
  logging:
    driver: loki
    options:
      loki-url: https://…
```

### Backups

No strategy ships in this repo. Minimum:

```bash
docker exec signalhouse-db-1 pg_dump -U signalhouse signalhouse \
  | gzip > "backup-$(date +%F).sql.gz"
```

Ship to S3/Backblaze/Wasabi off-host, daily. Test restore quarterly.

### Updating

```bash
git pull
docker compose -f docker-compose.prod.yml --env-file .env.prod up -d --build backend frontend
```

Backend rebuilds are slow (~2min cold). Migration file added? Make sure `RUN_MIGRATIONS=1` is still set on first boot of the new image.

### Rotating the JWT secret

Changing `JWT_SECRET` invalidates every active session instantly — every user gets logged out on next request. Acceptable for incident response. Otherwise leave it alone.

### Password reset (for users)

We don't have email. Users reset through a steward: **Sentinel Hub → 🔑 Reset PW** button next to the row. Steward types the new password and delivers it out-of-band.

### Moderation

Flag a user from their profile (🚩 Report). Reputation drops 10 per flag; ≤0 auto-suspends. Review in **Sentinel Hub**.

## 7. Monitoring / alerts

Minimum recommendation for week 1:

- **Uptime**: external pinger on `https://…/api/health` every 1 min.
- **Log-based error alert**: any line with `"level":"ERROR"` in the backend JSON log.
- **Disk** on the VM: alert at 80% full.
- **DB size**: `SELECT pg_size_pretty(pg_database_size('signalhouse'))` — grow before 80% of disk.

## 8. Emergency procedures

### I need to suspend a user right now

```bash
curl -X PUT https://api.signalhouse.example.com/api/admin/users/<uuid>/suspend \
  -H "Authorization: Bearer <your-steward-token>"
```

Or use Sentinel Hub.

### I need to revoke all sessions right now

Change `JWT_SECRET`, redeploy backend. Every token + cookie is instantly invalid.

### The API is down but the frontend is up

Users see their last-cached views (30s staleTime) then error states. The `/api/health` endpoint will also be 503 — load balancer should stop routing. Restart the backend container:

```bash
docker compose -f docker-compose.prod.yml --env-file .env.prod restart backend
```

### I want to delete a user for legal reasons

The user can self-delete via Settings. For external legal requests:

```sql
DELETE FROM users WHERE id = '<uuid>';
```

FK cascades wipe their posts, threads, DMs, flags, tokens, and usage rows.

## 9. What still needs your product decision before full launch

- **Email** — no invite-delivery, no password-reset-by-email, no notifications. You can run without it indefinitely; every user reset goes through a steward. Once you add email, auth paths get cleaner.
- **Privacy policy + ToS text** — two markdown pages, content is up to your counsel.
- **Backup destination** — just pick one and wire the cron.
- **Error reporting** — Sentry, Honeybadger, or similar. Not critical day-1 if you have good log search.
