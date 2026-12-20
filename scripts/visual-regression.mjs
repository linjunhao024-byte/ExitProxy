#!/usr/bin/env node
/**
 * ExitProxy visual regression (v0.11.0)
 *
 * Uses the existing browser preview mock (`?preview=1&nodes=260`) and
 * Playwright Core (no bundled browser) to capture deterministic screenshots
 * for 500px / 320px viewports in light and dark themes:
 *   - overview first screen
 *   - compact node table with two selected rows (sticky toolbar + bulk bar)
 *   - node detail drawer (light themes)
 *
 * Usage:
 *   npm run preview -- --host 127.0.0.1 --port 4173   # in another terminal
 *   npm run test:visual                                # compare with baselines
 *   npm run test:visual -- --update                    # refresh baselines
 *
 * Browser requirement (once):
 *   npx playwright-core install chromium-headless-shell
 *   (or point EXITPROXY_CHROME to an existing Chromium/Chrome executable)
 */

import { chromium } from "playwright-core";
import zlib from "node:zlib";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const projectRoot = path.resolve(__dirname, "..");
const baselineDir = path.join(projectRoot, "tests", "visual", "baseline");
const artifactDir = path.join(projectRoot, "tests", "visual", "artifacts");
const reportPath = path.join(projectRoot, "tests", "visual", "report.json");

const args = process.argv.slice(2);
const update = args.includes("--update");
const baseUrlArg = args.find((a) => a.startsWith("--base-url="));
const baseUrl = (baseUrlArg ? baseUrlArg.slice("--base-url=".length) : process.env.EXITPROXY_PREVIEW_URL || process.env.V2UI_PREVIEW_URL || "http://127.0.0.1:4173").replace(/\/$/, "");
const fixedTime = new Date("2026-12-19T10:00:00+08:00");
const CHANNEL_TOLERANCE = 16;
const ALLOWED_RATIO = 0.0015;

const scenarios = [];
for (const [width, height] of [[500, 766], [320, 568]]) {
  for (const theme of ["light", "dark"]) {
    scenarios.push({ name: `${width}-${theme}-top`, width, height, theme, kind: "top" });
    scenarios.push({ name: `${width}-${theme}-compact`, width, height, theme, kind: "compact" });
  }
  scenarios.push({ name: `${width}-light-detail`, width, height, theme: "light", kind: "detail" });
}

function ensureDirs() {
  fs.mkdirSync(baselineDir, { recursive: true });
  fs.mkdirSync(artifactDir, { recursive: true });
}

async function checkServer() {
  try {
    const res = await fetch(baseUrl + "/", { signal: AbortSignal.timeout(4000) });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
  } catch (error) {
    throw new Error(`Preview server is not reachable at ${baseUrl}. Start it with: npm run preview -- --host 127.0.0.1 --port 4173 (${error.message})`);
  }
}

async function preparePage(browser, scenario) {
  const context = await browser.newContext({
    viewport: { width: scenario.width, height: scenario.height },
    deviceScaleFactor: 1,
    colorScheme: scenario.theme,
    reducedMotion: "reduce",
  });
  const page = await context.newPage();
  await page.clock.setFixedTime(fixedTime);
  const url = `${baseUrl}/?preview=1&theme=${scenario.theme}&nodes=260`;
  await page.goto(url, { waitUntil: "networkidle" });
  await page.waitForSelector(".hero-card");
  await page.waitForTimeout(400);
  return { context, page };
}

async function captureScenario(browser, scenario) {
  const { context, page } = await preparePage(browser, scenario);
  try {
    if (scenario.kind === "top") {
      await page.evaluate(() => window.scrollTo(0, 0));
      await page.waitForTimeout(150);
    } else if (scenario.kind === "compact") {
      await page.locator(".view-density-switch button", { hasText: "紧凑" }).click();
      await page.waitForTimeout(250);
      await page.locator(".node-select-check").nth(0).check();
      await page.locator(".node-select-check").nth(1).check();
      await page.waitForTimeout(250);
      await page.evaluate(() => {
        const el = document.getElementById("nodes-section");
        window.scrollTo(0, el.getBoundingClientRect().top + window.scrollY - 90);
      });
      await page.waitForTimeout(300);
    } else if (scenario.kind === "detail") {
      await page.locator(".view-density-switch button", { hasText: "紧凑" }).click();
      await page.waitForTimeout(250);
      await page.locator(".node-table-name").first().click();
      await page.waitForSelector(".detail-drawer");
      await page.waitForTimeout(350);
    }
    const buffer = await page.screenshot({ type: "png", fullPage: false, animations: "disabled" });
    return buffer;
  } finally {
    await context.close();
  }
}

