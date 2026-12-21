# GateDock

[简体中文](README.md) · **English**

GateDock is a local-first desktop control console for proxy nodes, subscriptions and runtime health on Windows, built with **Tauri 2 + Rust + React + TypeScript + Vite**. It reads v2rayN 7.x local data as an optional compatibility mode and provides a standalone-core mode for sing-box / Mihomo / Xray with import, takeover and rollback.

Current version: **v0.12.0**

> **Unofficial / no affiliation notice**
> GateDock is an independent open-source project and is **not affiliated with, endorsed by, sponsored by or partnered with** the v2rayN, sing-box, Mihomo or Xray projects, their maintainers or companies. Third-party names in the project name, UI and documentation are used only to describe compatibility targets, protocols or data formats; all trademarks and copyrights belong to their respective owners.
> Third-party binaries are not distributed with the source code. If you use sing-box / Mihomo / Xray in standalone-core mode, obtain them from official channels and comply with their licenses. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and [docs/V2RAYN-INTEGRATION.md](docs/V2RAYN-INTEGRATION.md).

## Highlights

- **Main mode compatible with v2rayN data**: reads `guiConfigs/guiNDB.db` and `guiNConfig.json` in read-only-first mode and shows nodes, active node, proxy ports, TUN, system proxy and routing state. Every write (switch node, edit/move/toggle/delete routing rule) is backed up first and unknown advanced fields are preserved.
- **Standalone-core mode**: drives sing-box (primary), Mihomo / Clash Meta (Clash fusion) and Xray (adapter); supports VLESS / VMess / Trojan / Shadowsocks / Hysteria2 / TUIC v5 / AnyTLS, policy groups, rule providers, subscription import, formal takeover and one-click rollback.
- **Independent core manager**: verifies official sing-box / Xray-core / Mihomo releases against the bundled SHA-256 manifest, supports mirror-prefix or `{url}` template downloads, offline `.zip` import, atomic install with up to three automatic backups, version switching/rollback, and shows the `wintun.dll` GPL-2.0 notice.
- **Diagnostics and operations**: one-click health check 2.0 (severity grading, P0/P1 action list, redacted diagnostic bundle), routing-hit explanation chain, rule-conflict check, optional health guard (maintenance window / auto fallback / one-click rollback), active connection aggregation and batch actions, unified backup and restore center.
- **Stats and trends**: live dual traffic curves (60s / 5min), lightweight traffic polling, optional local SQLite history (latency, core availability, failure timeline, CSV/JSON export and copyable summary).
- **Desktop experience**: dark / light / system themes; close to tray; `Ctrl+Alt+V` global hotkey; `Ctrl+K` command palette; card and compact node layouts with virtual scrolling; narrow-window layout and keyboard accessibility; one-time first-run onboarding wizard.
- **Security and supply chain**: strict CSP, minimal Tauri permissions (dialog / notification / core only), native Win32 APIs for process/adapter detection, event-driven config watching, merged health inspection, release checksums and optional Authenticode signing, build provenance and SBOM attestations, release verification script, branch/tag protection and Secret Scanning / Push Protection.
- **Cross-platform foundation**: `src-tauri/src/platform.rs` abstracts process, TUN adapter, autostart, system proxy and path-opening behavior; CI builds and checks the frontend and Rust backend on macOS as a compile-safety net. Packaging, signing/notarization and full system proxy/TUN support for macOS are tracked as follow-up work.

## Screenshots

| Main dashboard | Standalone cores | First-run wizard |
| --- | --- | --- |
| ![Main dashboard](docs/assets/screenshot-main.png) | ![Standalone cores](docs/assets/screenshot-standalone.png) | ![First-run wizard](docs/assets/screenshot-onboarding.png) |

A short animated demo is planned for the next release; until then the stills above are generated from the built-in preview mode (`?preview=1`) with sample data.

## Documentation

