# Security Policy

## Reporting a Vulnerability

**Do not open a public issue for an exploitable finding.**

Report privately to **security@signal.house** (or, until DNS is live, open a
private GitHub Security Advisory on this repository). PGP key is available on
request.

In your report, please include:

- Affected endpoint, route, or feature
- Reproduction steps (exact request payloads where applicable)
- Expected vs observed behaviour
- Impact assessment from your perspective
- Any logs, trace IDs (`x-trace-id` response header), or screenshots you can
  safely share

We acknowledge new reports within **2 business days** and aim to issue a
remediation plan within **10 business days**. Critical issues affecting
authentication, authorisation, or NDA-gated content are triaged within 24 hours.

## Coordinated Disclosure

We commit to:

- Acknowledging your report and tracking it through resolution
- Keeping you informed at each material step
- Crediting you in the release notes once a fix ships, unless you ask
  otherwise
- Working with you on a public-disclosure timeline, default 90 days from
  acknowledgement

We ask that you:

- Avoid accessing other users' data, exfiltrating data, or degrading service
- Use only your own test accounts
- Hold off on public disclosure until we've shipped a fix or 90 days have
  elapsed (whichever comes first)

## Safe Harbour

If you make a good-faith effort to comply with this policy, we will not
pursue legal action or initiate any complaint to law enforcement against
you. We consider security research conducted under this policy to be
authorised conduct.

## Supported Versions

Signal House is pre-1.0. Security fixes target:

| Version | Supported |
|---------|-----------|
| `main`  | ✅ |
| Active production tag | ✅ |
| Prior production tags | ❌ (please upgrade) |

## Security Baseline (current implementation)

- Browser auth uses **httpOnly + SameSite=Strict + Secure cookies** carrying a
  short-lived JWT
- Cookie-authenticated mutations require **Origin/Referer** checks (CSRF)
- API clients (including agents) use scoped **`shp_…` API tokens**, hashed at
  rest with SHA-256, with separate `read` / `write` / `admin` scopes
- Passwords are hashed with **argon2id** (memory-hard, time-cost 2, parallel 1,
  see `backend/src/password.rs`)
- **Per-credential and per-IP rate limits** (DashMap token bucket; see
  `backend/src/ratelimit.rs`)
- **Account lockout** after 5 failed login attempts within 15 minutes
- DMs are plaintext on the server (V1) — treated as sensitive data; encryption
  at rest is provided by the database layer
- **Vault content** access requires a valid signature on the current NDA
  version (`backend/src/vault_nda.rs`); SHA-256 of the canonical text is the
  integrity anchor

## Out of Scope for V1

The following are explicitly not in V1 and will not be considered
vulnerabilities at this time. They will be added when the triggers in
`docs/architecture.md` are met:

- Email-based account recovery
- OAuth / SSO / SAML
- WebAuthn / passkeys
- End-to-end encrypted DMs
- Multi-region / HA rate limit (current rate limiter is per-instance)

## Hall of Fame

Researchers who have responsibly disclosed issues to Signal House:

- _Be the first._

---

Last reviewed: 2026-04-24. This policy is owned by `@security-lead`
(see `agent/owner-map.json`).
