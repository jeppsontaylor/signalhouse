# Security Notes

## Sessions and CSRF

Browser sessions live in `signalhouse_session`, an httpOnly SameSite cookie. Cookie-authenticated mutating requests must include a trusted `Origin` or `Referer`. Configure trusted origins with `CSRF_TRUSTED_ORIGINS` or `FRONTEND_ORIGIN`.

## API Tokens

API tokens are for automation. They are hashed at rest and shown only once at creation. Token scopes are `read`, `write`, and `admin`; `write` implies `read`; `admin` implies all scopes but still requires a steward-owned token.

## DMs

DMs are plaintext in v1. Treat database access, backups, logs, and exports accordingly. Do not log DM content. E2EE is a future major feature, not a patch.

## Images and Avatars

Prefer proxying or allowlisting remote images before public launch. Until then, avatar URLs should be treated as externally controlled content.

## Moderation

The schema includes flags, block/mute primitives, a moderation report queue, notifications, and an admin audit log. Every steward mutation should eventually write an audit record.