| Document | Contents |
| --- | --- |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Architecture, modules, data flow, storage layout and cross-platform boundaries |
| [docs/V2RAYN-INTEGRATION.md](docs/V2RAYN-INTEGRATION.md) | Embedding vs. integrating v2rayN: options and recommendation |
| [docs/CROSS-PLATFORM.md](docs/CROSS-PLATFORM.md) | macOS / Android feasibility, blockers and phased roadmap |
| [docs/PERFORMANCE.md](docs/PERFORMANCE.md) | Performance work, benchmark method and measured runtime baseline |
| [docs/RELEASE.md](docs/RELEASE.md) | Local release, CI workflows, checksums, signing, attestations and verification |
| [SECURITY.md](SECURITY.md) | Security policy, threat model, permissions and vulnerability reporting |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Development setup, commit conventions and PR requirements |
| [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) | Third-party components and upstream project licenses |

## Feature overview

### Main mode (v2rayN data compatibility)

- **Node overview**: reads `guiConfigs/guiNDB.db` and `guiNConfig.json`; active-node card, runtime/sync status, stat cards, traffic trend; switch data directory at any time.
- **Node management**: search syntax (`delay<150`, `proto:`, `group:`, `fav:1`, `port:`, `addr:` etc.) and up to 12 saved presets; grouped / flat; card / compact table density; virtual scrolling from 120 nodes; multi-select, batch latency tests (concurrency 1–8, stoppable), batch favorite, node detail drawer (overview / latency / config).
- **URL probing and batch test**: test HTTP status, total time and TTFB of a target URL through the current node; batch across all nodes with progress, stop, sorting and copy.
- **Routing and direct rules**: view enabled rules; add local direct rules; move up/down, enable/disable, edit with diff; route-hit diagnostics (target → matched rule → final egress); duplicate/conflict/reachability checks.
- **Active connections**: read live connections through the Clash API; filter by domain/IP/process/rule/chain; list / by domain / by process / by chain aggregation; top lists; close one or many (with confirmation), batch copy and jump to route diagnostics; pause / resume auto refresh.
- **History (optional)**: disabled by default and creates no database; when enabled writes SQLite locally with 3/7/14/30-day retention, 24h/7d windows, node filter, failure timeline, CSV/JSON export and copyable summary.
- **Health guard (optional, off by default)**: probes the current node periodically, falls back through backup nodes when thresholds are hit; maintenance window, cooldown, event log, tray/frontend notifications and one-click rollback of the last automatic switch; switching is serialized and backed up first.
- **Backup and restore center**: unified view of main-mode and standalone backups, JSON field diff, SQLite table diff and takeover snapshots; saves the current files again before restoring; main-mode restore gracefully closes and restarts v2rayN.
- **Diagnostics and logs**: one-click check, log search/level filter/pause scrolling/open directory; export Markdown / JSON reports to the downloads directory.
- **Tray and shortcuts**: tray menu shows active node and runtime state with health check, restart v2rayN (confirmed), autostart (minimized), refresh; `Ctrl+Alt+V` shows/hides the window; single instance and window position/size memory.

### Standalone-core mode (sing-box × Mihomo × Xray)

