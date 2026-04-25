/**
 * Vault NDA end-to-end tests.
 *
 * The security claim we're defending:
 *   **A user who has not signed the Vault NDA must not be able to discover, view,
 *   list, fetch, or reply to any Vault-only thread or its posts, through ANY API path.**
 *
 * These tests are the last line of defence against a regression that would collapse
 * that invariant. Run serial since we mutate shared state (create + mark threads vault).
 */
import { test, expect, type APIRequestContext } from '@playwright/test';

const API = 'http://localhost:3001';
const DEV_PW = 'dev-password-123';

test.describe.configure({ mode: 'serial' });

async function cookieLogin(request: APIRequestContext, username: string): Promise<string> {
  const res = await request.post(`${API}/api/auth/login`, {
    data: { linkedin_id: username, password: DEV_PW },
  });
  expect(res.ok(), `login for ${username}`).toBeTruthy();
  return res.headers()['set-cookie'] ?? '';
}

async function vaultSign(request: APIRequestContext, cookie: string, signatureName: string) {
  const text = await (await request.get(`${API}/api/vault-nda/text`)).json();
  const res = await request.post(`${API}/api/vault-nda/sign`, {
    headers: { Cookie: cookie },
    data: {
      signature_name: signatureName,
      acknowledged_text_hash: text.hash,
    },
  });
  expect([201, 409], `sign should be 201 (new) or 409 (already signed)`).toContain(res.status());
}

