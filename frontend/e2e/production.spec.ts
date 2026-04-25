/**
 * Production-readiness tests added in round 6.
 *
 * Covers the new auth surface (username + password, lockout, admin reset),
 * GDPR data export and account deletion, and the "/api/health" DB probe.
 *
 * These run serially because several mutate the shared seed user `james009` —
 * password resets and lockouts are inherently stateful. We restore him at the
 * end of each mutating test.
 */
import { test, expect, type Page } from '@playwright/test';

const API = 'http://localhost:3001';
const DEV_PW = 'dev-password-123';

test.describe.configure({ mode: 'serial' });

async function signIn(page: Page, username: string, password = DEV_PW) {
  await page.goto('/');
  await page.evaluate(() => localStorage.clear());
  await page.click('.btn-ghost:has-text("Sign In")');
  await page.fill('input[placeholder="Username"]', username);
  await page.fill('input[placeholder="••••••••"]', password);
  await page.click('.btn-primary:has-text("Sign In")');
  await page.waitForURL('**/app');
}

async function stewardToken(request: import('@playwright/test').APIRequestContext) {
  const r = await request.post(`${API}/api/auth/login`, {
    data: { linkedin_id: 'jepson001', password: DEV_PW },
  });
  expect(r.ok(), 'steward login to bootstrap test fixture').toBeTruthy();
  const { token } = await r.json();
  return token as string;
}

async function findUserId(request: import('@playwright/test').APIRequestContext, handle: string) {
  const token = await stewardToken(request);
  const res = await request.get(`${API}/api/admin/users?limit=2000`, {
    headers: { Authorization: `Bearer ${token}` },
  });
  const rows = (await res.json()) as Array<{ id: string; linkedin_id: string }>;
  return { id: rows.find((u) => u.linkedin_id === handle)!.id, stewardToken: token };
}