- **Isolated runtime**: defaults to `127.0.0.1:20808` (HTTP/SOCKS mixed) and `127.0.0.1:20814` (Clash API); TUN and system proxy stay off and do not touch v2rayN's 10808/10814, TUN or system proxy.
- **Independent storage**: `%APPDATA%\com.gatedock.app\standalone` stores `store.json`, `runtime/` and `rulesets/`; imports nodes, routing, DNS/TUN preferences and subscriptions from v2rayN in read-only mode and copies cores and rule sets into its own directory.
- **Official core sources**: `src-tauri/runtime-sources.json` contains official sing-box / Xray-core / Mihomo release URLs, versions and SHA-256 values. `standalone_install_runtime_source` downloads via `curl.exe`, verifies byte-for-byte SHA-256, extracts with `tar.exe`, atomically swaps into `cores/<core>` with up to three automatic backups; `standalone_rollback_runtime_source` rolls back. A mirror prefix (`https://mirror.example/`) or template (`https://mirror.example/?url={url}`) is supported, as is offline `.zip` import from a local file. The UI shows the `wintun.dll` GPL-2.0 notice and local presence status.
- **Full management**: node CRUD and share-link parsing; Clash YAML / Base64 subscriptions; routing rule CRUD with ordering and toggles; DNS (direct / remote / bootstrap / FakeIP); TUN mode; Mihomo policy groups and `file` / `http` rule providers; batch policy-group latency tests; isolated config validation and live self-test.
- **Formal takeover and rollback**: after validation, backs up the original standalone config and system proxy, gracefully closes v2rayN, switches to 10808/10814 and enables TUN / system proxy; restores automatically on failure; one-click rollback to isolated mode. TUN auto-route excludes `100.64.0.0/10` so Tailscale management traffic is not hijacked.
- **Built-in self-test**: `gatedock.exe --self-test <workdir>` validates Clash config parsing, YAML subscriptions, three-core config checks and Mihomo live API/chain/rule-provider checks; `GATEDOCK_TUN_SMOKE=1` adds a real TUN smoke test (legacy `V2UI_TUN_SMOKE` also accepted).

## First run

On the first Tauri launch, GateDock shows a three-step onboarding wizard:

1. choose main mode (pick a v2rayN 7.x data directory) or standalone-core mode (no v2rayN needed);
2. validate in isolated ports before any formal takeover, or use main mode with automatic backups;
3. local-first, no telemetry, no silent elevation, no process killing; everything can be rolled back.

The wizard can be skipped and is not shown again on that machine. Browser preview mode (`?preview=1`) never shows it.

## Browser preview and visual regression

The frontend includes sample-data preview mode: outside Tauri or with `?preview=1`, sample IPC data is injected and no real v2rayN config is read/written. Supports `?theme=light` / `?theme=dark` and `&nodes=260`.

```powershell
npm run build
npm run preview -- --host 127.0.0.1 --port 4173
# http://127.0.0.1:4173/?preview=1
# http://127.0.0.1:4173/?preview=1&theme=light
# http://127.0.0.1:4173/?preview=1&nodes=260

npm run test:unit                 # Node test runner (frontend pure logic)
npm run test:visual               # pixel comparison against tests/visual/baseline
npm run test:visual -- --update   # rebuild visual baselines
```

Visual regression uses `playwright-core` (no bundled browser); install with `npx playwright-core install chromium-headless-shell` or pass `GATEDOCK_CHROME` (legacy `V2UI_CHROME`). Differing screenshots and diff images go to `tests/visual/artifacts/`, and the report to `tests/visual/report.json` (both ignored by `.gitignore`).

## Data and security

- **Data directory**: since v0.11.1 the app identifier is `com.gatedock.app`, with default config dir `%APPDATA%\com.gatedock.app`. On first launch, if the new dir is missing or empty, legacy settings/history/guard/standalone data are copied from `%APPDATA%\com.exitproxy.app` and then `%APPDATA%\com.v2rayn.webui` (old directories are kept for rollback). `GATEDOCK_CONFIG_DIR` can override the config directory for isolated tests/benchmarks.
- **Backup before write**: every write backs up the target database/config first; main-mode backups are named `*.bak-webui-<timestamp>`; standalone `store.json` writes create timestamped backups; formal takeover saves `takeover-backup.json`.
- **No data leaves the machine**: history and health guard are off by default; when enabled they only write locally and upload nothing. Latency results stay in memory unless history is enabled.
- **No process killing**: restarting v2rayN uses the normal window-close flow (`CloseMainWindow`), times out by cancelling and never force-kills.
- **Autostart**: writes `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\GateDock` as `"<current exe path>" --minimized`; upgrades clean up legacy `ExitProxy` and `V2rayN-WebUI` values. Can be disabled from the top bar or tray menu.
- **Permissions and CSP**: Tauri capabilities grant only `core:default`, `dialog:default`, `notification:default`; unused `fs` / `shell` plugins were removed; production CSP forbids inline scripts and `object-src`; theme boot is externalized to `src/theme-boot.ts`.
- **Release integrity**: CI runs type checks, unit tests, design checks, build checks and Rust tests; releases generate `SHA256SUMS.txt`, optional Authenticode signing, build provenance and SBOM attestations, and `scripts/verify-release.ps1` verifies checksums, signature status and `gh attestation verify`.

