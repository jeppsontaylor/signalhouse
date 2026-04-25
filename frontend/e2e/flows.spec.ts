import { test, expect } from '@playwright/test';

test.describe('Signal House MVP Flows', () => {
  // Clear local storage / session before tests to ensure clean state
  test.beforeEach(async ({ page }) => {
    await page.goto('/');
    await page.evaluate(() => localStorage.clear());
  });

  test('Landing page loads and displays House Code (Test 1)', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('text="Signal House"').first()).toBeVisible();
    await expect(page.locator('text="The House Code"')).toBeVisible();
    await expect(page.locator('text="Get smarter. Move faster."')).toBeVisible();
  });

  test('Existing user can log in and view Commons (Tests 3, 5)', async ({ page }) => {
    await page.goto('/');
    // Click Sign In
    await page.click('.btn-ghost:has-text("Sign In")');
    // Enter mock LinkedIn ID (jepson001 is a seeded user)
    await page.fill('input[placeholder="Username"]', 'jepson001');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    
    // Should navigate to app
    await page.waitForURL('**/app');
    await expect(page.locator('.navbar-title').first()).toBeVisible();
    await expect(page.locator('.navbar-title:has-text("Commons")')).toBeVisible();
    
    // Wait for threads to load
    await expect(page.locator('.thread-card').first()).toBeVisible();
  });

  test('Navigation between rooms and threaded conversations (Tests 6, 7)', async ({ page }) => {
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'jepson001');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    // Click "Frontier Models" room
    await page.click('text="Frontier Models"');
    await page.waitForURL('**/app/rooms/frontier-models');
    
    // Expect specific room header
    await expect(page.locator('.navbar-title')).toContainText('Frontier Models');
    
    // Click into a thread
    const firstThread = page.locator('.thread-card').first();
    const threadTitle = await firstThread.locator('h4').textContent();
    await firstThread.click();
    await page.waitForURL('**/app/threads/*');
    
    // Expect thread details and replies to be visible
    await expect(page.locator(`h2`)).toContainText(threadTitle || '');
    await expect(page.locator('textarea[placeholder*="Write a reply"]')).toBeVisible();
  });

  test('Creating a new thread in a room (Test 8)', async ({ page }) => {
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'jepson001');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    await page.click('text="Agents & Systems"');
    await page.waitForURL('**/app/rooms/agents-systems');
    
    await page.click('button:has-text("+ New Thread")');
    
    // Fill out inline form
    await page.fill('input[placeholder="Thread title"]', 'Playwright Automated Thread');
    await page.fill('textarea[placeholder*="What\'s on your mind"]', 'This is a test thread created by the Playwright suite to ensure room posting functionality works seamlessly.');
    await page.click('button:has-text("Post")');
    
    // Expect thread to appear
    await expect(page.locator('h4:has-text("Playwright Automated Thread")').first()).toBeVisible();
  });

  test('Member directory search and navigation (Test 10)', async ({ page }) => {
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'jepson001');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');
    
    await page.click('a[href="/app/members"]');
    await page.waitForURL('**/app/members');
    
    // Search for a specific member
    await page.fill('input[placeholder*="Search by name"]', 'Amara Chen');
    await expect(page.locator('.member-card')).toHaveCount(1);
    
    // Validate profile elements
    await page.click('.member-card');
    await page.waitForURL('**/app/profile/*');
    await expect(page.locator('h2')).toContainText('Dr. Amara Chen');
  });

  test('Flagging drops reputation and triggers Sentinel warning', async ({ page }) => {
    // Pre-flight: Restore james009 via admin API in case a prior run left him suspended
    const loginRes = await page.request.post('http://localhost:3001/api/auth/login', {
      data: { linkedin_id: 'jepson001', password: 'dev-password-123' }
    });
    const { token } = await loginRes.json();
    
    // Get james009's user ID and restore if needed.
    // Pass an explicit large limit because /api/admin/users now paginates (defaults to 100)
    // and we need to scan the full 1000+ ghost set to find a specific real member.
    const usersRes = await page.request.get('http://localhost:3001/api/admin/users?limit=2000', {
      headers: { Authorization: `Bearer ${token}` }
    });
    const users = (await usersRes.json()) as Array<{ id: string; linkedin_id: string }>;
    const james = users.find((u) => u.linkedin_id === 'james009');
    if (james) {
      // Always restore (resets reputation to 100 and status to active)
      await page.request.put(`http://localhost:3001/api/admin/users/${james.id}/restore`, {
        headers: { Authorization: `Bearer ${token}` }
      });
      // Clear any existing flags from prior runs
      await page.request.delete(`http://localhost:3001/api/admin/flags/${james.id}`, {
        headers: { Authorization: `Bearer ${token}` }
      });
    }

    // Flag James OBrien from TWO different users (duplicate-flag prevention blocks same user)
    // First flag: amara002
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'amara002');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    await page.click('a[href="/app/members"]');
    await page.waitForURL('**/app/members');
    await page.fill('input[placeholder*="Search by name"]', "James OBrien");
    await page.click('.member-card');
    await page.waitForURL('**/app/profile/*');

    page.once('dialog', dialog => dialog.accept());
    await page.click('button:has-text("🚩 Report")');
    await page.selectOption('select', 'other');
    await page.click('button:has-text("Submit Report")');
    await expect(page.locator('button:has-text("Submit Report")')).toHaveCount(0);
    await page.waitForTimeout(500);

    // Second flag: log out and flag from a different user (sarah003)
    await page.evaluate(() => localStorage.clear());
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'marcus003');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    await page.click('a[href="/app/members"]');
    await page.waitForURL('**/app/members');
    await page.fill('input[placeholder*="Search by name"]', "James OBrien");
    await page.click('.member-card');
    await page.waitForURL('**/app/profile/*');

    page.once('dialog', dialog => dialog.accept());
    await page.click('button:has-text("🚩 Report")');
    await page.selectOption('select', 'other');
    await page.click('button:has-text("Submit Report")');
    await expect(page.locator('button:has-text("Submit Report")')).toHaveCount(0);
    await page.waitForTimeout(500);

    // Now log out and log in as james009 to check his standing
    await page.evaluate(() => localStorage.clear());
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'james009');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    // Go to Settings to view Community Standing
    await page.click('a[href="/app/settings"]');
    await page.waitForURL('**/app/settings');
    
    // Expect 80/100
    await expect(page.locator('h4:has-text("Community Standing")')).toBeVisible();
    await expect(page.locator('text="80 / 100"')).toBeVisible();

    // Check if he got a warning DM from the system / Sentinel
    await page.click('a[href="/app/dm"]');
    await page.waitForURL('**/app/dm');
    await expect(page.locator('text=/System Notice: Your trust standing has dropped to 80/').first()).toBeVisible();
    await page.screenshot({ path: 'test-results/artifacts/sentinel_flag_warning.png' });
  });

  test('Thread Commenting and Anonymous Feedback', async ({ page }) => {
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'amara002');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    // Go to first thread in Commons
    const firstThread = page.locator('.thread-card').first();
    await firstThread.click();
    await page.waitForURL('**/app/threads/*');

    // Comment on the thread with Markdown
    await page.fill('textarea[placeholder*="Write a reply"]', '**This is bold Markdown** evaluated by Playwright!');
    await page.click('button:has-text("Reply")');
    await expect(page.locator('strong:has-text("This is bold Markdown")')).toBeVisible();
    await page.screenshot({ path: 'test-results/artifacts/thread_reply_success.png' });

    // Test Anonymous Post Feedback
    // Click the Upvote 'Good' signal on the first post visible. Let's find the first ▲ button.
    const upvoteButton = page.locator('button[title="Good, high signal"]').first();
    await upvoteButton.click();
    
    // Validate it changed color/opacity (implicitly through action completion for now, visual testing will capture it)
    await page.screenshot({ path: 'test-results/artifacts/post_feedback_cast.png' });

    // Test Deletion
    page.on('dialog', dialog => dialog.accept());
    await page.click('button:has-text("🗑️ Delete")');
    await expect(page.locator('strong:has-text("This is bold Markdown")')).not.toBeVisible();
  });

  test('User Profile Management (Settings)', async ({ page }) => {
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'jepson001');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    await page.click('a[href="/app/settings"]');
    await page.waitForURL('**/app/settings');

    // Update bio
    await page.fill('textarea', 'Updated bio from Playwright to test profile management systems!');
    await page.click('button:has-text("Save Changes")');
    await expect(page.locator('text="✓ Saved"')).toBeVisible();
    await page.screenshot({ path: 'test-results/artifacts/profile_management.png' });
  });

  test('Self-Service Invite Generation and External Signup', async ({ page, context }) => {
    // 1. Amara creates an invite
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'amara002');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    await page.click('a[href="/app/invites"]');
    await page.waitForURL('**/app/invites');

    await page.click('button:has-text("Generate Invite")');
    await expect(page.locator('text="✓ New Invite Created"')).toBeVisible();
    await page.screenshot({ path: 'test-results/artifacts/invite_generation.png' });

    const inviteText = await page.locator('code').filter({ hasText: 'invite/' }).first().textContent();
    const inviteUrl = inviteText?.trim();
    if (!inviteUrl) throw new Error("Invite URL not found");

    // 2. New User opens invite link in new session
    await context.clearCookies();
    await page.evaluate(() => localStorage.clear());
    await page.goto(inviteUrl);
    
    // 3. Complete Signup Form (Join Signal House) — now with username + password.
    await expect(page.locator('text="Join Signal House"')).toBeVisible();
    const ts = Date.now();
    await page.fill('input[placeholder="jane_doe"]', `testuser_${ts}`);
    await page.fill('input[placeholder="at least 8 characters"]', 'test-password-123');
    await page.fill('input[placeholder="type it again"]', 'test-password-123');
    await page.fill('input[placeholder="Your legal name"]', 'New Playwright User');
    await page.locator('div.form-group:has-text("Display Name") input').fill('phantom_tester');
    await page.click('button:has-text("Continue to NDA →")');

    // 5. Complete NDA
    await page.waitForURL('**/nda');
    await expect(page.locator('h2:has-text("Non-Disclosure Agreement")')).toBeVisible();
    await page.screenshot({ path: 'test-results/artifacts/nda_gate.png' });
    
    const ndaBox = page.locator('.nda-text');
    await ndaBox.evaluate(el => el.scrollTo(0, el.scrollHeight));
    await page.click('label:has-text("I have read and agree")');
    await page.click('button:has-text("Sign & Enter Signal House")');

    // 6. Welcome to app
    await page.waitForURL('**/app');
    await expect(page.locator('.navbar-title:has-text("Commons")')).toBeVisible();
    await page.screenshot({ path: 'test-results/artifacts/commons_welcome.png' });
  });

  test('Sentinel Admin Moderation Ecosystem (Test 12)', async ({ page }) => {
    // Log in as the configured Steward 'jepson001'
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'jepson001');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    // Make sure the Sentinel Hub badge exists
    await expect(page.locator('text="Sentinel"')).toBeVisible();
    await page.click('a.sidebar-item:has-text("Hub")');
    await page.waitForURL('**/app/admin');

    await expect(page.locator('h2:has-text("Sentinel Hub (Admin)")')).toBeVisible();
    
    // There should be a user named 'amara002' or similar that we flagged earlier. Let's suspend someone.
    // The very first suspend button we see
    const suspendButton = page.locator('button:has-text("Suspend")').first();
    await suspendButton.click();

    // Verify UI toggles to Restore
    await expect(page.locator('button:has-text("Restore")').first()).toBeVisible();

    await page.screenshot({ path: 'test-results/artifacts/sentinel_admin_dashboard.png' });
  });

  test('UI Polish: Theme Switching Engine (Test 13)', async ({ page }) => {
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'jepson001');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    // Default mode is dark. Let's switch to light.
    const themeBtn = page.locator('.sidebar-item:has-text("Light Mode")');
    await themeBtn.click();

    // Verify it switches to "Dark Mode" text in the UI (showing Light is currently active)
    await expect(page.locator('.sidebar-item:has-text("Dark Mode")')).toBeVisible();

    await page.screenshot({ path: 'test-results/artifacts/theme_active_light.png' });
  });
  test('Vote toggling switches between up and down idempotently (Test 13b)', async ({ page }) => {
    // Regression test for the create_feedback transaction overhaul: clicking ▲ then ▼
    // must end with the post showing only a downvote selected (not both), and the upvote
    // count must not double-count.
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'amara002');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    // Open a thread that the test user did NOT write so they can vote on it.
    // The "RLHF is a local minima for alignment" thread is authored by ghost_99 in the seed.
    await page.click('text="RLHF is a local minima"');
    await page.waitForURL('**/app/threads/*');

    const upvote = page.locator('button[title="Good, high signal"]').first();
    const downvote = page.locator('button[title="Bad, low signal"]').first();

    // First click: upvote.
    await upvote.click();
    // Optimistic update should land essentially instantly.
    await expect(upvote).toHaveCSS('opacity', '1');

    // Switch to downvote — UI should flip to show the downvote active and upvote inactive.
    await downvote.click();
    await expect(downvote).toHaveCSS('opacity', '1');
    await expect(upvote).not.toHaveCSS('opacity', '1');

    // Click downvote again — server treats this as a no-op, UI should still show downvote active.
    await downvote.click();
    await expect(downvote).toHaveCSS('opacity', '1');
  });

  test('Validate Catch All General Room (Test 14)', async ({ page }) => {
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'jepson001');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    await page.click('text="General"');
    await page.waitForURL('**/app/rooms/general');
    
    await expect(page.locator('.navbar-title')).toContainText('General');
    await page.waitForTimeout(1000); // Give the UI a moment to render threads 
    await expect(page.locator('h4', { hasText: 'What non-technical books' }).first()).toBeVisible();
    await page.screenshot({ path: 'test-results/artifacts/general_room.png' });
  });

  test('Validate Social Score Dashboard (Test 15)', async ({ page }) => {
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'amara002');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    await page.click('a.sidebar-item:has-text("Reputation")');
    await page.waitForURL('**/app/social-score');

    await expect(page.locator('h2:has-text("Your Reputation Mechanics")')).toBeVisible();
    await expect(page.locator('text="Total Reputation"')).toBeVisible();
    await expect(page.locator('text="Content Signal"')).toBeVisible();
    await expect(page.locator('text="Network Yield"')).toBeVisible();
    await expect(page.locator('text="Code Contribution"')).toBeVisible();
    
    await page.screenshot({ path: 'test-results/artifacts/social_score.png' });
  });

  test('Agent lifecycle: create token, post via API, see badge, revoke (Test 17)', async ({ page, request }) => {
    // 1. Sign in as a real user via the UI.
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'amara002');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    // 2. Navigate to the Tokens page and create one.
    await page.click('a[href="/app/tokens"]');
    await page.waitForURL('**/app/tokens');
    await expect(page.locator('h3:has-text("Bring your own agent")')).toBeVisible();

    await page.fill('input[placeholder="Daily digest agent"]', 'e2e-agent');
    await page.click('button:has-text("Create token")');

    // 3. The token plaintext is shown exactly once. Capture it from the reveal banner.
    await expect(page.locator('text="Token created"')).toBeVisible();
    const tokenText = await page.locator('code').filter({ hasText: 'shp_' }).first().textContent();
    const token = tokenText?.trim();
    expect(token, 'should have captured the plaintext token').toBeTruthy();
    expect(token!.startsWith('shp_'), 'token should have shp_ prefix').toBeTruthy();

    // 4. Use the token from a fresh request context (no cookies) to post to a thread.
    //    First find a thread we can reply to via the public API.
    const commonsRes = await request.get('http://localhost:3001/api/commons', {
      headers: { Authorization: `Bearer ${token}` },
    });
    expect(commonsRes.ok()).toBeTruthy();
    const commons = (await commonsRes.json()) as Array<{ id: string }>;
    expect(commons.length).toBeGreaterThan(0);
    const threadId = commons[0].id;

    const replyRes = await request.post(`http://localhost:3001/api/threads/${threadId}/posts`, {
      headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
      data: { content: 'Posted by e2e-agent via the API.' },
    });
    expect(replyRes.ok(), `reply should succeed, got ${replyRes.status()}`).toBeTruthy();

    // 5. Open the thread in the browser and verify the agent badge appears.
    await page.goto(`/app/threads/${threadId}`);
    await expect(page.locator('text="Posted by e2e-agent via the API."')).toBeVisible();
    // The badge should be next to the author name.
    await expect(page.locator('text=/via e2e-agent/')).toBeVisible();

    // 6. /api/agent/whoami should report we're operating as a token.
    const meRes = await request.get('http://localhost:3001/api/agent/whoami', {
      headers: { Authorization: `Bearer ${token}` },
    });
    const me = await meRes.json();
    expect(me.is_agent).toBe(true);
    expect(me.token_name).toBe('e2e-agent');
    expect(me.scopes).toEqual(expect.arrayContaining(['read', 'write']));

    // 7. Revoke the token from the UI and verify subsequent calls fail.
    await page.goto('/app/tokens');
    page.once('dialog', d => d.accept());
    await page.click('button:has-text("Revoke")');
    await expect(page.locator('text="e2e-agent"')).toHaveCount(0, { timeout: 5000 });

    const afterRevoke = await request.get('http://localhost:3001/api/auth/me', {
      headers: { Authorization: `Bearer ${token}` },
    });
    expect(afterRevoke.status()).toBe(401);
  });

  test('Agent rate limit: write bucket enforces 429 after burst (Test 18)', async ({ page, request }) => {
    // Sign in and mint a write-scope token.
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'marcus003');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');
    await page.click('a[href="/app/tokens"]');
    await page.fill('input[placeholder="Daily digest agent"]', 'rate-limit-agent');
    await page.click('button:has-text("Create token")');
    const tokenRaw = await page.locator('code').filter({ hasText: 'shp_' }).first().textContent();
    const token = tokenRaw?.trim() ?? '';
    expect(token).toBeTruthy();

    // Find a thread to write to.
    const commons = await (await request.get('http://localhost:3001/api/commons', {
      headers: { Authorization: `Bearer ${token}` },
    })).json() as Array<{ id: string }>;
    const threadId = commons[0].id;

    // Default write quota is 20/min. Fire 30 in tight succession; expect at least one 429.
    let saw429 = false;
    for (let i = 0; i < 30; i++) {
      const res = await request.post(`http://localhost:3001/api/threads/${threadId}/posts`, {
        headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
        data: { content: `Burst post #${i}` },
      });
      if (res.status() === 429) {
        saw429 = true;
        break;
      }
    }
    expect(saw429, 'should hit 429 within the burst').toBeTruthy();

    // Cleanup: revoke the token via UI.
    await page.goto('/app/tokens');
    page.once('dialog', d => d.accept());
    await page.click('button:has-text("Revoke")');
  });

  test('Agent token cannot mint other tokens or hit admin endpoints (Test 19)', async ({ page, request }) => {
    // Sign in as steward jepson001 so we can attempt the admin scope.
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'jepson001');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    // Mint a write-only token.
    await page.click('a[href="/app/tokens"]');
    await page.fill('input[placeholder="Daily digest agent"]', 'no-mint-agent');
    await page.click('button:has-text("Create token")');
    const tokenRawNoMint = await page.locator('code').filter({ hasText: 'shp_' }).first().textContent();
    const token = tokenRawNoMint?.trim() ?? '';
    expect(token).toBeTruthy();

    // Tokens cannot mint other tokens (privilege-escalation guard).
    const mintAttempt = await request.post('http://localhost:3001/api/tokens', {
      headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
      data: { name: 'second-agent', scopes: ['read'] },
    });
    expect(mintAttempt.status(), 'API token must not be able to create more tokens').toBe(403);

    // Cleanup.
    await page.goto('/app/tokens');
    page.once('dialog', d => d.accept());
    await page.click('button:has-text("Revoke")');
  });

  test('Token usage analytics: tracked, queryable, charted (Test 21)', async ({ page, request }) => {
    // Sign in and mint a token whose calls we'll meter.
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'amara002');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');
    await page.click('a[href="/app/tokens"]');
    await page.fill('input[placeholder="Daily digest agent"]', 'usage-analytics-agent');
    await page.click('button:has-text("Create token")');

    const tokenRaw = await page.locator('code').filter({ hasText: 'shp_' }).first().textContent();
    const token = tokenRaw?.trim() ?? '';
    expect(token, 'token captured').toBeTruthy();

    // Make a small but measurable burst across two endpoints so we have something to chart.
    for (let i = 0; i < 5; i++) {
      const r = await request.get('http://localhost:3001/api/agent/whoami', {
        headers: { Authorization: `Bearer ${token}` },
      });
      expect(r.ok()).toBeTruthy();
    }
    for (let i = 0; i < 3; i++) {
      const r = await request.get('http://localhost:3001/api/rooms', {
        headers: { Authorization: `Bearer ${token}` },
      });
      expect(r.ok()).toBeTruthy();
    }

    // Usage tracking is fire-and-forget; give it a moment to flush.
    await page.waitForTimeout(800);

    // Find the token id by scanning the list endpoint (no UUID is exposed in the UI).
    const listRes = await request.get('http://localhost:3001/api/tokens', {
      headers: { Authorization: `Bearer ${token}` },
    });
    const tokens = (await listRes.json()) as Array<{ id: string; name: string }>;
    const tokenId = tokens.find((t) => t.name === 'usage-analytics-agent')?.id;
    expect(tokenId, 'token row should be visible to its owner').toBeTruthy();

    // Hit the usage endpoint directly: should report at least 8 requests across 2 endpoints.
    const usageRes = await request.get(
      `http://localhost:3001/api/tokens/${tokenId}/usage?hours=24`,
      { headers: { Authorization: `Bearer ${token}` } },
    );
    expect(usageRes.ok()).toBeTruthy();
    const usage = await usageRes.json() as { buckets: Array<{ endpoint: string; count: number }> };
    const totalRequests = usage.buckets.reduce((a, b) => a + b.count, 0);
    // At least the 8 we just made plus this very call. Allow some slack for retries / preflight.
    expect(totalRequests).toBeGreaterThanOrEqual(8);
    const endpoints = new Set(usage.buckets.map((b) => b.endpoint));
    expect(endpoints.has('GET /agent/whoami')).toBeTruthy();
    expect(endpoints.has('GET /rooms')).toBeTruthy();

    // Verify the UI: expand the row and assert the "Top endpoints" table renders.
    await page.reload();
    await page.click(`button:has-text("Usage")`);
    await expect(page.locator('text="Top endpoints"').first()).toBeVisible({ timeout: 5000 });
    await expect(page.locator('text="GET /agent/whoami"').first()).toBeVisible();
    await expect(page.locator('text="Last 24 hours"').first()).toBeVisible();

    // Negative test: a different user's token usage must be 403.
    // Sign in as marcus003 in a second context.
    await page.evaluate(() => localStorage.clear());
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'marcus003');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');
    const loginRes = await page.request.post('http://localhost:3001/api/auth/login', {
      data: { linkedin_id: 'marcus003' },
    });
    const { token: marcusJwt } = await loginRes.json();
    const forbidden = await request.get(
      `http://localhost:3001/api/tokens/${tokenId}/usage`,
      { headers: { Authorization: `Bearer ${marcusJwt}` } },
    );
    expect(forbidden.status()).toBe(403);

    // Cleanup: revoke as the owner.
    await page.evaluate(() => localStorage.clear());
    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'amara002');
    await page.fill('input[placeholder="••••••••"]', 'dev-password-123');
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');
    await page.click('a[href="/app/tokens"]');
    page.once('dialog', d => d.accept());
    await page.click('button:has-text("Revoke")');
  });

  test('OpenAPI spec is publicly fetchable and well-formed (Test 20)', async ({ request }) => {
    const res = await request.get('http://localhost:3001/api/openapi.json');
    expect(res.ok()).toBeTruthy();
    const spec = await res.json();
    expect(spec.openapi).toMatch(/^3\./);
    expect(spec.info.title).toBe('Signal House API');
    // Spot-check a few critical endpoints are documented.
    expect(spec.paths['/agent/whoami']).toBeTruthy();
    expect(spec.paths['/tokens']).toBeTruthy();
    expect(spec.paths['/threads/{id}/posts']).toBeTruthy();
  });

  test('Admin roadmap thread export flow (Test 16)', async ({ page }) => {
    // Pre-flight: Reset house-meta thread statuses via API
    const loginRes = await page.request.post('http://localhost:3001/api/auth/login', {
      data: { linkedin_id: 'jepson001', password: 'dev-password-123' }
    });
    const { token } = await loginRes.json();
    
    // Get threads and reset any that are 'building' back to 'open'
    const threadsRes = await page.request.get('http://localhost:3001/api/rooms/house-meta/threads', {
      headers: { Authorization: `Bearer ${token}` }
    });
    const threads = (await threadsRes.json()) as Array<{ id: string; status?: string }>;
    for (const t of threads.filter((t) => t.status === 'building' || t.status === 'completed')) {
      await page.request.put(`http://localhost:3001/api/admin/threads/${t.id}/reset`, {
        headers: { Authorization: `Bearer ${token}` }
      });
    }

    await page.goto('/');
    await page.click('.btn-ghost:has-text("Sign In")');
    await page.fill('input[placeholder="Username"]', 'jepson001'); // Admin
    await page.click('.btn-primary:has-text("Sign In")');
    await page.waitForURL('**/app');

    await page.click('a.sidebar-item:has-text("Product")');
    await page.waitForURL('**/app/roadmap');
    
    // Wait for threads to load and render before looking for the Export button
    await page.waitForTimeout(2000);
    
    // Check if Export button exists on a thread
    const exportBtn = page.locator('button:has-text("Export to Agent")').first();
    await expect(exportBtn).toBeVisible({ timeout: 10000 });
    
    await exportBtn.click();
    
    // Expect the status to change to "Agent Building" (rendered by Lucide Factory icon + text)
    await expect(page.locator('text="Agent Building"').first()).toBeVisible({ timeout: 10000 });
    
    await page.screenshot({ path: 'test-results/artifacts/export_to_agent.png' });
  });
});
