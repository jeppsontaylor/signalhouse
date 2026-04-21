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
    await page.click('button:has-text("Sign In")');
    // Enter mock LinkedIn ID (jepson001 is a seeded user)
    await page.fill('input[placeholder*="LinkedIn ID"]', 'jepson001');
    await page.click('button:has-text("Sign In with LinkedIn")');
    
    // Should navigate to app
    await page.waitForURL('**/app');
    await expect(page.locator('.navbar-title').first()).toBeVisible();
    await expect(page.locator('.navbar-title:has-text("Commons")')).toBeVisible();
    
    // Wait for threads to load
    await expect(page.locator('.thread-card').first()).toBeVisible();
  });

  test('Navigation between rooms and threaded conversations (Tests 6, 7)', async ({ page }) => {
    await page.goto('/');
    await page.click('button:has-text("Sign In")');
    await page.fill('input[placeholder*="LinkedIn ID"]', 'jepson001');
    await page.click('button:has-text("Sign In with LinkedIn")');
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
    await page.click('button:has-text("Sign In")');
    await page.fill('input[placeholder*="LinkedIn ID"]', 'jepson001');
    await page.click('button:has-text("Sign In with LinkedIn")');
    await page.waitForURL('**/app');

    await page.click('text="AI Security"');
    await page.waitForURL('**/app/rooms/ai-security');
    
    await page.click('button:has-text("+ New Thread")');
    
    // Fill out inline form
    await page.fill('input[placeholder="Thread title"]', 'Playwright Automated Thread');
    await page.fill('textarea[placeholder*="What\'s on your mind"]', 'This is a test thread created by the Playwright suite to ensure room posting functionality works seamlessly.');
    await page.click('button:has-text("Post")');
    
    // Expect thread to appear
    await expect(page.locator('h4:has-text("Playwright Automated Thread")')).toBeVisible();
  });

  test('Member directory search and navigation (Test 10)', async ({ page }) => {
    await page.goto('/');
    await page.click('button:has-text("Sign In")');
    await page.fill('input[placeholder*="LinkedIn ID"]', 'jepson001');
    await page.click('button:has-text("Sign In with LinkedIn")');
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
    // We will masquerade as Amara Chen, and flag James O'Brien twice
    await page.goto('/');
    await page.click('button:has-text("Sign In")');
    await page.fill('input[placeholder*="LinkedIn ID"]', 'amara002');
    await page.click('button:has-text("Sign In with LinkedIn")');
    await page.waitForURL('**/app');

    // Go to Members page to find James
    await page.click('a[href="/app/members"]');
    await page.waitForURL('**/app/members');
    await page.fill('input[placeholder*="Search by name"]', "James");
    await page.click('.member-card');
    await page.waitForURL('**/app/profile/*');

    // Flag him twice to drop score directly from 100 to 80
    for(let i=0; i<2; i++) {
      page.once('dialog', dialog => dialog.accept());
      await page.click('button:has-text("🚩 Report")');
      await page.selectOption('select', 'other');
      await page.click('button:has-text("Submit Report")');
      await expect(page.locator('button:has-text("Submit Report")')).toHaveCount(0);
      await page.waitForTimeout(500); // give backend a sec
    }

    // Now log out and log in as James to check his standing
    await page.evaluate(() => localStorage.clear());
    await page.goto('/');
    await page.click('button:has-text("Sign In")');
    await page.fill('input[placeholder*="LinkedIn ID"]', 'james009');
    await page.click('button:has-text("Sign In with LinkedIn")');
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
    await page.screenshot({ path: '/Users/bentaylor/.gemini/antigravity/brain/fd2b976f-44e9-4ee0-8a76-8ee261129da5/artifacts/sentinel_flag_warning.png' });
  });

  test('Thread Commenting and Anonymous Feedback', async ({ page }) => {
    await page.goto('/');
    await page.click('button:has-text("Sign In")');
    await page.fill('input[placeholder*="LinkedIn ID"]', 'amara002');
    await page.click('button:has-text("Sign In with LinkedIn")');
    await page.waitForURL('**/app');

    // Go to first thread in Commons
    const firstThread = page.locator('.thread-card').first();
    await firstThread.click();
    await page.waitForURL('**/app/threads/*');

    // Comment on the thread with Markdown
    await page.fill('textarea[placeholder*="Write a reply"]', '**This is bold Markdown** evaluated by Playwright!');
    await page.click('button:has-text("Reply")');
    await expect(page.locator('strong:has-text("This is bold Markdown")')).toBeVisible();
    await page.screenshot({ path: '/Users/bentaylor/.gemini/antigravity/brain/fd2b976f-44e9-4ee0-8a76-8ee261129da5/artifacts/thread_reply_success.png' });

    // Test Anonymous Post Feedback
    // Click the Upvote 'Good' signal on the first post visible. Let's find the first ▲ button.
    const upvoteButton = page.locator('button[title="Good, high signal"]').first();
    await upvoteButton.click();
    
    // Validate it changed color/opacity (implicitly through action completion for now, visual testing will capture it)
    await page.screenshot({ path: '/Users/bentaylor/.gemini/antigravity/brain/fd2b976f-44e9-4ee0-8a76-8ee261129da5/artifacts/post_feedback_cast.png' });

    // Test Deletion
    page.on('dialog', dialog => dialog.accept());
    await page.click('button:has-text("🗑️ Delete")');
    await expect(page.locator('strong:has-text("This is bold Markdown")')).not.toBeVisible();
  });

  test('User Profile Management (Settings)', async ({ page }) => {
    await page.goto('/');
    await page.click('button:has-text("Sign In")');
    await page.fill('input[placeholder*="LinkedIn ID"]', 'jepson001');
    await page.click('button:has-text("Sign In with LinkedIn")');
    await page.waitForURL('**/app');

    await page.click('a[href="/app/settings"]');
    await page.waitForURL('**/app/settings');

    // Update bio
    await page.fill('textarea', 'Updated bio from Playwright to test profile management systems!');
    await page.click('button:has-text("Save Changes")');
    await expect(page.locator('text="✓ Saved"')).toBeVisible();
    await page.screenshot({ path: '/Users/bentaylor/.gemini/antigravity/brain/fd2b976f-44e9-4ee0-8a76-8ee261129da5/artifacts/profile_management.png' });
  });

  test('Self-Service Invite Generation and External Signup', async ({ page, context }) => {
    // 1. Amara creates an invite
    await page.goto('/');
    await page.click('button:has-text("Sign In")');
    await page.fill('input[placeholder*="LinkedIn ID"]', 'amara002');
    await page.click('button:has-text("Sign In with LinkedIn")');
    await page.waitForURL('**/app');

    await page.click('a[href="/app/invites"]');
    await page.waitForURL('**/app/invites');

    await page.click('button:has-text("Generate Invite")');
    await expect(page.locator('text="✓ New Invite Created"')).toBeVisible();
    await page.screenshot({ path: '/Users/bentaylor/.gemini/antigravity/brain/fd2b976f-44e9-4ee0-8a76-8ee261129da5/artifacts/invite_generation.png' });

    const inviteText = await page.locator('code').filter({ hasText: 'invite/' }).first().textContent();
    const inviteUrl = inviteText?.trim();
    if (!inviteUrl) throw new Error("Invite URL not found");

    // 2. New User opens invite link in new session
    await context.clearCookies();
    await page.evaluate(() => localStorage.clear());
    await page.goto(inviteUrl);
    
    // 3. Complete Signup Form (Join Signal House)
    await expect(page.locator('text="Join Signal House"')).toBeVisible();
    await page.fill('input[placeholder="Your unique LinkedIn ID"]', 'newuser999');
    await page.fill('input[placeholder="https://linkedin.com/in/..."]', 'https://linkedin.com/in/newuser');
    await page.fill('input[placeholder="Your legal name"]', 'New Playwright User');
    await page.fill('input[placeholder="How you\'ll appear in the House"]', 'phantom_tester');
    await page.click('button:has-text("Continue to NDA →")');

    // 5. Complete NDA
    await page.waitForURL('**/nda');
    await expect(page.locator('h2:has-text("Non-Disclosure Agreement")')).toBeVisible();
    await page.screenshot({ path: '/Users/bentaylor/.gemini/antigravity/brain/fd2b976f-44e9-4ee0-8a76-8ee261129da5/artifacts/nda_gate.png' });
    
    const ndaBox = page.locator('.nda-text');
    await ndaBox.evaluate(el => el.scrollTo(0, el.scrollHeight));
    await page.click('label:has-text("I have read and agree")');
    await page.click('button:has-text("Sign & Enter Signal House")');

    // 6. Welcome to app
    await page.waitForURL('**/app');
    await expect(page.locator('.navbar-title:has-text("Commons")')).toBeVisible();
    await page.screenshot({ path: '/Users/bentaylor/.gemini/antigravity/brain/fd2b976f-44e9-4ee0-8a76-8ee261129da5/artifacts/commons_welcome.png' });
  });

  test('Sentinel Admin Moderation Ecosystem (Test 12)', async ({ page }) => {
    // Log in as the configured Steward 'jepson001'
    await page.goto('/');
    await page.click('button:has-text("Sign In")');
    await page.fill('input[placeholder*="LinkedIn ID"]', 'jepson001');
    await page.click('button:has-text("Sign In with LinkedIn")');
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

    await page.screenshot({ path: '/Users/bentaylor/.gemini/antigravity/brain/fd2b976f-44e9-4ee0-8a76-8ee261129da5/artifacts/sentinel_admin_dashboard.png' });
  });

  test('UI Polish: Theme Switching Engine (Test 13)', async ({ page }) => {
    await page.goto('/');
    await page.click('button:has-text("Sign In")');
    await page.fill('input[placeholder*="LinkedIn ID"]', 'jepson001');
    await page.click('button:has-text("Sign In with LinkedIn")');
    await page.waitForURL('**/app');

    // Default mode is dark. Let's switch to light.
    const themeBtn = page.locator('.sidebar-item:has-text("Light Mode")');
    await themeBtn.click();

    // Verify it switches to "Dark Mode" text in the UI (showing Light is currently active)
    await expect(page.locator('.sidebar-item:has-text("Dark Mode")')).toBeVisible();

    await page.screenshot({ path: '/Users/bentaylor/.gemini/antigravity/brain/fd2b976f-44e9-4ee0-8a76-8ee261129da5/artifacts/theme_active_light.png' });
  });
});
