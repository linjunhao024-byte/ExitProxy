# GateDock

[简体中文](README.md) · **English**

GateDock is a local-first desktop control console for proxy nodes, subscriptions and runtime health on Windows, built with **Tauri 2 + Rust + React + TypeScript + Vite**. It reads v2rayN 7.x local data as an optional compatibility mode and provides a standalone-core mode for sing-box / Mihomo / Xray with import, takeover and rollback.

Current version: **v0.13.4**

> **Unofficial / no affiliation notice**
> GateDock is an independent open-source project and is **not affiliated with, endorsed by, sponsored by or partnered with** the v2rayN, sing-box, Mihomo, Xray or Wintun / WireGuard projects, their maintainers or companies. Third-party names in the project name, UI and documentation are used only to describe compatibility targets, protocols, data formats or bundled-component origins; all trademarks and copyrights belong to their respective owners.
> The source repository does not contain third-party binaries. GitHub Releases additionally provide a **full** package for out-of-the-box use that only redistributes unmodified official sing-box and `wintun.dll` together with their licenses, third-party notices, source-availability note and SBOM. The **lite** exe does not bundle cores; obtain them through the core manager from official channels / offline zip import or build from source. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and [docs/V2RAYN-INTEGRATION.md](docs/V2RAYN-INTEGRATION.md).

## Highlights

- **Main mode compatible with v2rayN data**: reads `guiConfigs/guiNDB.db` and `guiNConfig.json` in read-only-first mode and shows nodes, active node, proxy ports, TUN, system proxy and routing state. Every write (switch node, edit/move/toggle/delete routing rule) is backed up first and unknown advanced fields are preserved.
- **Standalone-core mode**: drives sing-box (primary), Mihomo / Clash Meta (Clash fusion) and Xray (adapter); supports VLESS / VMess / Trojan / Shadowsocks / Hysteria2 / TUIC v5 / AnyTLS, policy groups, rule providers, subscription import, formal takeover and one-click rollback.
- **Independent core manager**: releases a **full** package plus a **lite** package. The full zip bundles a fixed sing-box version (with `libcronet.dll`) and official `wintun.dll`; on first launch GateDock provisions the bundled core automatically, so no prior download is required. The lite single exe can download / offline-import sing-box, Xray-core and Mihomo. Includes **Check for core updates**: queries the latest stable upstream GitHub Releases, compares against installed / manifest versions, shows release notes and source, prefers GitHub's official SHA-256 asset digest for verification, explicitly asks for confirmation when no trusted digest exists, and backs up the previous core for rollback.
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
- **Official core sources and update checks**: `src-tauri/runtime-sources.json` contains official sing-box / Xray-core / Mihomo release URLs, pinned versions, Windows asset templates and SHA-256 values. `standalone_install_runtime_source` prefers the full package's bundled core; the lite package downloads via `curl.exe`, verifies byte-for-byte SHA-256, extracts with `tar.exe`, atomically swaps into `cores/<core>` with up to three automatic backups; `standalone_rollback_runtime_source` rolls back. Failed verification discards the download without touching the current core. A mirror prefix (`https://mirror.example/`) or template (`https://mirror.example/?url={url}`) is supported, as is offline `.zip` import. `standalone_check_runtime_updates` queries upstream GitHub `releases/latest` and caches results (6 hours on success / 5 minutes on errors, force refresh available). `standalone_install_latest_runtime_source` re-checks the upstream asset and digest before installing; if no trusted SHA-256 digest exists it requires explicit confirmation (`acceptUnverified=true`), records the install as "unverified against official digest", and still backs up the old core for rollback.
- **Full-package auto-provisioning**: `standalone_root` calls `ensure_bundled_cores`: if a bundled `cores/sing-box/sing-box.exe` sits next to the executable and the data directory has no core yet, the bundled sing-box is copied atomically into the independent data directory and recorded as verified; bundled `wintun.dll` is copied to the data root, `cores/sing-box/` and `cores/xray/`. Existing user-installed cores are never silently overwritten. `scripts/release-windows.ps1` and the GitHub Release workflow produce both `GateDock-v<version>-windows-x64.exe` (lite) and `GateDock-v<version>-windows-x64-full.zip` (full: `GateDock.exe`, `cores/sing-box/`, `wintun.dll`, `licenses/`, `BUNDLED_RUNTIME.json`, `sbom.cdx.json`).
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
- **Release integrity**: CI runs type checks, unit tests, design checks, build checks and Rust tests; releases publish both the lite exe and full zip with a `SHA256SUMS.txt` covering both and an `sbom.cdx.json` that includes bundled components, optional Authenticode signing, build provenance and SBOM attestations, and `scripts/verify-release.ps1` verifies checksums, signature status and `gh attestation verify` (the full zip is verified by checksum + attestation; extract and verify the inner exe separately).