/* ── Minimal PNG decode / encode / pixel diff (no extra dependencies) ────── */

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n += 1) {
    let c = n;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i += 1) c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function paeth(a, b, c) {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  if (pa <= pb && pa <= pc) return a;
  if (pb <= pc) return b;
  return c;
}

function decodePng(buffer) {
  const sig = "89504e470d0a1a0a";
  if (buffer.subarray(0, 8).toString("hex") !== sig) throw new Error("Not a PNG file");
  let pos = 8;
  let width = 0;
  let height = 0;
  let bitDepth = 0;
  let colorType = 0;
  let interlace = 0;
  const idat = [];
  while (pos < buffer.length) {
    const length = buffer.readUInt32BE(pos);
    const type = buffer.toString("ascii", pos + 4, pos + 8);
    const dataStart = pos + 8;
    const data = buffer.subarray(dataStart, dataStart + length);
    if (type === "IHDR") {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      bitDepth = data[8];
      colorType = data[9];
      interlace = data[12];
    } else if (type === "IDAT") {
      idat.push(Buffer.from(data));
    } else if (type === "IEND") {
      break;
    }
    pos = dataStart + length + 4;
  }
  if (bitDepth !== 8 || interlace !== 0 || (colorType !== 2 && colorType !== 6)) {
    throw new Error(`Unsupported PNG format: bitDepth=${bitDepth} colorType=${colorType} interlace=${interlace}`);
  }
  const channels = colorType === 6 ? 4 : 3;
  const stride = width * channels;
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const rgba = Buffer.alloc(width * height * 4);
  let prev = Buffer.alloc(stride);
  let offset = 0;
  for (let y = 0; y < height; y += 1) {
    const filter = raw[offset];
    offset += 1;
    const line = Buffer.from(raw.subarray(offset, offset + stride));
    offset += stride;
    for (let i = 0; i < stride; i += 1) {
      const a = i >= channels ? line[i - channels] : 0;
      const b = prev[i];
      const c = i >= channels ? prev[i - channels] : 0;
      let value = line[i];
      if (filter === 1) value = (value + a) & 0xff;
      else if (filter === 2) value = (value + b) & 0xff;
      else if (filter === 3) value = (value + ((a + b) >> 1)) & 0xff;
      else if (filter === 4) value = (value + paeth(a, b, c)) & 0xff;
      line[i] = value;
    }
    for (let x = 0; x < width; x += 1) {
      const src = x * channels;
      const dst = (y * width + x) * 4;
      rgba[dst] = line[src];
      rgba[dst + 1] = line[src + 1];
      rgba[dst + 2] = line[src + 2];
      rgba[dst + 3] = channels === 4 ? line[src + 3] : 255;
    }
    prev = line;
  }
  return { width, height, data: rgba };
}

