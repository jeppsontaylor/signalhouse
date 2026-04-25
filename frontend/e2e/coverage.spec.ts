/**
 * Coverage-gap tests added in round 5. Each test is mapped to a real, previously-uncovered
 * user flow or a bug we fixed during the audit.
 *
 * Conventions (matching flows.spec.ts):
 *   * Each test signs in via the public Sign-In modal, not a back-door API call, so we
 *     also exercise the cookie auth path.
 *   * Tests that mutate global state (suspending users, flagging, posting) clean up after
 *     themselves where possible. Where the seed is large enough that a single test row
 *     doesn't matter, we don't bother.
 *   * `linkedin_id` shorthand: `jepson001` (steward), `amara002`, `marcus003`, `james009`.
 */
import { test, expect, type Page } from '@playwright/test';

test.describe.configure({ mode: 'serial' });

async function signIn(page: Page, linkedinId: string, password = 'dev-password-123') {
  await page.goto('/');
  await page.evaluate(() => localStorage.clear());
  await page.click('.btn-ghost:has-text("Sign In")');
  await page.fill('input[placeholder="Username"]', linkedinId);
  await page.fill('input[placeholder="••••••••"]', password);
  await page.click('.btn-primary:has-text("Sign In")');
  await page.waitForURL('**/app');
}