## Full vs. lite packages (since v0.13.0)

| Artifact | Contents | Intended use |
| --- | --- | --- |
| `GateDock-v<version>-windows-x64-full.zip` | `GateDock.exe`, `cores/sing-box/sing-box.exe` (plus `libcronet.dll` and upstream LICENSE), `wintun.dll`, `licenses/` (GateDock license, third-party notices, sing-box / Wintun licenses, source availability note), `BUNDLED_RUNTIME.json`, `sbom.cdx.json` | Out-of-the-box use: extract and run; bundled sing-box and wintun are provisioned on first launch without downloading |
| `GateDock-v<version>-windows-x64.exe` | Single GateDock executable without cores or Wintun | Users with their own core directory who want to pick sing-box / Mihomo / Xray versions, or main-mode-only compatibility |

The full package never modifies third-party binaries: sing-box and Wintun are verified against upstream archive SHA-256 values and packed unchanged, with licenses and source links included; `BUNDLED_RUNTIME.json` records the bundled versions and hashes. Existing user-installed cores are not overwritten by the bundled copy. The UI marks bundled-capable sources with "bundled in full package" and offers enable/reinstall-from-bundled actions. The lite package can still install cores through the manager, mirror, offline import or update check.

### Core update checking and verification rules

1. **Check for core updates** queries `SagerNet/sing-box`, `XTLS/Xray-core` and `MetaCubeX/mihomo` latest stable GitHub Releases (`releases/latest`); results are cached for 6 hours (5 minutes for failures) and can be force-refreshed.
2. Versions are compared with the installed core (or the manifest version when not installed), showing the latest upstream version, publish time, release notes and Release source link.
3. Before installing, the updater re-queries the upstream asset and prefers the official GitHub Release asset `sha256` digest (`github-release-digest`). If no trusted digest exists, the UI and confirmation dialog explicitly say the archive cannot be verified; the backend accepts `acceptUnverified=true` only after confirmation and records the install as "unverified against official digest".
4. Regardless of verification result, the old core first enters a backup stack of up to three copies for rollback; installation stages into a temporary directory then atomically swaps, never hot-swapping a running core.

## Unsigned releases, verification and SmartScreen

- **Current public releases are unsigned builds**: without a commercial code-signing certificate, `release.yml` still produces a Windows x64 executable without an Authenticode signature. SmartScreen may show "Windows protected your PC" or "Unknown publisher" — common for unsigned / new publishers and **not** an indication of malware. Download from this repository's GitHub Releases and verify the checksum before running.
- **Verify yourself**:
  ```powershell
  certutil -hashfile .\GateDock-v0.13.4-windows-x64.exe SHA256
  certutil -hashfile .\GateDock-v0.13.4-windows-x64-full.zip SHA256
  # compare with release/SHA256SUMS.txt or SHA256SUMS.txt attached to the Release
  pwsh -File scripts/verify-release.ps1 -AssetPath .\GateDock-v0.13.4-windows-x64.exe
  pwsh -File scripts/verify-release.ps1 -AssetPath .\GateDock-v0.13.4-windows-x64-full.zip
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
pwsh -File scripts/benchmark-runtime.ps1 -ExePath .\src-tauri\target\release\gatedock.exe -SettleSeconds 10 -IdleSeconds 15

# Generate CycloneDX SBOM
python scripts/generate-sbom.py --output release/sbom.cdx.json

# Local one-shot release (frontend build, Rust tests, release build, checksums)
pwsh -File scripts/release-windows.ps1
```