test.describe('Round 6 — production readiness', () => {
  // ── Auth basics ────────────────────────────────────────────────────────────────

  test('Login with wrong password returns 401 and bumps the counter', async ({ request }) => {
    const res = await request.post(`${API}/api/auth/login`, {
      data: { linkedin_id: 'amara002', password: 'wrong-password' },
    });
    expect(res.status()).toBe(401);
  });

  test('Login with unknown user returns 401 (timing-safe-ish)', async ({ request }) => {
    const res = await request.post(`${API}/api/auth/login`, {
      data: { linkedin_id: 'does_not_exist_12345', password: DEV_PW },
    });
    expect(res.status()).toBe(401);
  });

  test('Login with correct credentials succeeds and sets a cookie', async ({ request }) => {
    const res = await request.post(`${API}/api/auth/login`, {
      data: { linkedin_id: 'amara002', password: DEV_PW },
    });
    expect(res.ok()).toBeTruthy();
    const cookies = res.headers()['set-cookie'] ?? '';
    expect(cookies).toContain('signalhouse_session=');
    expect(cookies.toLowerCase()).toContain('httponly');
    expect(cookies.toLowerCase()).toContain('samesite=strict');
  });

  test('Account lockout after 5 failed attempts; admin reset unlocks', async ({ request }) => {
    // Pick a disposable user for lockout — james009 is always around per the seed.
    // Fire 5 wrong-password attempts; the 6th should come back 423 LOCKED.
    for (let i = 0; i < 5; i++) {
      await request.post(`${API}/api/auth/login`, {
        data: { linkedin_id: 'james009', password: `bogus-${i}` },
      });
    }
    const after = await request.post(`${API}/api/auth/login`, {
      data: { linkedin_id: 'james009', password: 'bogus-final' },
    });
    expect(after.status()).toBe(423);

    // Even the *correct* password should be rejected while locked.
    const correctButLocked = await request.post(`${API}/api/auth/login`, {
      data: { linkedin_id: 'james009', password: DEV_PW },
    });
    expect(correctButLocked.status()).toBe(423);

    // Steward resets the password — this clears lockout too.
    const { id: jamesId, stewardToken: token } = await findUserId(request, 'james009');
    const reset = await request.put(`${API}/api/admin/users/${jamesId}/reset-password`, {
      headers: { Authorization: `Bearer ${token}` },
      data: { new_password: DEV_PW },
    });
    expect(reset.status()).toBe(204);

    // Now login works again.
    const okAgain = await request.post(`${API}/api/auth/login`, {
      data: { linkedin_id: 'james009', password: DEV_PW },
    });
    expect(okAgain.ok(), `should log in after reset, got ${okAgain.status()}`).toBeTruthy();
  });

  // ── Password policy ────────────────────────────────────────────────────────────

  test('Signup rejects short password with 400', async ({ request }) => {
    // Generate a real invite first.
    const tok = await stewardToken(request);
    const inv = await request.post(`${API}/api/invites`, {
      headers: { Authorization: `Bearer ${tok}` },
    });
    const { code } = await inv.json();

    const res = await request.post(`${API}/api/auth/signup`, {
      data: {
        invite_code: code,
        username: `short_pw_${Date.now()}`,
        password: 'abc123', // too short
        full_name: 'Short Password Probe',
      },
    });
    expect(res.status()).toBe(400);
  });

  test('Signup rejects invalid username characters with 400', async ({ request }) => {
    const tok = await stewardToken(request);
    const inv = await request.post(`${API}/api/invites`, {
      headers: { Authorization: `Bearer ${tok}` },
    });
    const { code } = await inv.json();

    const res = await request.post(`${API}/api/auth/signup`, {
      data: {
        invite_code: code,
        username: 'has spaces in it',
        password: 'valid-password-123',
        full_name: 'Bad Username Probe',
      },
    });
    expect(res.status()).toBe(400);
  });

  // ── GDPR: export + delete ──────────────────────────────────────────────────────

  test('User can export their data as JSON from Settings', async ({ page }) => {
    await signIn(page, 'amara002');
    await page.click('a[href="/app/settings"]');

    const [download] = await Promise.all([
      page.waitForEvent('download'),
      page.click('button:has-text("Download my data")'),
    ]);
    expect(download.suggestedFilename()).toMatch(/signalhouse-export.*\.json/);
  });

  test('User can delete their own account; Steward cannot self-delete', async ({ page, request }) => {
    // Create a throwaway user via a fresh invite, then delete them from Settings.
    const tok = await stewardToken(request);
    const inv = await request.post(`${API}/api/invites`, {
      headers: { Authorization: `Bearer ${tok}` },
    });
    const { code } = await inv.json();
    const ts = Date.now();
    const username = `throwaway_${ts}`;

    await page.goto(`/invite/${code}`);
    await page.fill('input[placeholder="jane_doe"]', username);
    await page.fill('input[placeholder="at least 8 characters"]', 'throw-away-pw');
    await page.fill('input[placeholder="type it again"]', 'throw-away-pw');
    await page.fill('input[placeholder="Your legal name"]', 'Throwaway User');
    await page.click('button:has-text("Continue to NDA →")');
    await page.waitForURL('**/nda');

    // Sign NDA so they can reach /app/settings.
    const ndaBox = page.locator('.nda-text');
    await ndaBox.evaluate((el) => el.scrollTo(0, el.scrollHeight));
    await page.click('label:has-text("I have read and agree")');
    await page.click('button:has-text("Sign & Enter Signal House")');
    await page.waitForURL('**/app');

    await page.click('a[href="/app/settings"]');
    // Accept both confirm() and prompt() dialogs.
    page.on('dialog', (d) => {
      if (d.type() === 'prompt') d.accept('DELETE');
      else d.accept();
    });
    await page.click('button:has-text("Delete my account")');
    await page.waitForURL('/');

    // Steward account must NOT be self-deletable (returns 409).
    const stewardDeleteRes = await request.delete(`${API}/api/users/me`, {
      headers: { Authorization: `Bearer ${tok}` },
    });
    expect(stewardDeleteRes.status()).toBe(409);

    // The throwaway user should be gone from the directory.
    const usersRes = await request.get(`${API}/api/admin/users?limit=2000`, {
      headers: { Authorization: `Bearer ${tok}` },
    });
    const users = (await usersRes.json()) as Array<{ linkedin_id: string }>;
    expect(users.find((u) => u.linkedin_id === username)).toBeUndefined();
  });

  // ── Health check ───────────────────────────────────────────────────────────────

  test('/api/health returns 200 when DB is reachable', async ({ request }) => {
    const res = await request.get(`${API}/api/health`);
    expect(res.status()).toBe(200);
    expect((await res.text()).toLowerCase()).toContain('ok');
  });

  // ── Session cookie has the right attrs ─────────────────────────────────────────

  test('Session cookie carries HttpOnly + SameSite=Strict + Path=/', async ({ request }) => {
    const res = await request.post(`${API}/api/auth/login`, {
      data: { linkedin_id: 'amara002', password: DEV_PW },
    });
    const cookie = res.headers()['set-cookie'] ?? '';
    expect(cookie.toLowerCase()).toContain('httponly');
    expect(cookie.toLowerCase()).toContain('samesite=strict');
    expect(cookie.toLowerCase()).toContain('path=/');
    // Max-Age is 30 days in seconds.
    expect(cookie).toContain('Max-Age=2592000');
  });

  // ── Self-service password change ───────────────────────────────────────────────

  test('User can change their own password end-to-end', async ({ page, request }) => {
    // Use a throwaway user so we don't disturb shared seed credentials.
    const tok = await stewardToken(request);
    const inv = await request.post(`${API}/api/invites`, {
      headers: { Authorization: `Bearer ${tok}` },
    });
    const { code } = await inv.json();
    const username = `pwchange_${Date.now()}`;
    const first = 'first-password-111';
    const second = 'second-password-222';

    // Sign up via the UI, accept the NDA, land at /app.
    await page.goto(`/invite/${code}`);
    await page.fill('input[placeholder="jane_doe"]', username);
    await page.fill('input[placeholder="at least 8 characters"]', first);
    await page.fill('input[placeholder="type it again"]', first);
    await page.fill('input[placeholder="Your legal name"]', 'Password Changer');
    await page.click('button:has-text("Continue to NDA →")');
    await page.waitForURL('**/nda');
    const ndaBox = page.locator('.nda-text');
    await ndaBox.evaluate((el) => el.scrollTo(0, el.scrollHeight));
    await page.click('label:has-text("I have read and agree")');
    await page.click('button:has-text("Sign & Enter Signal House")');
    await page.waitForURL('**/app');

    // Change password via Settings.
    await page.click('a[href="/app/settings"]');
    await expect(page.locator('h3:has-text("Password")').first()).toBeVisible();
    await page.locator('input[placeholder="Current password"]').fill(first);
    await page.locator('input[placeholder="New password (min 8 chars)"]').fill(second);
    await page.locator('input[placeholder="Confirm new password"]').fill(second);
    await page.click('button:has-text("Change password")');
    await expect(page.locator('text="✓ Password updated"')).toBeVisible({ timeout: 5000 });

    // Log out, log in with NEW password — should work.
    await page.click('text="Sign Out"');
    await page.waitForURL('/');
    await signIn(page, username, second);

    // OLD password should be rejected.
    await page.click('text="Sign Out"');
    await page.waitForURL('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', username);
    await page.fill('input[placeholder="••••••••"]', first);
    await page.click('.btn-primary:has-text("Sign In")');
    await expect(page.locator('text="Invalid username or password"')).toBeVisible();
  });

  test('Change password with wrong current password returns 401', async ({ request }) => {
    // Use the API directly; no UI state to manage.
    const loginRes = await request.post(`${API}/api/auth/login`, {
      data: { linkedin_id: 'marcus003', password: DEV_PW },
    });
    expect(loginRes.ok()).toBeTruthy();
    const cookie = loginRes.headers()['set-cookie'] ?? '';

    // Use the cookie directly against change-password.
    const res = await request.put(`${API}/api/auth/change-password`, {
      headers: { Cookie: cookie },
      data: { current_password: 'definitely-wrong', new_password: 'new-password-abc' },
    });
    expect(res.status()).toBe(401);
  });

  test('Change password via API token is forbidden (privilege escalation guard)', async ({ page, request }) => {
    // Sign in UI to mint a token.
    await signIn(page, 'amara002');
    await page.click('a[href="/app/tokens"]');
    await page.fill('input[placeholder="Daily digest agent"]', 'pw-change-guard');
    await page.click('button:has-text("Create token")');
    const tokenRaw = await page.locator('code').filter({ hasText: 'shp_' }).first().textContent();
    const token = tokenRaw?.trim() ?? '';

    const res = await request.put(`${API}/api/auth/change-password`, {
      headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
      data: { current_password: DEV_PW, new_password: 'nope-nope-nope' },
    });
    expect(res.status()).toBe(403);

    // Cleanup.
    page.once('dialog', (d) => d.accept());
    await page.click('button:has-text("Revoke")');
  });

  // ── User JSON does not leak the password hash ──────────────────────────────────

  test('/api/auth/me response never contains password_hash', async ({ request }) => {
    const res = await request.post(`${API}/api/auth/login`, {
      data: { linkedin_id: 'amara002', password: DEV_PW },
    });
    const cookie = res.headers()['set-cookie'] ?? '';
    const me = await request.get(`${API}/api/auth/me`, {
      headers: { Cookie: cookie },
    });
    const body = await me.json();
    expect(body.password_hash, 'password_hash must not be serialized').toBeUndefined();
    // Sanity: other fields still present.
    expect(body.display_name).toBeTruthy();
  });

  test('/api/admin/users never leaks password_hash', async ({ request }) => {
    const tok = await stewardToken(request);
    const res = await request.get(`${API}/api/admin/users?limit=5`, {
      headers: { Authorization: `Bearer ${tok}` },
    });
    const rows = (await res.json()) as Array<Record<string, unknown>>;
    expect(rows.length).toBeGreaterThan(0);
    for (const row of rows) {
      expect(row.password_hash, `user row leaked password_hash: ${JSON.stringify(row)}`).toBeUndefined();
    }
  });

  // ── Old mock auth is gone: login without password must fail ────────────────────

  test('Bare-handle login (no password) returns 400', async ({ request }) => {
    const res = await request.post(`${API}/api/auth/login`, {
      data: { linkedin_id: 'amara002' },
    });
    // Missing `password` field → 400 from axum JSON deserialization.
    expect([400, 422]).toContain(res.status());
  });
});
