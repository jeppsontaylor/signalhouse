const { chromium } = require('playwright');

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext();
  const page = await context.newPage();

  page.on('console', msg => console.log('PAGE LOG:', msg.text()));
  page.on('response', response => console.log('RESPONSE:', response.request().method(), response.url(), response.status()));

  await page.goto('http://localhost:5173/');
  await page.click('.btn-ghost:has-text("Sign In")');
  await page.fill('input[placeholder="Username"]', 'jepson001');
  await page.click('.btn-primary:has-text("Sign In")');
  await page.waitForURL('**/app');

  await page.click('text="General"');
  await page.waitForTimeout(2000);
  
  await page.screenshot({ path: 'general_room_debug.png' });
  const content = await page.locator('.page-content').innerHTML();
  console.log("PAGE CONTENT:", content);
  
  await browser.close();
})();
