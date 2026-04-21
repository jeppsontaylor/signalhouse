import { createServer } from "node:http";
import { access, mkdir, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const root = process.cwd();
const distDir = path.join(root, "dist");
const screensDir = path.join(distDir, "screens");
const deckDir = path.join(distDir, "deck");

const screenTargets = [
  { id: "commons-home", file: "commons-home.png" },
  { id: "lift-flow", file: "lift-flow.png" },
  { id: "canon-page", file: "canon-page.png" },
  { id: "pulse-war-room", file: "pulse-war-room.png" },
  { id: "trust-center", file: "trust-center.png" },
  { id: "ecosystem-view", file: "ecosystem-view.png" }
];

const mimeTypes = new Map([
  [".html", "text/html; charset=utf-8"],
  [".css", "text/css; charset=utf-8"],
  [".js", "text/javascript; charset=utf-8"],
  [".mjs", "text/javascript; charset=utf-8"],
  [".json", "application/json; charset=utf-8"],
  [".svg", "image/svg+xml"],
  [".png", "image/png"],
  [".jpg", "image/jpeg"],
  [".jpeg", "image/jpeg"],
  [".woff2", "font/woff2"]
]);

function startStaticServer(baseDir) {
  const server = createServer(async (req, res) => {
    try {
      const url = new URL(req.url ?? "/", "http://127.0.0.1");
      const pathname = decodeURIComponent(url.pathname === "/" ? "/src/deck/deck.html" : url.pathname);
      const requested = path.normalize(path.join(baseDir, pathname));

      if (!requested.startsWith(baseDir)) {
        res.writeHead(403);
        res.end("Forbidden");
        return;
      }

      const file = await readFile(requested);
      const ext = path.extname(requested);
      res.writeHead(200, { "Content-Type": mimeTypes.get(ext) ?? "application/octet-stream" });
      res.end(file);
    } catch {
      res.writeHead(404);
      res.end("Not found");
    }
  });

  return new Promise((resolve) => {
    server.listen(0, "127.0.0.1", () => {
      const address = server.address();
      resolve({
        server,
        origin: `http://127.0.0.1:${address.port}`
      });
    });
  });
}

async function ensureDir(dir) {
  await mkdir(dir, { recursive: true });
}

async function findChromeExecutable() {
  const candidates = [
    process.env.GOOGLE_CHROME_BIN,
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Google Chrome Canary.app/Contents/MacOS/Google Chrome Canary",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"
  ].filter(Boolean);

  for (const candidate of candidates) {
    try {
      await access(candidate);
      return candidate;
    } catch {
      continue;
    }
  }

  return null;
}

async function ensureFileSize(filePath, minimumBytes) {
  const info = await stat(filePath);
  if (info.size < minimumBytes) {
    throw new Error(`Output ${path.basename(filePath)} is unexpectedly small (${info.size} bytes).`);
  }
}

async function waitForStablePage(page) {
  await page.waitForLoadState("networkidle");
  await page.evaluate(async () => {
    await document.fonts.ready;
  });
  await page.waitForTimeout(750);
}

async function main() {
  await ensureDir(screensDir);
  await ensureDir(deckDir);

  const { server, origin } = await startStaticServer(root);
  const executablePath = await findChromeExecutable();
  const browser = await chromium.launch({
    headless: true,
    executablePath: executablePath ?? undefined
  });

  try {
    const context = await browser.newContext({
      viewport: { width: 1920, height: 1200 },
      deviceScaleFactor: 2,
      colorScheme: "dark"
    });

    const screensPage = await context.newPage();
    await screensPage.goto(`${origin}/src/screens/screens.html`, { waitUntil: "networkidle" });
    await waitForStablePage(screensPage);

    for (const target of screenTargets) {
      const output = path.join(screensDir, target.file);
      const locator = screensPage.locator(`#${target.id}`);
      await locator.scrollIntoViewIfNeeded();
      await locator.screenshot({
        path: output,
        animations: "disabled",
        scale: "device",
        type: "png"
      });
      await ensureFileSize(output, 100000);
    }

    const deckPage = await context.newPage();
    await deckPage.setViewportSize({ width: 1280, height: 720 });
    await deckPage.goto(`${origin}/src/deck/deck.html`, { waitUntil: "networkidle" });
    await waitForStablePage(deckPage);

    const slideCount = await deckPage.locator(".slide").count();
    if (slideCount !== 13) {
      throw new Error(`Expected 13 slides, found ${slideCount}.`);
    }

    const pdfPath = path.join(deckDir, "signal-house-community-deck.pdf");
    await deckPage.pdf({
      path: pdfPath,
      printBackground: true,
      preferCSSPageSize: true
    });
    await ensureFileSize(pdfPath, 250000);

    const manifestPath = path.join(deckDir, "manifest.json");
    await writeFile(
      manifestPath,
      JSON.stringify(
        {
          generatedAt: new Date().toISOString(),
          slideCount,
          pdf: pdfPath,
          screens: screenTargets.map((target) => path.join(screensDir, target.file))
        },
        null,
        2
      )
    );

    console.log(`Rendered ${slideCount} slides to ${pdfPath}`);
    console.log(`Rendered ${screenTargets.length} screen assets to ${screensDir}`);
  } finally {
    await browser.close();
    server.close();
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
