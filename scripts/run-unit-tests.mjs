import { build } from "esbuild";
import { spawnSync } from "node:child_process";
import { mkdirSync, rmSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const outDir = path.join(root, "tests", ".build");
const outFile = path.join(outDir, "frontend.test.mjs");
mkdirSync(outDir, { recursive: true });
try {
  await build({
    entryPoints: [path.join(root, "tests", "frontend.test.ts")],
    bundle: true,
    platform: "node",
    format: "esm",
    target: "node20",
    outfile: outFile,
    logLevel: "warning",
  });
  const result = spawnSync(process.execPath, ["--test", outFile], { stdio: "inherit", cwd: root });
  process.exitCode = result.status ?? 1;
} finally {
  rmSync(outDir, { recursive: true, force: true });
}