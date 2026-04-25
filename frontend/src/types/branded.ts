/**
 * Branded ID types and validated value-object parsers — TypeScript mirror of
 * the Rust `sh-domain` crate.
 *
 * # Why
 *
 * The wire format uses plain strings, but a `UserId` and a `ThreadId` are not
 * interchangeable. Branded types make swapping them a compile error rather
 * than a silent runtime bug. There's no runtime cost — the brand is erased
 * after type-checking.
 *
 * # Adoption pattern
 *
 * Existing UI keeps using `string` for IDs. As you touch a component, narrow
 * the local types:
 *
 * ```ts
 * import { UserId } from "../types/branded";
 * function loadUser(id: UserId) { … }
 * ```
 *
 * Cast at the boundary where untyped strings enter (route params, fetch
 * responses): `loadUser(params.id as UserId)`. Once the OpenAPI client is
 * generated to use these brands directly (Phase 5), the casts disappear.
 *
 * Don't bulk-rewrite. Adopt branded types incrementally per-component.
 *
 * # Mirror with `sh-domain`
 *
 * Every brand here corresponds to a Rust newtype in
 * `backend/crates/sh-domain/src/ids.rs`. Every parser here mirrors a `parse`
 * method in `backend/crates/sh-domain/src/values.rs`. If you change one
 * side, change the other in the same PR — the validation rules are part of
 * the cross-layer contract.
 */

// ─── brand machinery ──────────────────────────────────────────────────────────

/** Generic compile-time brand. The `__brand` field never exists at runtime. */
export type Brand<T, B extends string> = T & { readonly __brand: B };

// ─── typed IDs ────────────────────────────────────────────────────────────────

export type UserId = Brand<string, "UserId">;
export type ThreadId = Brand<string, "ThreadId">;
export type PostId = Brand<string, "PostId">;
export type RoomId = Brand<string, "RoomId">;
export type InvitationId = Brand<string, "InvitationId">;
export type TokenId = Brand<string, "TokenId">;
export type NdaSignatureId = Brand<string, "NdaSignatureId">;

/**
 * Type-only constructor helpers. These are zero-cost casts at runtime; their
 * purpose is to make boundary conversions explicit so an audit can grep for
 * every place untyped strings become typed IDs.
 *
 * ```ts
 * const id = UserId(response.user_id);
 * ```
 */
export const UserId = (s: string): UserId => s as UserId;
export const ThreadId = (s: string): ThreadId => s as ThreadId;
export const PostId = (s: string): PostId => s as PostId;
export const RoomId = (s: string): RoomId => s as RoomId;
export const InvitationId = (s: string): InvitationId => s as InvitationId;
export const TokenId = (s: string): TokenId => s as TokenId;
export const NdaSignatureId = (s: string): NdaSignatureId => s as NdaSignatureId;

// ─── DomainError mirror (machine-readable codes only) ─────────────────────────

/**
 * Stable validation-error codes returned by the value-object parsers below.
 * These match the strings returned by `DomainError::code()` in
 * `backend/crates/sh-domain/src/error.rs`. Pattern-match on these.
 */
export const DomainErrorCode = {
  DisplayNameLength: "validation.display_name_length",
  DisplayNameChars: "validation.display_name_chars",
  UsernameLength: "validation.username_length",
  UsernameChars: "validation.username_chars",
  UsernameStartChar: "validation.username_start_char",
  RoomSlugLength: "validation.room_slug_length",
  RoomSlugChars: "validation.room_slug_chars",
  RoomSlugStartChar: "validation.room_slug_start_char",
  PostContentEmpty: "validation.post_content_empty",
  PostContentTooLong: "validation.post_content_too_long",
} as const;

export type DomainErrorCode =
  (typeof DomainErrorCode)[keyof typeof DomainErrorCode];

export interface DomainError {
  code: DomainErrorCode;
  message: string;
  /** For length errors, the actual length we rejected (in characters). */
  actual?: number;
}

// ─── value-object parsers (mirror Rust sh-domain::values) ─────────────────────

export type ParseResult<T> =
  | { ok: true; value: T }
  | { ok: false; error: DomainError };

/** Branded validated value objects. Same shape as the Rust newtypes. */
export type DisplayName = Brand<string, "DisplayName">;
export type Username = Brand<string, "Username">;
export type RoomSlug = Brand<string, "RoomSlug">;
export type PostContent = Brand<string, "PostContent">;

