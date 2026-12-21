#!/usr/bin/env node
/**
 * Capture README screenshots from the browser preview mock.
 * Usage:
 *   npm run preview -- --host 127.0.0.1 --port 4173
 *   npm run screenshots:readme
 */
import { chromium } from "playwright-core";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, "..");
const outDir = path.join(root, "docs", "assets");
const baseUrl = (process.env.GATEDOCK_PREVIEW_URL || "http://127.0.0.1:4173").replace(/\/$/, "");

fs.mkdirSync(outDir, { recursive: true });

const launchOptions = { headless: true };
const chromePath = process.env.GATEDOCK_CHROME;
if (chromePath) launchOptions.executablePath = chromePath;

const browser = await chromium.launch(launchOptions);
async function shot(name, url, prepare) {
  const context = await browser.newContext({
    viewport: { width: 1280, height: 840 },
    deviceScaleFactor: 1,
    colorScheme: "dark",
    reducedMotion: "reduce",
  });
  const page = await context.newPage();
  await page.goto(`${baseUrl}${url}`, { waitUntil: "networkidle" });
  await page.waitForTimeout(500);
  if (prepare) await prepare(page);
  await page.waitForTimeout(350);
  const file = path.join(outDir, name);
  await page.screenshot({ path: file, type: "png", animations: "disabled" });
  await context.close();
  console.log(`captured ${name} (${fs.statSync(file).size} bytes)`);
}

try {
  await shot("screenshot-main.png", "/?preview=1&theme=dark", async (page) => {
    await page.waitForSelector(".hero-card");
  });
  await shot("screenshot-standalone.png", "/?preview=1&theme=dark", async (page) => {
    await page.locator(".mode-badge").click();
    await page.waitForSelector(".core-tabs");
    await page.getByRole("tab", { name: /设置与内核/ }).click();
    await page.waitForTimeout(300);
    await page.getByText("独立内核来源与版本管理").first().scrollIntoViewIfNeeded();
  });
  await shot("screenshot-onboarding.png", "/?preview=1&theme=dark&onboarding=1", async (page) => {
    await page.waitForSelector("#onboarding-title");
  });
} finally {
  await browser.close();
}