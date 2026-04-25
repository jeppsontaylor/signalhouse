/**
 * Unit tests for the branded TS types — mirror of `sh_domain` tests in
 * `backend/crates/sh-domain/src/values.rs`. Same input → same accept/reject
 * decision on both sides of the wire. When you change a parser here, change
 * the Rust counterpart in the same PR.
 */

import { describe, expect, it } from 'vitest';
import {
  DomainErrorCode,
  parseDisplayName,
  parsePostContent,
  parseRoomSlug,
  parseUsername,
  POST_CONTENT_MAX_LEN,
  PostId,
  ThreadId,
  UserId,
} from './branded';

// ─── DisplayName ──────────────────────────────────────────────────────────────

describe('parseDisplayName', () => {
  it.each(['Alice', 'Bob_42', 'Dr. Strange', 'JeAn-luc'])(
    'accepts typical value: %s',
    (input) => {
      const r = parseDisplayName(input);
      expect(r.ok).toBe(true);
      if (r.ok) expect(r.value).toBe(input);
    },
  );

  it('trims whitespace before validating', () => {
    const r = parseDisplayName('   Alice   ');
    expect(r.ok).toBe(true);
    if (r.ok) expect(r.value).toBe('Alice');
  });

  it.each([
    ['a', 1],
    ['', 0],
    ['   ', 0],
  ])('rejects too-short %s with actual length %i', (input, len) => {
    const r = parseDisplayName(input);
    expect(r.ok).toBe(false);
    if (!r.ok) {
      expect(r.error.code).toBe(DomainErrorCode.DisplayNameLength);
      expect(r.error.actual).toBe(len);
    }
  });

  it('rejects too-long input', () => {
    const r = parseDisplayName('x'.repeat(41));
    expect(r.ok).toBe(false);
    if (!r.ok) {
      expect(r.error.code).toBe(DomainErrorCode.DisplayNameLength);
      expect(r.error.actual).toBe(41);
    }
  });

  it.each(['a@b', 'a/b', 'a\nb', '<b>', 'a\tb'])(
    'rejects bad chars: %s',
    (input) => {
      const r = parseDisplayName(input);
      expect(r.ok).toBe(false);
      if (!r.ok) expect(r.error.code).toBe(DomainErrorCode.DisplayNameChars);
    },
  );

  it('counts unicode characters not bytes', () => {
    // 'é' = 1 char, 2 bytes. Should be acceptable as part of a name.
    const r = parseDisplayName('Renée');
    expect(r.ok).toBe(true);
  });
});

// ─── Username ─────────────────────────────────────────────────────────────────

describe('parseUsername', () => {
  it.each(['alice', 'bob_42', 'Cara', 'z9_z'])(
    'accepts: %s',
    (input) => {
      expect(parseUsername(input).ok).toBe(true);
    },
  );

  it.each(['9alice', '_alice'])(
    'rejects %s for not starting with a letter',
    (input) => {
      const r = parseUsername(input);
      expect(r.ok).toBe(false);
      if (!r.ok) expect(r.error.code).toBe(DomainErrorCode.UsernameStartChar);
    },
  );

  it.each([
    ['ab', 2],
    ['a'.repeat(33), 33],
  ])('rejects %s for length %i', (input, len) => {
    const r = parseUsername(input);
    expect(r.ok).toBe(false);
    if (!r.ok) {
      expect(r.error.code).toBe(DomainErrorCode.UsernameLength);
      expect(r.error.actual).toBe(len);
    }
  });

  it.each(['alice-bob', 'alice.bob', 'alice bob', 'a@b'])(
    'rejects bad chars: %s',
    (input) => {
      const r = parseUsername(input);
      expect(r.ok).toBe(false);
      if (!r.ok) expect(r.error.code).toBe(DomainErrorCode.UsernameChars);
    },
  );
});

// ─── RoomSlug ─────────────────────────────────────────────────────────────────

describe('parseRoomSlug', () => {
  it.each(['commons', 'ai-research', 'z2', 'founders-2026'])(
    'accepts: %s',
    (input) => {
      expect(parseRoomSlug(input).ok).toBe(true);
    },
  );

  it.each(['9commons', '-commons', 'Commons'])(
    'rejects %s for not starting with a lowercase letter',
    (input) => {
      const r = parseRoomSlug(input);
      expect(r.ok).toBe(false);
      if (!r.ok) expect(r.error.code).toBe(DomainErrorCode.RoomSlugStartChar);
    },
  );

  it('rejects uppercase in body', () => {
    const r = parseRoomSlug('aB');
    expect(r.ok).toBe(false);
    if (!r.ok) expect(r.error.code).toBe(DomainErrorCode.RoomSlugChars);
  });

  it.each(['my_room', 'my.room', 'my room'])(
    'rejects disallowed punctuation: %s',
    (input) => {
      const r = parseRoomSlug(input);
      expect(r.ok).toBe(false);
      if (!r.ok) expect(r.error.code).toBe(DomainErrorCode.RoomSlugChars);
    },
  );
});