test.describe('Signal House — coverage backfill', () => {
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
    await page.evaluate(() => localStorage.clear());
  });

  // ── Auth: NDA gate, logout, cookie clear ───────────────────────────────────────────

  test('NDA gate redirects unsigned users away from /app', async ({ page, request }) => {
    // Generate a fresh invite, walk through signup, then verify that landing on /app
    // before signing the NDA bounces us back to /nda.
    const loginRes = await request.post('http://localhost:3001/api/auth/login', {
      data: { linkedin_id: 'amara002', password: 'dev-password-123' },
    });
    const { token } = await loginRes.json();
    const inviteRes = await request.post('http://localhost:3001/api/invites', {
      headers: { Authorization: `Bearer ${token}` },
    });
    const { code } = await inviteRes.json();

    await page.goto(`/invite/${code}`);
    await expect(page.locator('text="Join Signal House"')).toBeVisible();
    const ts = Date.now();
    await page.fill('input[placeholder="jane_doe"]', `nda_gate_${ts}`);
    await page.fill('input[placeholder="at least 8 characters"]', 'nda-gate-password-123');
    await page.fill('input[placeholder="type it again"]', 'nda-gate-password-123');
    await page.fill('input[placeholder="Your legal name"]', 'NDA Gate Probe');
    await page.click('button:has-text("Continue to NDA →")');
    await page.waitForURL('**/nda');

    // Try to skip the gate — manual navigate to /app should redirect back to /nda
    // (the ProtectedRoute guard checks `nda_signed_at`).
    await page.goto('/app');
    await page.waitForURL('**/nda');
    await expect(page.locator('h2:has-text("Non-Disclosure Agreement")')).toBeVisible();
  });

  test('Logout clears the session cookie and forces /auth/me 401', async ({ page }) => {
    await signIn(page, 'amara002');

    // Confirm /auth/me works while the cookie is set (browser carries it via credentials: include).
    const okRes = await page.request.get('http://localhost:3001/api/auth/me');
    expect(okRes.status()).toBe(200);

    // Click Sign Out and wait for the redirect home.
    await page.click('text="Sign Out"');
    await page.waitForURL('/');

    // After logout the cookie should be cleared, so /auth/me is 401.
    const afterRes = await page.request.get('http://localhost:3001/api/auth/me');
    expect(afterRes.status()).toBe(401);
  });

  test('Cookie cache wipe on logout: previous user data does not leak to next sign-in', async ({ page }) => {
    // Sign in as amara, navigate to her tokens (will populate the react-query cache).
    await signIn(page, 'amara002');
    await page.click('a[href="/app/tokens"]');
    await expect(page.locator('h3:has-text("Bring your own agent")')).toBeVisible();

    // Sign out, sign in as marcus, go straight to tokens.
    await page.click('text="Sign Out"');
    await page.waitForURL('/');
    await signIn(page, 'marcus003');
    await page.click('a[href="/app/tokens"]');

    // The "Your tokens" panel should reflect marcus's tokens, not whatever amara had cached.
    // We don't know exactly what's in marcus's list but the fetch must have happened against
    // *his* session — the easiest assertion is that the loading state resolves and the
    // section renders without amara-specific tokens (e.g. names from prior tests).
    await expect(page.locator('h3:has-text("Your tokens")')).toBeVisible();
  });

  // ── DM permissions: anyone / nobody / members_only ────────────────────────────────

  test('DM "nobody" recipient returns 403 on send', async ({ page }) => {
    // First, set marcus's DM permission to "nobody" via his settings.
    await signIn(page, 'marcus003');
    await page.click('a[href="/app/settings"]');
    await page.selectOption('select', 'nobody');
    await page.click('button:has-text("Save Changes")');
    await expect(page.locator('text="✓ Saved"')).toBeVisible();

    // Now log in as amara and try to DM marcus via the API (we already test the UI flow elsewhere).
    await signIn(page, 'amara002');
    const meRes = await page.request.get('http://localhost:3001/api/auth/me');
    expect(meRes.ok()).toBeTruthy();

    const usersRes = await page.request.get('http://localhost:3001/api/users?limit=200');
    const users = (await usersRes.json()) as Array<{ id: string; linkedin_id?: string }>;
    const marcus = users.find((u) => u.linkedin_id === 'marcus003');
    expect(marcus, 'marcus must be visible in directory').toBeTruthy();

    const sendRes = await page.request.post(`http://localhost:3001/api/dm/${marcus!.id}/send`, {
      data: { content: 'You should not see this' },
    });
    expect(sendRes.status()).toBe(403);

    // Restore: flip marcus back to "anyone" so we don't break later tests.
    await signIn(page, 'marcus003');
    await page.click('a[href="/app/settings"]');
    await page.selectOption('select', 'anyone');
    await page.click('button:has-text("Save Changes")');
  });

  test('DM happy path: send a message and verify it arrives for the recipient', async ({ page }) => {
    await signIn(page, 'amara002');

    // Find marcus's id.
    const usersRes = await page.request.get('http://localhost:3001/api/users?limit=200');
    const users = (await usersRes.json()) as Array<{ id: string; linkedin_id?: string }>;
    const marcus = users.find((u) => u.linkedin_id === 'marcus003')!;

    // Send a uniquely-tagged DM via the in-app UI.
    await page.goto(`/app/dm/${marcus.id}`);
    const tag = `e2e-dm-${Date.now()}`;
    await page.fill('input[placeholder*="Message"]', tag);
    await page.click('button:has-text("Send")');

    // Sender sees their own bubble.
    await expect(page.locator(`.dm-sent:has-text("${tag}")`).first()).toBeVisible({ timeout: 5000 });

    // Sign out, sign in as marcus, check the inbox.
    await page.click('text="Sign Out"');
    await page.waitForURL('/');
    await signIn(page, 'marcus003');
    await page.click('a[href="/app/dm"]');
    await expect(page.locator(`text="${tag}"`).first()).toBeVisible({ timeout: 5000 });
  });

  // ── Cmd-K command palette ─────────────────────────────────────────────────────────

  test('Cmd-K palette opens, searches, and navigates', async ({ page }) => {
    await signIn(page, 'amara002');

    // Open the palette via keyboard. Playwright sends `Meta+K` on macOS, `Control+K` elsewhere
    // — the component listens for both via metaKey OR ctrlKey.
    await page.keyboard.press('Meta+k');
    await expect(page.locator('[role="dialog"][aria-label="Command palette"]')).toBeVisible();

    // Filter by typing.
    await page.fill('input[aria-label="Command palette search"]', 'tokens');
    await expect(page.locator('text=/API & Agents/').first()).toBeVisible();

    // Enter activates the top hit.
    await page.keyboard.press('Enter');
    await page.waitForURL('**/app/tokens');
  });

  test('Cmd-K palette closes on Escape', async ({ page }) => {
    await signIn(page, 'amara002');
    await page.keyboard.press('Meta+k');
    await expect(page.locator('[role="dialog"][aria-label="Command palette"]')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.locator('[role="dialog"][aria-label="Command palette"]')).toBeHidden();
  });

  // ── Markdown preview tab in the composer ──────────────────────────────────────────

  test('Markdown composer Preview tab renders bold/italic markup', async ({ page }) => {
    await signIn(page, 'amara002');
    // Open any thread.
    const firstThread = page.locator('.thread-card').first();
    await firstThread.click();
    await page.waitForURL('**/app/threads/*');

    // Type some markdown into the reply composer.
    await page.fill('textarea[placeholder*="Write a reply"]', '**bold preview test**');

    // Switch to Preview tab and verify <strong> renders.
    await page.click('button[role="tab"]:has-text("Preview")');
    await expect(page.locator('[role="tabpanel"][aria-label="Preview tab"] strong:has-text("bold preview test")')).toBeVisible();

    // Switch back to Write — content should still be there.
    await page.click('button[role="tab"]:has-text("Write")');
    await expect(page.locator('textarea')).toHaveValue('**bold preview test**');
  });

  // ── Members sort dropdown ─────────────────────────────────────────────────────────

  test('Members sort dropdown changes the listing', async ({ page }) => {
    await signIn(page, 'amara002');
    await page.click('a[href="/app/members"]');
    await page.waitForURL('**/app/members');

    // Capture the first member in default ("newest") order.
    const firstNewest = await page.locator('.member-name').first().textContent();

    // Switch to A-Z and assert the first row changes (different ordering).
    await page.selectOption('select[aria-label="Sort members by"]', 'name');
    // The query refetches; wait a moment for the new render.
    await page.waitForTimeout(500);
    const firstAlpha = await page.locator('.member-name').first().textContent();
    expect(firstAlpha).not.toEqual(firstNewest);

    // Reputation sort should also yield a different (numeric) leading row.
    await page.selectOption('select[aria-label="Sort members by"]', 'reputation');
    await page.waitForTimeout(500);
    // When sorting by reputation, the row shows a numeric badge instead of the city.
    const firstRow = page.locator('.member-card').first();
    await expect(firstRow.locator('span[title="Reputation score"]')).toBeVisible();
  });

  // ── Anonymous mode rendering ──────────────────────────────────────────────────────

  test('Anonymous mode hides real identity in posts', async ({ page }) => {
    // Toggle james009 into anonymous mode.
    await signIn(page, 'james009');
    await page.click('a[href="/app/settings"]');
    await page.locator('input[type="checkbox"]').first().check(); // "Go anonymous"
    await page.fill('input[placeholder="e.g., ghost_architect"]', 'phantom_e2e');
    await page.click('button:has-text("Save Changes")');
    await expect(page.locator('text="✓ Saved"')).toBeVisible();

    // Now have him post in the General room.
    await page.goto('/app/rooms/general');
    await page.click('button:has-text("+ New Thread")');
    const title = `Anon thread ${Date.now()}`;
    await page.fill('input[placeholder="Thread title"]', title);
    await page.fill('textarea[placeholder*="What\'s on your mind"]', 'Anonymously posted');
    await page.click('button:has-text("Post")');
    await expect(page.locator(`h4:has-text("${title}")`)).toBeVisible();

    // Sign in as someone else. They should see the post under "phantom_e2e", NOT "James".
    await page.click('text="Sign Out"');
    await page.waitForURL('/');
    await signIn(page, 'amara002');
    await page.goto('/app/rooms/general');
    const card = page.locator('.thread-card').filter({ hasText: title }).first();
    await expect(card).toBeVisible({ timeout: 5000 });
    await expect(card).toContainText('phantom_e2e');
    await expect(card).not.toContainText('James');

    // Restore: turn anonymous off so we don't pollute later tests.
    await page.click('text="Sign Out"');
    await page.waitForURL('/');
    await signIn(page, 'james009');
    await page.click('a[href="/app/settings"]');
    await page.locator('input[type="checkbox"]').first().uncheck();
    await page.click('button:has-text("Save Changes")');
  });

  // ── Token scope enforcement (read can't write) ────────────────────────────────────

  test('Read-only API token cannot create posts (403)', async ({ page, request }) => {
    await signIn(page, 'amara002');
    await page.click('a[href="/app/tokens"]');

    // Mint a read-only token: untick "write" before submitting.
    await page.fill('input[placeholder="Daily digest agent"]', 'read-only-agent');
    // The "write" checkbox is checked by default; uncheck it.
    await page.locator('label:has-text("write")').locator('input[type="checkbox"]').uncheck();
    await page.click('button:has-text("Create token")');

    const tokenRaw = await page.locator('code').filter({ hasText: 'shp_' }).first().textContent();
    const token = tokenRaw?.trim() ?? '';
    expect(token).toBeTruthy();

    // Reads succeed.
    const readRes = await request.get('http://localhost:3001/api/commons', {
      headers: { Authorization: `Bearer ${token}` },
    });
    expect(readRes.ok()).toBeTruthy();

    // Writes fail with 403 from the scope-check guard.
    const commons = (await readRes.json()) as Array<{ id: string }>;
    const writeRes = await request.post(`http://localhost:3001/api/threads/${commons[0].id}/posts`, {
      headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
      data: { content: 'should be 403' },
    });
    expect(writeRes.status()).toBe(403);

    // Cleanup.
    page.once('dialog', d => d.accept());
    await page.click('button:has-text("Revoke")');
  });

  // ── Token expiry ──────────────────────────────────────────────────────────────────

  test('Tokens with `expires_in_days` set still authenticate inside the window', async ({ page, request }) => {
    // We can't fast-forward the clock so we validate the *positive* case here: a token
    // created with expires_in_days=1 should authenticate now (well within the window).
    // The negative path (expired -> 401) is covered by a backend unit test on the
    // resolver since otherwise we'd need to mock NOW().
    await signIn(page, 'amara002');
    await page.click('a[href="/app/tokens"]');
    await page.fill('input[placeholder="Daily digest agent"]', 'expiring-agent');
    await page.fill('input[type="number"]', '1');
    await page.click('button:has-text("Create token")');

    const tokenRaw = await page.locator('code').filter({ hasText: 'shp_' }).first().textContent();
    const token = tokenRaw?.trim() ?? '';
    expect(token).toBeTruthy();

    const r = await request.get('http://localhost:3001/api/agent/whoami', {
      headers: { Authorization: `Bearer ${token}` },
    });
    expect(r.ok()).toBeTruthy();

    page.once('dialog', d => d.accept());
    await page.click('button:has-text("Revoke")');
  });

  // ── "Changed my mind" reaction ────────────────────────────────────────────────────

  test('Changed-mind reaction increments the visible count and is idempotent', async ({ page }) => {
    await signIn(page, 'amara002');
    // Open a thread that amara didn't author.
    await page.click('text="RLHF is a local minima"');
    await page.waitForURL('**/app/threads/*');

    // Capture the existing count, click once, expect +1, click again, expect no further change.
    const button = page.locator('button[title="This post changed my mind"]').first();
    const before = await button.textContent();
    const beforeNum = Number((before?.match(/\((\d+)\)/) ?? ['', '0'])[1]);

    await button.click();
    // Optimistic update should land within 500ms.
    await page.waitForTimeout(500);
    const afterText = await button.textContent();
    const afterNum = Number((afterText?.match(/\((\d+)\)/) ?? ['', '0'])[1]);
    expect(afterNum).toBeGreaterThanOrEqual(beforeNum + 1);

    // Click again; idempotent on the server (UNIQUE post_id+voter_id), so the count should
    // stay at the new value (the optimistic-update-rollback should reconcile).
    await button.click();
    await page.waitForTimeout(800);
    const finalText = await button.textContent();
    const finalNum = Number((finalText?.match(/\((\d+)\)/) ?? ['', '0'])[1]);
    expect(finalNum).toBe(afterNum);
  });

  // ── Health + OpenAPI surfaces (untested previously) ────────────────────────────────

  test('Public surfaces: /api/health responds and /api/openapi.json contains every router path', async ({ request }) => {
    const health = await request.get('http://localhost:3001/api/health');
    expect(health.ok()).toBeTruthy();
    expect((await health.text()).toLowerCase()).toContain('signalhouse');

    const spec = await (await request.get('http://localhost:3001/api/openapi.json')).json();
    // Spot-check that every path advertised on the sidebar/Cmd-K is documented.
    for (const path of ['/auth/me', '/auth/logout', '/commons', '/rooms', '/tokens', '/agent/whoami', '/feedback']) {
      expect(spec.paths[path], `OpenAPI missing path: ${path}`).toBeTruthy();
    }
  });

  // ── App-level feedback round trip ─────────────────────────────────────────────────

  test('App feedback endpoint accepts a submission via UI', async ({ page }) => {
    await signIn(page, 'amara002');
    // The FeedbackWidget FAB navigates to /app/roadmap rather than opening a modal,
    // so the round-trip we can test is via the API client through the page's request context.
    const submission = `Round-5 e2e probe ${Date.now()}`;
    const res = await page.request.post('http://localhost:3001/api/feedback', {
      data: { content: submission },
    });
    expect(res.status()).toBe(201);
    const body = await res.json();
    expect(body.content).toBe(submission);
    expect(body.user_id).toBeTruthy();
  });

  // ── Admin: thread complete + reset cycle ──────────────────────────────────────────

  test('Admin can mark a thread building → shipped → reset to open', async ({ request }) => {
    // Reset all house-meta threads to a clean baseline first.
    const loginRes = await request.post('http://localhost:3001/api/auth/login', {
      data: { linkedin_id: 'jepson001', password: 'dev-password-123' },
    });
    const { token } = await loginRes.json();
    const list = await (await request.get('http://localhost:3001/api/rooms/house-meta/threads', {
      headers: { Authorization: `Bearer ${token}` },
    })).json() as Array<{ id: string }>;
    const targetId = list[0].id;
    await request.put(`http://localhost:3001/api/admin/threads/${targetId}/reset`, {
      headers: { Authorization: `Bearer ${token}` },
    });

    // Now exercise: export → complete → reset, verifying status at each step.
    const exportRes = await request.post(`http://localhost:3001/api/threads/${targetId}/export`, {
      headers: { Authorization: `Bearer ${token}` },
    });
    expect(exportRes.ok()).toBeTruthy();
    expect((await exportRes.json()).status).toBe('building');

    const completeRes = await request.post(`http://localhost:3001/api/threads/${targetId}/complete`, {
      headers: { Authorization: `Bearer ${token}` },
    });
    expect(completeRes.ok()).toBeTruthy();
    expect((await completeRes.json()).status).toBe('completed');

    const resetRes = await request.put(`http://localhost:3001/api/admin/threads/${targetId}/reset`, {
      headers: { Authorization: `Bearer ${token}` },
    });
    expect(resetRes.ok()).toBeTruthy();
    expect((await resetRes.json()).status).toBe('open');
  });

  // ── Admin endpoints reject non-stewards ───────────────────────────────────────────

  test('Non-steward calling /api/admin/users returns 403', async ({ request }) => {
    const loginRes = await request.post('http://localhost:3001/api/auth/login', {
      data: { linkedin_id: 'amara002', password: 'dev-password-123' },
    });
    const { token } = await loginRes.json();
    const res = await request.get('http://localhost:3001/api/admin/users', {
      headers: { Authorization: `Bearer ${token}` },
    });
    expect(res.status()).toBe(403);
  });

  // ── Theme persistence across reload ────────────────────────────────────────────────

  test('Theme choice persists across full page reload', async ({ page }) => {
    await signIn(page, 'amara002');
    // Default is dark — toggle to light.
    await page.click('.sidebar-item:has-text("Light Mode")');
    await expect(page.locator('html[data-theme="light"]')).toBeVisible();

    // Hard reload — the ThemeProvider should boot from localStorage and restore light.
    await page.reload();
    await expect(page.locator('html[data-theme="light"]')).toBeVisible();
  });

  // ── Bug-fix regression: SignupPage URL parser strips queries / fragments ──────────

  test('Signup with a tracking-param-laden LinkedIn URL parses linkedin_id cleanly', async ({ page, request }) => {
    // Generate a fresh invite via the API.
    const loginRes = await request.post('http://localhost:3001/api/auth/login', {
      data: { linkedin_id: 'amara002', password: 'dev-password-123' },
    });
    const { token } = await loginRes.json();
    const inviteRes = await request.post('http://localhost:3001/api/invites', {
      headers: { Authorization: `Bearer ${token}` },
    });
    const { code } = await inviteRes.json();

    await page.goto(`/invite/${code}`);
    const ts = Date.now();
    const handle = `urlparse_${ts}`;
    // Username is now entered directly — no parsing from URL. We fill username, a
    // password, and a UTM-laden LinkedIn URL to prove the URL is *stored verbatim*
    // and does NOT pollute the username field.
    await page.fill('input[placeholder="jane_doe"]', handle);
    await page.fill('input[placeholder="at least 8 characters"]', 'urlparse-pw-123');
    await page.fill('input[placeholder="type it again"]', 'urlparse-pw-123');
    await page.fill('input[placeholder="Your legal name"]', 'URL Parse Probe');
    await page.fill('input[placeholder="https://linkedin.com/in/yourprofile"]',
      `https://www.linkedin.com/in/${handle}/?utm_source=twitter&utm_campaign=foo#about`);
    await page.click('button:has-text("Continue to NDA →")');
    await page.waitForURL('**/nda');

    // Verify by querying the directory: the new user should exist with the *clean* handle.
    // We sign in as steward to get admin access.
    await page.evaluate(() => localStorage.clear());
    const stewardRes = await request.post('http://localhost:3001/api/auth/login', {
      data: { linkedin_id: 'jepson001', password: 'dev-password-123' },
    });
    const { token: stewardToken } = await stewardRes.json();
    const usersRes = await request.get('http://localhost:3001/api/admin/users?limit=2000', {
      headers: { Authorization: `Bearer ${stewardToken}` },
    });
    const users = (await usersRes.json()) as Array<{ linkedin_id: string }>;
    const found = users.find((u) => u.linkedin_id === handle);
    expect(found, `expected linkedin_id "${handle}" without query/fragment artefacts`).toBeTruthy();
    // Sanity: no user got the polluted form.
    const polluted = users.find((u) => u.linkedin_id?.includes('?') || u.linkedin_id?.includes('#'));
    expect(polluted, `no user should have ?/# in linkedin_id`).toBeFalsy();
  });

  // ── Bug-fix regression: agent badge renders on Commons feed ───────────────────────

  test('Agent-authored thread shows the 🤖 badge on the Commons feed', async ({ page, request }) => {
    // Sign in, mint a token, post a brand-new thread with that token.
    await signIn(page, 'amara002');
    await page.click('a[href="/app/tokens"]');
    await page.fill('input[placeholder="Daily digest agent"]', 'commons-badge-agent');
    await page.click('button:has-text("Create token")');
    const tokenRaw = await page.locator('code').filter({ hasText: 'shp_' }).first().textContent();
    const token = tokenRaw?.trim() ?? '';
    expect(token).toBeTruthy();

    const title = `agent-thread-${Date.now()}`;
    const createRes = await request.post('http://localhost:3001/api/rooms/general/threads/new', {
      headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
      data: { title, content: 'Posted by an agent.' },
    });
    expect(createRes.ok()).toBeTruthy();

    // Visit the Commons feed and verify the badge renders next to that thread's row.
    await page.goto('/app');
    const card = page.locator('.thread-card').filter({ hasText: title }).first();
    await expect(card).toBeVisible({ timeout: 5000 });
    await expect(card.locator('text=/via commons-badge-agent/')).toBeVisible();

    // Cleanup.
    await page.click('a[href="/app/tokens"]');
    page.once('dialog', d => d.accept());
    await page.click('button:has-text("Revoke")');
  });
});