function encodePng(width, height, rgba) {
  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y += 1) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const chunk = (type, data) => {
    const out = Buffer.alloc(12 + data.length);
    out.writeUInt32BE(data.length, 0);
    out.write(type, 4, "ascii");
    data.copy(out, 8);
    out.writeUInt32BE(crc32(out.subarray(4, 8 + data.length)), 8 + data.length);
    return out;
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;
  return Buffer.concat([
    Buffer.from("89504e470d0a1a0a", "hex"),
    chunk("IHDR", ihdr),
    chunk("IDAT", zlib.deflateSync(raw, { level: 6 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function diffPng(baselineBuf, actualBuf) {
  const a = decodePng(baselineBuf);
  const b = decodePng(actualBuf);
  if (a.width !== b.width || a.height !== b.height) {
    return { width: b.width, height: b.height, mismatch: b.width * b.height, total: b.width * b.height, ratio: 1, diff: encodePng(b.width, b.height, b.data), dimensionMismatch: true, baselineSize: `${a.width}x${a.height}`, actualSize: `${b.width}x${b.height}` };
  }
  const diff = Buffer.alloc(a.data.length);
  let mismatch = 0;
  for (let i = 0; i < a.data.length; i += 4) {
    let delta = 0;
    for (let c = 0; c < 3; c += 1) delta = Math.max(delta, Math.abs(a.data[i + c] - b.data[i + c]));
    if (delta > CHANNEL_TOLERANCE) {
      mismatch += 1;
      diff[i] = 255;
      diff[i + 1] = 48;
      diff[i + 2] = 48;
      diff[i + 3] = 255;
    } else {
      const lum = Math.round((0.3 * b.data[i] + 0.59 * b.data[i + 1] + 0.11 * b.data[i + 2]) * 0.45 + 110);
      diff[i] = lum;
      diff[i + 1] = lum;
      diff[i + 2] = lum;
      diff[i + 3] = 255;
    }
  }
  const total = a.width * a.height;
  return { width: a.width, height: a.height, mismatch, total, ratio: mismatch / total, diff: encodePng(a.width, a.height, diff), dimensionMismatch: false };
}

/* ── Main ────────────────────────────────────────────────────────────────── */

async function main() {
  ensureDirs();
  await checkServer();
  const launchOptions = { headless: true };
  const chromePath = process.env.EXITPROXY_CHROME || process.env.V2UI_CHROME;
  if (chromePath) launchOptions.executablePath = chromePath;
  let browser;
  try {
    browser = await chromium.launch(launchOptions);
  } catch (error) {
    throw new Error(`Unable to launch headless Chromium via Playwright Core. Run "npx playwright-core install chromium-headless-shell" or set EXITPROXY_CHROME (${error.message.split("\n")[0]})`);
  }

  const results = [];
  try {
    for (const scenario of scenarios) {
      const actual = await captureScenario(browser, scenario);
      const baselinePath = path.join(baselineDir, `${scenario.name}.png`);
      const entry = { name: scenario.name, width: scenario.width, height: scenario.height, theme: scenario.theme, kind: scenario.kind };
      if (update) {
        fs.writeFileSync(baselinePath, actual);
        results.push({ ...entry, status: "updated", ratio: 0, mismatch: 0 });
        console.log(`updated  ${scenario.name} (${actual.length} bytes)`);
        continue;
      }
      if (!fs.existsSync(baselinePath)) {
        const artifactPath = path.join(artifactDir, `${scenario.name}.actual.png`);
        fs.writeFileSync(artifactPath, actual);
        results.push({ ...entry, status: "missing-baseline", ratio: 1, mismatch: -1 });
        console.log(`missing  ${scenario.name} -> run "npm run test:visual -- --update" to create baselines`);
        continue;
      }
      const baseline = fs.readFileSync(baselinePath);
      const diff = diffPng(baseline, actual);
      const pass = !diff.dimensionMismatch && diff.ratio <= ALLOWED_RATIO;
      if (!pass) {
        fs.writeFileSync(path.join(artifactDir, `${scenario.name}.actual.png`), actual);
        fs.writeFileSync(path.join(artifactDir, `${scenario.name}.diff.png`), diff.diff);
      }
      results.push({ ...entry, status: pass ? "pass" : "fail", ratio: Number(diff.ratio.toFixed(6)), mismatch: diff.mismatch, total: diff.total, dimensionMismatch: diff.dimensionMismatch || undefined });
      console.log(`${pass ? "pass" : "FAIL"}     ${scenario.name} mismatch=${diff.mismatch}/${diff.total} (${(diff.ratio * 100).toFixed(3)}%)`);
    }
  } finally {
    await browser.close();
  }

  const failed = results.filter((r) => r.status === "fail" || r.status === "missing-baseline");
  const report = {
    version: "0.11.0",
    mode: update ? "update" : "compare",
    baseUrl,
    viewport: { 500: "500x766", 320: "320x568" },
    channelTolerance: CHANNEL_TOLERANCE,
    allowedRatio: ALLOWED_RATIO,
    pass: failed.length === 0,
    total: results.length,
    passed: results.filter((r) => r.status === "pass" || r.status === "updated").length,
    failed: failed.map((r) => r.name),
    results,
  };
  fs.writeFileSync(reportPath, JSON.stringify(report, null, 2));
  console.log(`\nvisual regression ${report.pass ? "PASS" : "FAIL"}: ${report.passed}/${report.total} (${update ? "baseline updated" : "compared"})`);
  if (!report.pass) process.exitCode = 1;
}

main().catch((error) => {
  console.error(error.message || error);
  process.exitCode = 1;
});