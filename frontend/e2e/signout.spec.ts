import { test, expect } from '@playwright/test';

const API = 'http://127.0.0.1:3001/api';

// Login sessions captured once per user and reused across tests by injecting the
// cookie. Avoids the 5/min per-IP rate limit on the login endpoint.
const savedSessions: Record<string, import('@playwright/test').Cookie[]> = {};

async function captureSession(page: import('@playwright/test').Page, username: string, password = 'dev-password-123') {
  await page.context().clearCookies();
  const res = await page.request.post(`${API}/auth/login`, {
    data: { linkedin_id: username, password },
  });
  if (!res.ok()) throw new Error(`Login failed for ${username}: ${res.status()}`);
  const cookies = await page.context().cookies();
  savedSessions[username] = cookies.filter(c => c.name.includes('session') || c.name.includes('signalhouse'));
}

// Restore a previously captured session (no network login needed).
async function restoreSession(page: import('@playwright/test').Page, username = 'jepson001') {
  const cookies = savedSessions[username];
  if (!cookies || cookies.length === 0) throw new Error(`No saved session for ${username}`);
  await page.context().addCookies(cookies);
  await page.goto('/app');
  await expect(page.locator('.navbar-title').first()).toBeVisible({ timeout: 15000 });
}

test.describe('Sign Out', () => {
  // Capture sessions once before all tests run (2 logins total).
  test.beforeAll(async ({ browser }) => {
    const ctx = await browser.newContext();
    const page = await ctx.newPage();
    await captureSession(page, 'jepson001');
    await captureSession(page, 'priya_sharma_ai');
    await ctx.close();
  });

  test.beforeEach(async ({ context }) => {
    // Start each test with a clean slate (no cookie).
    await context.clearCookies();
  });

  test('sidebar Sign Out button is visible when logged in', async ({ page }) => {
    await restoreSession(page);
    await expect(page.locator('[data-testid="sidebar-signout-btn"]')).toBeVisible();
  });

  test('sidebar Sign Out redirects to landing page', async ({ page }) => {
    await restoreSession(page);
    await page.click('[data-testid="sidebar-signout-btn"]');
    await page.waitForURL('/');
    await expect(page.locator('text="Signal House"').first()).toBeVisible();
  });

  test('/app redirects to landing page after sign out', async ({ page }) => {
    await restoreSession(page);
    await page.click('[data-testid="sidebar-signout-btn"]');
    await page.waitForURL('/');

    // ProtectedRoute must bounce an unauthenticated visit back to /.
    await page.goto('/app');
    await expect(page).toHaveURL('/');
  });

  test('backend session cookie is cleared after sign out', async ({ page }) => {
    await restoreSession(page);

    const before = await page.request.get(`${API}/auth/me`);
    expect(before.ok()).toBeTruthy();

    await page.click('[data-testid="sidebar-signout-btn"]');
    await page.waitForURL('/');

    // Cookie is gone — /api/auth/me must now return 401.
    const after = await page.request.get(`${API}/auth/me`);
    expect(after.status()).toBe(401);
  });

  test('settings page Sign Out button is visible', async ({ page }) => {
    await restoreSession(page);
    await page.click('a[href="/app/settings"]');
    await page.waitForURL('**/app/settings');
    await expect(page.locator('[data-testid="settings-signout-btn"]')).toBeVisible();
  });

  test('settings page Sign Out redirects to landing page', async ({ page }) => {
    await restoreSession(page);
    await page.click('a[href="/app/settings"]');
    await page.waitForURL('**/app/settings');
    await page.click('[data-testid="settings-signout-btn"]');
    await page.waitForURL('/');
    await expect(page.locator('text="Signal House"').first()).toBeVisible();
  });

  test('signed-out user sees Sign In on landing page', async ({ page }) => {
    await restoreSession(page);
    await page.click('[data-testid="sidebar-signout-btn"]');
    await page.waitForURL('/');
    await expect(page.locator('.btn-ghost:has-text("Sign In")')).toBeVisible();
  });

  test('can sign in again after signing out (different user)', async ({ page }) => {
    await restoreSession(page);
    await page.click('[data-testid="sidebar-signout-btn"]');
    await page.waitForURL('/');

    // Restore a different user's session.
    await restoreSession(page, 'priya_sharma_ai');
    await expect(page.locator('[data-testid="sidebar-signout-btn"]')).toBeVisible();
  });
});