test.describe('Vault NDA — security boundary + sign flow', () => {
  // ── Public text endpoint ──────────────────────────────────────────────────────

  test('GET /api/vault-nda/text is public and contains key clauses', async ({ request }) => {
    const res = await request.get(`${API}/api/vault-nda/text`);
    expect(res.ok()).toBeTruthy();
    const body = await res.json();
    expect(body.version).toBe('1.0');
    expect(body.hash).toMatch(/^[a-f0-9]{64}$/);
    // Spot-check intensity clauses — regression tripwires.
    // Round 9: discretionary statutory-damage caps + trier-of-fact framing.
    expect(body.text).toContain('UP TO FIFTY THOUSAND U.S. DOLLARS');
    expect(body.text).toContain('Court of Chancery');
    expect(body.text).toContain('TRIER OF FACT');
    expect(body.text).toContain('as the trier of fact');
    expect(body.text).toContain('third-party beneficiary');
    // Round 11: comprehensive Released Parties release + symbolic $100 cap +
    // indemnification + sole carve-out for proven intentional misconduct.
    expect(body.text).toContain('RELEASED PARTIES');
    expect(body.text).toContain('AT YOUR OWN RISK');
    expect(body.text).toContain('IRREVOCABLY RELEASE');
    expect(body.text).toContain('GROSS NEGLIGENCE');
    expect(body.text).toContain('Section 1542 of the California Civil Code');
    expect(body.text).toContain('Proven Intentional Misconduct');
    expect(body.text).toContain('clear and convincing evidence');
    expect(body.text).toContain('ONE HUNDRED U.S. DOLLARS');
    expect(body.text).toContain('indemnify, defend, and hold harmless');
    // Negative invariants — guard against accidental rewrites.
    expect(body.text).not.toContain('Liquidated damages of FIFTY');
    expect(body.text).not.toContain('WAIVE ANY RIGHT TO TRIAL BY JURY');
    expect(body.text).not.toContain('warrants that the Platform');
    expect(body.text).not.toContain('guarantees that the Platform');
  });

  // ── Sign flow ──────────────────────────────────────────────────────────────────

  test('Sign → status flips → vault access granted', async ({ request }) => {
    const cookie = await cookieLogin(request, 'amara002');

    // Pre-sign status.
    const before = await (await request.get(`${API}/api/vault-nda/me`, {
      headers: { Cookie: cookie },
    })).json();
    // If she's already a signer from a prior test run, the later assertions still hold.
    // (We always assert true after sign.)

    await vaultSign(request, cookie, 'Dr. Amara Chen');

    const after = await (await request.get(`${API}/api/vault-nda/me`, {
      headers: { Cookie: cookie },
    })).json();
    expect(after.vault_access).toBe(true);
    expect(after.signature?.nda_version).toBe('1.0');
    // The stored hash must match the current text hash.
    const text = await (await request.get(`${API}/api/vault-nda/text`)).json();
    expect(after.signature.signed_text_hash).toBe(text.hash);

    // Signing again returns 409 (one signature per user per version).
    const dup = await request.post(`${API}/api/vault-nda/sign`, {
      headers: { Cookie: cookie },
      data: { signature_name: 'Dr. Amara Chen', acknowledged_text_hash: text.hash },
    });
    expect(dup.status()).toBe(409);

    expect(before.signed || after.signed).toBe(true); // tautology guard
  });

  test('Sign rejects mismatched text hash (409)', async ({ request }) => {
    const cookie = await cookieLogin(request, 'marcus003');
    const res = await request.post(`${API}/api/vault-nda/sign`, {
      headers: { Cookie: cookie },
      data: { signature_name: 'Marcus Webb', acknowledged_text_hash: 'deadbeef'.repeat(8) },
    });
    expect(res.status()).toBe(409);
  });

  test('Sign via API token returns 403 (only sessions can sign)', async ({ request }) => {
    // Log in as amara to mint a token.
    const cookie = await cookieLogin(request, 'amara002');

    // Create a token.
    const tokRes = await request.post(`${API}/api/tokens`, {
      headers: { Cookie: cookie },
      data: { name: 'vault-sign-guard', scopes: ['read', 'write'] },
    });
    expect(tokRes.ok()).toBeTruthy();
    const { token, id: tokenId } = await tokRes.json();

    const text = await (await request.get(`${API}/api/vault-nda/text`)).json();
    const res = await request.post(`${API}/api/vault-nda/sign`, {
      headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
      data: { signature_name: 'Token Signer', acknowledged_text_hash: text.hash },
    });
    expect(res.status()).toBe(403);

    // Cleanup.
    await request.delete(`${API}/api/tokens/${tokenId}`, { headers: { Cookie: cookie } });
  });

  // ── Security boundary: non-signer cannot see vault content ────────────────────

  test('SECURITY: non-signer cannot see / list / fetch / reply to vault threads', async ({ request }) => {
    // 1) amara (a signer) creates a Vault thread in `general`.
    const amaraCookie = await cookieLogin(request, 'amara002');
    await vaultSign(request, amaraCookie, 'Dr. Amara Chen');

    const title = `vault-security-${Date.now()}`;
    const createRes = await request.post(`${API}/api/rooms/general/threads/new`, {
      headers: { Cookie: amaraCookie },
      data: { title, content: 'Top-secret vault content.', is_vault_only: true },
    });
    expect(createRes.ok(), `vault thread create should succeed for signer`).toBeTruthy();
    const vaultThread = await createRes.json();
    expect(vaultThread.is_vault_only).toBe(true);

    // 2) james009 does NOT sign — he's the non-signer under test.
    const jamesCookie = await cookieLogin(request, 'james009');
    const status = await (await request.get(`${API}/api/vault-nda/me`, {
      headers: { Cookie: jamesCookie },
    })).json();
    // If a previous test run left james signed, force the precondition by checking
    // and bailing with a skip — but our setup flow means james should NEVER have
    // signed. Assert it.
    expect(status.vault_access, 'test precondition: james009 must NOT be a vault signer').toBe(false);

    // 3) Commons feed: vault thread must NOT appear — regardless of filter.
    for (const filter of ['all', 'public', 'vault_only']) {
      const feed = await (await request.get(`${API}/api/commons?limit=100&vault_filter=${filter}`, {
        headers: { Cookie: jamesCookie },
      })).json();
      const titles = (feed as Array<{ title: string }>).map(t => t.title);
      expect(titles, `commons filter=${filter} leaked vault thread`).not.toContain(title);
    }

    // 4) Room thread list: vault thread must NOT appear.
    for (const filter of ['all', 'public', 'vault_only']) {
      const list = await (await request.get(`${API}/api/rooms/general/threads?limit=200&vault_filter=${filter}`, {
        headers: { Cookie: jamesCookie },
      })).json();
      const titles = (list as Array<{ title: string }>).map(t => t.title);
      expect(titles, `room filter=${filter} leaked vault thread`).not.toContain(title);
    }

    // 5) Direct thread fetch must 404 — never confirm existence.
    const direct = await request.get(`${API}/api/threads/${vaultThread.id}`, {
      headers: { Cookie: jamesCookie },
    });
    expect(direct.status()).toBe(404);

    // 6) Listing posts of the vault thread must 404.
    const posts = await request.get(`${API}/api/threads/${vaultThread.id}/posts`, {
      headers: { Cookie: jamesCookie },
    });
    expect(posts.status()).toBe(404);

    // 7) Replying to the vault thread must 404 (collapsed from 403).
    const reply = await request.post(`${API}/api/threads/${vaultThread.id}/posts`, {
      headers: { Cookie: jamesCookie, 'Content-Type': 'application/json' },
      data: { content: 'should not go through' },
    });
    expect(reply.status()).toBe(404);

    // 8) Creating a vault thread as non-signer must be 403.
    const createBlocked = await request.post(`${API}/api/rooms/general/threads/new`, {
      headers: { Cookie: jamesCookie, 'Content-Type': 'application/json' },
      data: { title: 'should not exist', content: 'nope', is_vault_only: true },
    });
    expect(createBlocked.status()).toBe(403);

    // 9) And the signer CAN see everything. Sanity-check the positive path.
    const signerDirect = await request.get(`${API}/api/threads/${vaultThread.id}`, {
      headers: { Cookie: amaraCookie },
    });
    expect(signerDirect.ok()).toBeTruthy();
    const signerFeed = await (await request.get(`${API}/api/commons?limit=100`, {
      headers: { Cookie: amaraCookie },
    })).json();
    expect((signerFeed as Array<{ title: string }>).map(t => t.title)).toContain(title);
  });

  // ── Signed document HTML ──────────────────────────────────────────────────────

  test('Signer can download their signed document as printable HTML', async ({ request }) => {
    const cookie = await cookieLogin(request, 'amara002');
    await vaultSign(request, cookie, 'Dr. Amara Chen');
    const res = await request.get(`${API}/api/vault-nda/me/document.html`, {
      headers: { Cookie: cookie },
    });
    expect(res.ok()).toBeTruthy();
    const html = await res.text();
    expect(html).toContain('SIGNAL HOUSE VAULT NDA — EXECUTED COPY');
    expect(html).toContain('Dr. Amara Chen');
    expect(html).toContain('Court of Chancery');
    // The printed document shows the discretionary-cap language and the trier-of-fact
    // framing introduced in round 9.
    expect(html).toContain('UP TO FIFTY THOUSAND U.S. DOLLARS');
    expect(html).toContain('as the trier of fact');
    // Integrity hash is present — and short form is shown.
    expect(html).toMatch(/SHA-256/);
  });

  test("Vault Member can retrieve another signer's document; non-signer 403", async ({ request }) => {
    // Amara signs. Then Marcus (signer) can retrieve her doc; James (non-signer) cannot.
    const amaraCookie = await cookieLogin(request, 'amara002');
    await vaultSign(request, amaraCookie, 'Dr. Amara Chen');
    const marcusCookie = await cookieLogin(request, 'marcus003');
    await vaultSign(request, marcusCookie, 'Marcus Webb');

    // Discover amara's user id.
    const dir = await (await request.get(`${API}/api/users?limit=200`, {
      headers: { Cookie: amaraCookie },
    })).json();
    const amaraId = (dir as Array<{ id: string; linkedin_id?: string }>)
      .find(u => u.linkedin_id === 'amara002')!.id;

    // Marcus (Vault Member) CAN retrieve.
    const ok = await request.get(`${API}/api/vault-nda/signatures/${amaraId}/document.html`, {
      headers: { Cookie: marcusCookie },
    });
    expect(ok.ok()).toBeTruthy();
    expect(await ok.text()).toContain('Dr. Amara Chen');

    // James (non-signer) CANNOT.
    const jamesCookie = await cookieLogin(request, 'james009');
    const blocked = await request.get(`${API}/api/vault-nda/signatures/${amaraId}/document.html`, {
      headers: { Cookie: jamesCookie },
    });
    expect(blocked.status()).toBe(403);
  });

  // ── Filter UX (signer only) ────────────────────────────────────────────────────

  test('Signer can filter Commons/Room feeds to vault_only / public / all', async ({ request }) => {
    const amaraCookie = await cookieLogin(request, 'amara002');
    await vaultSign(request, amaraCookie, 'Dr. Amara Chen');

    // Create one vault + one public thread so the filter has something to discriminate.
    const ts = Date.now();
    const vaultTitle = `filter-vault-${ts}`;
    const publicTitle = `filter-public-${ts}`;
    await request.post(`${API}/api/rooms/general/threads/new`, {
      headers: { Cookie: amaraCookie, 'Content-Type': 'application/json' },
      data: { title: vaultTitle, content: 'v', is_vault_only: true },
    });
    await request.post(`${API}/api/rooms/general/threads/new`, {
      headers: { Cookie: amaraCookie, 'Content-Type': 'application/json' },
      data: { title: publicTitle, content: 'p', is_vault_only: false },
    });

    const fetchFilter = async (f: string) =>
      (await (await request.get(`${API}/api/rooms/general/threads?limit=200&vault_filter=${f}`, {
        headers: { Cookie: amaraCookie },
      })).json()) as Array<{ title: string }>;

    const all = (await fetchFilter('all')).map(t => t.title);
    expect(all).toContain(vaultTitle);
    expect(all).toContain(publicTitle);

    const pub = (await fetchFilter('public')).map(t => t.title);
    expect(pub).toContain(publicTitle);
    expect(pub).not.toContain(vaultTitle);

    const vault = (await fetchFilter('vault_only')).map(t => t.title);
    expect(vault).toContain(vaultTitle);
    expect(vault).not.toContain(publicTitle);
  });
});