- Build artifact: `src-tauri/target/release/gatedock.exe`; the release script copies it to `release/GateDock-v<version>-windows-x64.exe` (lite), builds `release/GateDock-v<version>-windows-x64-full.zip` (full) via `scripts/build-full-package.ps1`, and writes SHA-256 entries for both to `release/SHA256SUMS.txt`.
- The full-package builder verifies and caches the official sing-box and Wintun archives (SHA-256 from `src-tauri/runtime-sources.json` and `scripts/bundled-runtime.json`) and packs licenses, notices, source note and SBOM; local cache is `release/.cache/` (gitignored).
- For low-memory environments set `CARGO_BUILD_JOBS=1`.
- **Test reproducibility**: `scripts/make-v2rayn-fixture.py` uses only the standard library to generate a minimal `guiConfigs/guiNDB.db`, `guiNConfig.json` and log fixture, with no real v2rayN installation. Setting `GATEDOCK_TEST_V2RAYN_DIR` stops related integration tests from skipping. Real-kernel checks (sing-box / Xray / Mihomo) skip automatically when the fixture lacks the corresponding exe. Toolchain versions are locked by `.nvmrc` and `rust-toolchain.toml`, and CI/release workflows use the same versions.

## FAQ

**Is GateDock an official v2rayN client or a fork?**
No. It is an independent project with an optional compatibility mode that reads v2rayN 7.x local data. It does not bundle v2rayN and is not affiliated with or endorsed by the v2rayN project. See the notice at the top.

**Do I have to install v2rayN?**
No. Standalone-core mode manages sing-box / Mihomo / Xray directly. The full package already bundles sing-box and `wintun.dll` and works right after extraction; the lite package can download verified official cores, import a zip offline or check for updates. Main mode is only for users who already run v2rayN 7.x on Windows.

**Should I choose the full or lite package?**
Choose `-full.zip` for out-of-the-box use; choose the single exe if you already keep your own cores, want Mihomo / Xray, or only use main-mode compatibility. Both share the same data directory and settings, and you can switch cores or roll back later in the core manager.

**Why does Windows SmartScreen warn me?**
Public builds are currently unsigned. Verify the SHA-256 checksum and the GitHub attestation using `scripts/verify-release.ps1` before running; see the section above.

**Does GateDock collect telemetry or upload my subscriptions/nodes?**
No. There is no account, telemetry or cloud dependency. Diagnostics are redacted and only exported when you ask. History and health guard are off by default.

**Why do macOS / Linux builds not have all features yet?**
The `platform` abstraction layer and macOS CI compile check remain in v0.13.4, but TUN, system proxy, formal takeover, autostart and packaging/signing/notarization are Windows-first today. Track progress in [docs/CROSS-PLATFORM.md](docs/CROSS-PLATFORM.md).

**Why is the `wintun.dll` license shown in the standalone settings?**
TUN on Windows uses Wintun, distributed under the **Wintun Prebuilt Binaries License** (redistribution alongside software that uses it only via its public API is permitted, while reverse engineering, modification and standalone redistribution are restricted). The full package bundles only the unmodified official `wintun.dll` with the full license text; the lite package does not bundle it. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

**How do I report a vulnerability?**
Use GitHub private vulnerability reporting as described in [SECURITY.md](SECURITY.md); do not open a public issue with exploit details.

## Notes on integrating v2rayN

The recommendation remains **not to embed the full v2rayN**, keeping "optional external dependency + read-only data compatibility + standalone-core runtime":

1. Main mode keeps v2rayN 7.x data-directory compatibility; v2rayN stays an optional external companion.
2. Standalone mode progressively manages sing-box / Mihomo / Xray binaries and verification itself, reducing reliance on copying from a v2rayN install directory.
3. Do not bundle v2rayN (C# / .NET desktop app, GPL-3.0) as a library or built-in component — it would add license distribution obligations, version coupling, size/attack surface and update responsibility.

See [docs/V2RAYN-INTEGRATION.md](docs/V2RAYN-INTEGRATION.md) for the full comparison, licenses and engineering trade-offs.

## Cross-platform possibility

v0.13.4 is still Windows-first, but the React + Tauri 2 frontend and most Rust logic are reusable. macOS can use a Tauri 2 desktop build plus the platform layer (CI now runs `cargo check` on macOS); Android requires a separate VPN Service and mobile core strategy and cannot reuse the desktop model directly. The full-package approach can be reused for future macOS / Android distributions (with platform-specific sing-box builds and TUN components), but each platform still needs its own TUN, system-proxy, signing/notarization and packaging/store flow. See [docs/CROSS-PLATFORM.md](docs/CROSS-PLATFORM.md).

## Contributing and license

- Issues and Pull Requests are welcome; read [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md) first.
- Released under **GNU General Public License v3.0 only (GPL-3.0-only)**; full terms in [LICENSE](LICENSE). Copyright (C) 2026 GateDock contributors.
- Third-party components, upstream projects and licenses are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).