const DISPLAY_NAME_RE = /^[\p{L}\p{N} _\-.]+$/u; // letters, digits, space, _ - .
const USERNAME_BODY_RE = /^[A-Za-z][A-Za-z0-9_]*$/; // start letter, then alnum/_
const ROOM_SLUG_BODY_RE = /^[a-z][a-z0-9-]*$/;

/**
 * Parse a display name. 2..=40 chars after trim; letters, digits, space,
 * `_`, `-`, `.`. Mirrors `sh_domain::DisplayName::parse`.
 */
export function parseDisplayName(raw: string): ParseResult<DisplayName> {
  const trimmed = raw.trim();
  const len = [...trimmed].length;
  if (len < 2 || len > 40) {
    return {
      ok: false,
      error: {
        code: DomainErrorCode.DisplayNameLength,
        message: `display_name must be 2..=40 characters (got ${len})`,
        actual: len,
      },
    };
  }
  if (!DISPLAY_NAME_RE.test(trimmed)) {
    return {
      ok: false,
      error: {
        code: DomainErrorCode.DisplayNameChars,
        message:
          "display_name may only contain letters, digits, space, '_', '-', '.'",
      },
    };
  }
  return { ok: true, value: trimmed as DisplayName };
}

/**
 * Parse a username. 3..=32 chars; ASCII alnum + `_`; must start with a letter.
 * Mirrors `sh_domain::Username::parse`.
 */
export function parseUsername(raw: string): ParseResult<Username> {
  const trimmed = raw.trim();
  const len = [...trimmed].length;
  if (len < 3 || len > 32) {
    return {
      ok: false,
      error: {
        code: DomainErrorCode.UsernameLength,
        message: `username must be 3..=32 characters (got ${len})`,
        actual: len,
      },
    };
  }
  if (!/^[A-Za-z]/.test(trimmed)) {
    return {
      ok: false,
      error: {
        code: DomainErrorCode.UsernameStartChar,
        message: "username must start with a letter",
      },
    };
  }
  if (!USERNAME_BODY_RE.test(trimmed)) {
    return {
      ok: false,
      error: {
        code: DomainErrorCode.UsernameChars,
        message: "username may only contain letters, digits, and '_'",
      },
    };
  }
  return { ok: true, value: trimmed as Username };
}

/**
 * Parse a room slug. 2..=40 chars; lowercase ASCII letters, digits, `-`;
 * must start with a lowercase letter. Mirrors `sh_domain::RoomSlug::parse`.
 */
export function parseRoomSlug(raw: string): ParseResult<RoomSlug> {
  const trimmed = raw.trim();
  const len = [...trimmed].length;
  if (len < 2 || len > 40) {
    return {
      ok: false,
      error: {
        code: DomainErrorCode.RoomSlugLength,
        message: `room slug must be 2..=40 characters (got ${len})`,
        actual: len,
      },
    };
  }
  if (!/^[a-z]/.test(trimmed)) {
    return {
      ok: false,
      error: {
        code: DomainErrorCode.RoomSlugStartChar,
        message: "room slug must start with a lowercase letter",
      },
    };
  }
  if (!ROOM_SLUG_BODY_RE.test(trimmed)) {
    return {
      ok: false,
      error: {
        code: DomainErrorCode.RoomSlugChars,
        message: "room slug may only contain lowercase letters, digits, and '-'",
      },
    };
  }
  return { ok: true, value: trimmed as RoomSlug };
}

/** Maximum length of a post body in characters. */
export const POST_CONTENT_MAX_LEN = 10_000;

/**
 * Parse post content. 1..=10_000 chars after trim. Mirrors
 * `sh_domain::PostContent::parse`.
 */
export function parsePostContent(raw: string): ParseResult<PostContent> {
  const trimmed = raw.trim();
  if (trimmed.length === 0) {
    return {
      ok: false,
      error: {
        code: DomainErrorCode.PostContentEmpty,
        message: "post content is empty",
      },
    };
  }
  const len = [...trimmed].length;
  if (len > POST_CONTENT_MAX_LEN) {
    return {
      ok: false,
      error: {
        code: DomainErrorCode.PostContentTooLong,
        message: `post content exceeds ${POST_CONTENT_MAX_LEN} chars (got ${len})`,
        actual: len,
      },
    };
  }
  return { ok: true, value: trimmed as PostContent };
}