## Unsigned releases, verification and SmartScreen

- **Current public releases are unsigned builds**: without a commercial code-signing certificate, `release.yml` still produces a Windows x64 executable without an Authenticode signature. SmartScreen may show "Windows protected your PC" or "Unknown publisher" — common for unsigned / new publishers and **not** an indication of malware. Download from this repository's GitHub Releases and verify the checksum before running.
- **Verify yourself**:
  ```powershell
  certutil -hashfile .\GateDock-v0.12.0-windows-x64.exe SHA256
  # compare with release/SHA256SUMS.txt or SHA256SUMS.txt attached to the Release
  pwsh -File scripts/verify-release.ps1 -ReleaseDir release
  ```
- **Trust source**: only download from this repository's GitHub Releases or build from source; do not use repacked builds from cloud drives, chat groups or third-party mirrors. If the checksum differs, delete the file and report via GitHub Issues.
- **If you continue**: after confirming checksum and source, choose "More info → Run anyway" in SmartScreen; enterprise environments should configure code-signing policy or allow lists.
- **Code signing**: requires a paid certificate and private-key handling; the project does not currently promise signed builds. `release.yml` reserves `WINDOWS_CERT_PFX_BASE64`, `WINDOWS_CERT_PASSWORD` and optional `WINDOWS_TIMESTAMP_URL` repository secrets; once configured it signs and timestamps automatically. See [docs/RELEASE.md](docs/RELEASE.md).
- **SBOM and dependency audit**: CI generates a CycloneDX 1.5 `sbom.cdx.json`, attached to GitHub Releases together with the exe and `SHA256SUMS.txt`; a separate report-only `npm audit` / `cargo audit` job is kept for maintainer review.
- **Repository controls**: `main` requires the `build-and-test` check with PR flow, admins enforced and no force push/deletion; `v*` tags are protected by a ruleset against update/delete/non-fast-forward; Secret Scanning and Push Protection are enabled. Non-provider pattern scanning and validity checks are not available on the current public repository plan and are documented as known limitations.

## Development and build

Requirements: Windows 10/11, Node.js `22.23.2` (see `.nvmrc`), Rust `1.97.1` (see `rust-toolchain.toml`), MSVC build tools; Tauri 2 needs the WebView2 Runtime. Dependencies are locked in `package-lock.json` and `src-tauri/Cargo.lock`; CI uses `npm ci` and `cargo ... --locked`.

```powershell
npm ci
npm run build

# Rust release only (must enable custom-protocol to embed dist frontend)
Set-Location src-tauri
cargo build --release --features tauri/custom-protocol --locked

# Privacy-safe minimal v2rayN fixture (no personal paths/nodes), supports --nodes N
python scripts/make-v2rayn-fixture.py "$env:TEMP\v2rayN-fixture"
$env:GATEDOCK_TEST_V2RAYN_DIR = "$env:TEMP\v2rayN-fixture"

# Rust tests (with fixture, integration cases for routing/health/import actually run)
cargo test --release --features tauri/custom-protocol --locked -- --test-threads=1

# Runtime performance benchmark (260 / 1000 nodes, isolated config dir)
pwsh -File scripts/benchmark-runtime.ps1 -ExePath .\src-tauri\target\release\gatedock.exe

# Generate CycloneDX SBOM
python scripts/generate-sbom.py --output release/sbom.cdx.json

# Local one-shot release (frontend build, Rust tests, release build, checksums)
pwsh -File scripts/release-windows.ps1
```