// ─── PostContent ──────────────────────────────────────────────────────────────

describe('parsePostContent', () => {
  it('accepts a basic body', () => {
    const r = parsePostContent('Hello');
    expect(r.ok).toBe(true);
    if (r.ok) expect(r.value).toBe('Hello');
  });

  it('trims', () => {
    const r = parsePostContent('  hi  ');
    expect(r.ok).toBe(true);
    if (r.ok) expect(r.value).toBe('hi');
  });

  it.each(['', '   \n\t   '])('rejects empty: %j', (input) => {
    const r = parsePostContent(input);
    expect(r.ok).toBe(false);
    if (!r.ok) expect(r.error.code).toBe(DomainErrorCode.PostContentEmpty);
  });

  it('rejects overflow with the actual length', () => {
    const overflow = 'x'.repeat(POST_CONTENT_MAX_LEN + 1);
    const r = parsePostContent(overflow);
    expect(r.ok).toBe(false);
    if (!r.ok) {
      expect(r.error.code).toBe(DomainErrorCode.PostContentTooLong);
      expect(r.error.actual).toBe(POST_CONTENT_MAX_LEN + 1);
    }
  });

  it('accepts at the boundary', () => {
    const exact = 'x'.repeat(POST_CONTENT_MAX_LEN);
    expect(parsePostContent(exact).ok).toBe(true);
  });

  it('counts unicode characters not bytes', () => {
    const onlyEmoji = '🦀'.repeat(POST_CONTENT_MAX_LEN);
    // 🦀 is 1 char (2 UTF-16 code units, 4 UTF-8 bytes). Counting code points
    // matters for parity with the Rust side which uses .chars().count().
    expect(parsePostContent(onlyEmoji).ok).toBe(true);
    expect(parsePostContent('🦀'.repeat(POST_CONTENT_MAX_LEN + 1)).ok).toBe(false);
  });
});

// ─── Branded id constructors ──────────────────────────────────────────────────

describe('branded id helpers', () => {
  it('UserId is a zero-cost cast', () => {
    const id = UserId('abc-123');
    // Runtime: it's just a string.
    expect(typeof id).toBe('string');
    expect(String(id)).toBe('abc-123');
  });

  it('different brands are not interchangeable at the type level', () => {
    // This test exists to document the intent — the assertion is "the next
    // line WOULD NOT TYPE-CHECK if you swapped the types". Runtime-wise
    // they're both strings.
    const u = UserId('aaaa');
    const t = ThreadId('bbbb');
    expect(u).not.toBe(t);
    // Also, calling PostId on a string never throws — type erasure.
    expect(PostId('cccc')).toBe('cccc');
  });
});

// ─── Cross-layer parity ──────────────────────────────────────────────────────

describe('cross-layer parity with sh-domain', () => {
  // These are the SAME inputs the Rust sh-domain tests use. If a parser ever
  // diverges, one side or the other is wrong — start by checking the Rust
  // tests in `backend/crates/sh-domain/src/values.rs::tests`.

  it.each([
    'Alice',
    'Bob_42',
    'Dr. Strange',
    'JeAn-luc',
  ])('display_name accept parity: %s', (input) => {
    expect(parseDisplayName(input).ok).toBe(true);
  });

  it.each([
    ['a', false],
    ['ab', true],
    ['a@b', false],
    ['a/b', false],
  ] as const)('display_name parity for %s -> %s', (input, expected) => {
    expect(parseDisplayName(input).ok).toBe(expected);
  });

  it.each([
    ['alice', true],
    ['9alice', false],
    ['alice-bob', false],
  ] as const)('username parity for %s -> %s', (input, expected) => {
    expect(parseUsername(input).ok).toBe(expected);
  });

  it.each([
    ['commons', true],
    ['Commons', false],
    ['my_room', false],
  ] as const)('room_slug parity for %s -> %s', (input, expected) => {
    expect(parseRoomSlug(input).ok).toBe(expected);
  });
});