- Build artifact: `src-tauri/target/release/gatedock.exe`; the release script copies it to `release/GateDock-v<version>-windows-x64.exe` and writes `release/SHA256SUMS.txt`.
- For low-memory environments set `CARGO_BUILD_JOBS=1`.
- **Test reproducibility**: `scripts/make-v2rayn-fixture.py` uses only the standard library to generate a minimal `guiConfigs/guiNDB.db`, `guiNConfig.json` and log fixture, with no real v2rayN installation. Setting `GATEDOCK_TEST_V2RAYN_DIR` stops related integration tests from skipping. Real-kernel checks (sing-box / Xray / Mihomo) skip automatically when the fixture lacks the corresponding exe. Toolchain versions are locked by `.nvmrc` and `rust-toolchain.toml`, and CI/release workflows use the same versions.

## FAQ

**Is GateDock an official v2rayN client or a fork?**
No. It is an independent project with an optional compatibility mode that reads v2rayN 7.x local data. It does not bundle v2rayN and is not affiliated with or endorsed by the v2rayN project. See the notice at the top.

**Do I have to install v2rayN?**
No. Standalone-core mode manages sing-box / Mihomo / Xray directly and can download verified official cores or import a zip offline. Main mode is only for users who already run v2rayN 7.x on Windows.

**Why does Windows SmartScreen warn me?**
Public builds are currently unsigned. Verify the SHA-256 checksum and the GitHub attestation using `scripts/verify-release.ps1` before running; see the section above.

**Does GateDock collect telemetry or upload my subscriptions/nodes?**
No. There is no account, telemetry or cloud dependency. Diagnostics are redacted and only exported when you ask. History and health guard are off by default.

**Why do macOS / Linux builds not have all features yet?**
The `platform` abstraction layer and macOS CI compile check landed in v0.12.0, but TUN, system proxy, formal takeover, autostart and packaging/signing/notarization are Windows-first today. Track progress in [docs/CROSS-PLATFORM.md](docs/CROSS-PLATFORM.md).

**Why is the `wintun.dll` license shown in the standalone settings?**
TUN on Windows uses Wintun, which is distributed under GPL-2.0 with a specific exception for open-source projects. GateDock shows the origin and license notice and never downloads it silently; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

**How do I report a vulnerability?**
Use GitHub private vulnerability reporting as described in [SECURITY.md](SECURITY.md); do not open a public issue with exploit details.

## Notes on integrating v2rayN

The recommendation remains **not to embed the full v2rayN**, keeping "optional external dependency + read-only data compatibility + standalone-core runtime":

1. Main mode keeps v2rayN 7.x data-directory compatibility; v2rayN stays an optional external companion.
2. Standalone mode progressively manages sing-box / Mihomo / Xray binaries and verification itself, reducing reliance on copying from a v2rayN install directory.
3. Do not bundle v2rayN (C# / .NET desktop app, GPL-3.0) as a library or built-in component — it would add license distribution obligations, version coupling, size/attack surface and update responsibility.

See [docs/V2RAYN-INTEGRATION.md](docs/V2RAYN-INTEGRATION.md) for the full comparison, licenses and engineering trade-offs.

## Cross-platform possibility

v0.12.0 is still Windows-first, but the React + Tauri 2 frontend and most Rust logic are reusable. macOS can use a Tauri 2 desktop build plus the platform layer (CI now runs `cargo check` on macOS); Android requires a separate VPN Service and mobile core strategy and cannot reuse the desktop model directly. See [docs/CROSS-PLATFORM.md](docs/CROSS-PLATFORM.md).

## Contributing and license

- Issues and Pull Requests are welcome; read [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md) first.
- Released under **GNU General Public License v3.0 only (GPL-3.0-only)**; full terms in [LICENSE](LICENSE). Copyright (C) 2026 GateDock contributors.
- Third-party components, upstream projects and licenses are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).