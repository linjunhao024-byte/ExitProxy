# GateDock Architecture

> Applies to v0.14.1. GateDock is an independent project and is not affiliated with v2rayN, sing-box, Mihomo, Xray, or Wintun / WireGuard.

## 1. Product shape

GateDock is a local desktop console made of two cooperating halves:

```
┌────────────────────────────────────────────────────────────┐
│ Frontend (React 18 + TypeScript + Vite + Tailwind)         │
│  App.tsx / StatusBar.tsx / panels / drawers / preview mock │
│  theme-boot.ts (outside-CSP inline-free theme init)        │
└───────────────────────────┬────────────────────────────────┘
                            │ Tauri IPC (invoke / event)
┌───────────────────────────▼────────────────────────────────┐
│ Rust backend (Tauri 2)                                     │
│  main.rs       dashboard, settings, tray, watcher, probe   │
│  main_routing* routing CRUD & hit explanation              │
│  main_backups  unified backup/diff/restore                 │
│  main_history  optional local SQLite history               │
│  main_guard    optional health guard / failover            │
│  main_probe    node delay & URL probe                      │
│  app_update    GitHub Release check & self-update           │
│  standalone/   sing-box / Mihomo / Xray runtime & takeover │
└───────────┬───────────────────────┬────────────────────────┘
            │ read-only / guarded   │ child processes & local HTTP
┌───────────▼────────────┐  ┌───────▼─────────────────────────┐
│ v2rayN 7.x data (main) │  │ Standalone storage & cores      │
│ guiConfigs/guiNDB.db   │  │ %APPDATA%/com.gatedock.app │
│ guiConfigs/guiNConfig  │  │  /standalone/{runtime,rulesets} │
└────────────────────────┘  └─────────────────────────────────┘
```

The application window is a Tauri WebView. Closing the window hides it to the system tray; the Rust process keeps tray, watcher, optional history recorder, optional guard, and optional standalone updater threads alive.

## 2. Modes

### 2.1 Main mode (v2rayN-compatible)

- Reads `guiConfigs/guiNDB.db` through SQLite read-only connections (`SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_NO_MUTEX`) and `guiNConfig.json`.
- Displays active profile, protocol/endpoint, local inbound port, TUN/system-proxy state, route status, logs, and process/port state.
- All writes (switch active node, routing rule changes) go through backup-first helpers and are serialized by `SWITCH_NODE_LOCK`.
- `v2rayN.exe` remains the proxy runtime in this mode; GateDock is a control panel, not a replacement binary in main mode.

### 2.2 Standalone mode

- Independent data root: `%APPDATA%\com.gatedock.app\standalone\`.
- Generates configurations for sing-box, Mihomo, and Xray; validates them before launch; starts/stops/restarts cores; talks to the local Clash API for live connections, groups, and traffic.
- Supports isolated operation (default `127.0.0.1:20808` + Clash API `20814`, system proxy/TUN untouched) and explicit takeover (`10808`/`10814`, TUN/system proxy, with `takeover-backup.json` rollback).
- Copies required binaries/rulesets from a user-supplied v2rayN installation or standalone source directory at import/prepare time. The source repository does not ship those binaries; GitHub Releases additionally provide a full Windows package with unmodified official sing-box and `wintun.dll` beside `GateDock.exe`.
- Full-package provisioning: on startup `standalone_root` invokes `runtime_sources::ensure_bundled_cores`. When `cores/sing-box/sing-box.exe` exists next to the executable and the app data directory has no core yet, the bundled core is copied atomically into `%APPDATA%\com.gatedock.app\standalone\cores\sing-box\` and recorded as a verified install; bundled `wintun.dll` is copied to `standalone/wintun.dll`, `cores/sing-box/` and `cores/xray/`. Existing cores are never overwritten by the bundled copy. Lite installations simply find no bundled `cores/` directory and continue to download/import cores via the manager.
- Core update checking: `runtime_sources::check_runtime_updates` calls GitHub `releases/latest` for each manifest project with `curl`, renders the Windows asset name from `assetTemplate`, reads the GitHub Release asset `digest` (`sha256:...`) as the trusted digest, compares versions, and caches `runtime/update-check.json` (6h success / 5m error TTL, forceable). `install_latest_runtime_source` re-queries upstream before downloading: with an official digest it verifies strictly; without one it requires explicit `acceptUnverified=true`, records `verification: "unverified"`, and still backs up the previous core. Installation records live in `runtime/installed-sources.json`.
- Native config pass-through: `standalone/native.rs` accepts sing-box JSON, Xray JSON and Mihomo YAML up to 2 MB, detects the core, stores the original text under `standalone/native/`, and lets the core run it with only the minimal local inbound / controller injection needed for GateDock to observe traffic. Native mode disables takeover, managed routing and settings edits; switching back to managed restores generated configs.
- Application self-update: `app_update.rs` checks the repository's latest GitHub Release at startup (10-minute in-memory cache, silent on failure). Installed builds (`%LOCALAPPDATA%\GateDock\`) download the NSIS `-setup.exe`, verify it against `SHA256SUMS.txt`, run it silently and relaunch the installed binary; portable builds download the standalone exe and replace themselves in place. Any checksum mismatch deletes the download and aborts.

## 3. Frontend structure

- `src/App.tsx`: shell state, panel routing, refresh scheduling (visible-only 30s timer), hotkeys, preview entry, first-run onboarding trigger (`gatedock-onboarding-v1`).
- `src/components/StatusBar.tsx`: compact two-row header, navigation, mode badge, `v0.14.1` version chip.
- `src/components/OnboardingWizard.tsx`: one-time first-run wizard (v2rayN / standalone entry cards); skipped in browser preview.
- Domain panels: `DiagnosticsPanel`, `ConnectionsPanel`, `RoutingPanel`, `HistoryPanel`, `GuardPanel`, `BackupsPanel`, `LogsPanel`, `StandalonePanel` (+ `standalone/` tabs including `NativeTab`, controller, `RuntimeSourcesCard`), `NodeDetail`, virtualized node grid/table, `TrafficStrip`.
- Pure logic modules: `node-groups.ts`, `node-filter.ts`, `node-prefs.ts`, `connections.ts`, `guard.ts`, `history-insights.ts`, `theme-pref.ts`, `routing-*`.
- `src/preview-mock.ts`: deterministic browser preview data (`?preview=1`), no real config access.
- `src/theme-boot.ts`: external module imported before React so strict production CSP (`script-src 'self'`) does not block theme initialization.

## 4. Rust backend structure

| Module | Responsibility |
| --- | --- |
| `src-tauri/src/platform.rs` | Cross-platform abstraction: process lookup, TUN adapter check, autostart, system-proxy query, path opening and `curl` selection (Windows keeps native Win32 APIs; non-Windows uses macOS/Linux equivalents) |
| `src-tauri/src/main.rs` | App setup, IPC commands, settings, `GATEDOCK_CONFIG_DIR` / `GATEDOCK_AUTO_EXIT_MS` test hooks, DB snapshot, dashboard, tray, window state, config watcher, health monitor, lightweight traffic snapshot, platform wrappers, legacy app-data migration |
| `main_probe.rs` | Node delay tests and URL probing through temporary core processes |
| `app_update.rs` | App update check, SHA-256 verification, NSIS silent install / portable in-place replacement |
| `main_routing.rs` / `main_routing_diag.rs` | Routing rule CRUD, ordering/toggling, backup-before-write, hit-chain diagnosis and rule lints |
| `main_backups.rs` | Unified backup listing, JSON field diff, SQLite table diff, guarded restore |
| `main_history.rs` | Optional local SQLite history recorder, retention cleanup, aggregation |
| `main_guard.rs` | Optional background health guard, failover ordering, maintenance window, rollback |
| `standalone/mod.rs` | Standalone models, store, paths |
| `standalone/config.rs` | sing-box / Xray / Mihomo config generation and validation |
| `standalone/native.rs` | Native sing-box / Xray / Mihomo config detection, minimal injection and profile store |
| `standalone/parser.rs` | Share-link, subscription, Clash YAML parse/import/export |
| `standalone/runtime.rs` | Core lifecycle, status view, Clash API, runtime snapshots/backups |
| `standalone/takeover.rs` | System proxy and takeover/rollback; write paths are Windows-only and return an explicit “Windows only / use isolated mode” error elsewhere |
| `standalone/commands.rs` | Standalone Tauri commands and update scheduling |
| `standalone/runtime_sources.rs` | Pinned core manifest, bundled-core provisioning, update checks/cache, official digest verification, download/offline install, atomic replace and rollback |
| `standalone/selftest.rs` | `--self-test` end-to-end checks |
| `main_tests.rs`, `standalone/tests.rs` | Rust unit/integration tests |

## 5. Data and storage layout

All application-owned state lives under the Tauri app config directory:

- Windows: `%APPDATA%\com.gatedock.app\`
- Contents: `settings.json`, `history.db`, `history-settings.json`, `guard-settings.json`, `guard-state.json`, `standalone/store.json`, `standalone/native/` (imported native config files), `standalone/runtime/` (including `installed-sources.json`, `update-check.json`, `downloads/`), `standalone/rulesets/`, `standalone/cores/` (provisioned/downloaded cores plus backups), window state. App update downloads go to `%LOCALAPPDATA%\GateDock\updates\`.
- v0.11.1+ migrates an existing `%APPDATA%\com.exitproxy.app` (preferred, from the temporary rename) or `%APPDATA%\com.v2rayn.webui` directory on first launch if the new `com.gatedock.app` directory is absent/empty; legacy directories are left untouched for rollback. v0.12.1 adds `GATEDOCK_CONFIG_DIR` for isolated tests/benchmarks (when set, legacy migration is skipped).
- Onboarding dismissal is stored in browser `localStorage` (`gatedock-onboarding-v1`), not in the Rust settings file.
- v2rayN data directory is selected by the user and is never copied wholesale into the app data root in main mode.

## 6. Process, thread, and polling model

- Config watcher thread: on Windows uses event-driven `FindFirstChangeNotificationW` / `FindNextChangeNotification` on the v2rayN data directory with a 350 ms debounce before emitting `config-changed` (checks exit flag / root switch every 2.5 s while idle); non-Windows keeps a low-frequency polling fallback. After a real signature change it also refreshes tray status.
- Health monitor thread: every 45 s calls `collect_runtime_snapshot` once to build a `RuntimeStatusSnapshot` shared by `apply_tray_status` and `health_issues()`, avoiding duplicate reads of `guiNConfig.json`, profile remarks, process/port/TUN/system-proxy state; an abnormal result is re-checked after 4 s with a fresh snapshot.
- Standalone runtime-sources: `src-tauri/runtime-sources.json` is embedded at compile time and exposed as `StandaloneView.runtimeSources`; `src-tauri/src/standalone/runtime_sources.rs` implements bundled-core provisioning, download (platform `curl`), optional mirror-prefix / `{url}` template URL rewrite, offline `.zip` import, SHA-256 verification (`sha2`), extraction (`tar`), atomic staging replacement under `cores/.staging-*`, backup retention (last 3 under `cores/.backup-*`), `runtime/installed-sources.json` state, rollback, cached GitHub Release update checks (`runtime/update-check.json`), and latest-version installation with official digest / explicit unverified confirmation. Tauri commands: `standalone_runtime_sources`, `standalone_install_runtime_source`, `standalone_import_runtime_archive`, `standalone_rollback_runtime_source`, `standalone_check_runtime_updates`, and `standalone_install_latest_runtime_source`; installation/update is blocked while a standalone core is running. Update checking runs on demand and is cached (no background polling thread).
- Health monitor thread: every 45 s builds one `RuntimeStatusSnapshot` shared by tray refresh and `health_issues()`; only notifies on state changes.
- Guard thread: exits/idles when disabled; when enabled probes on the configured interval.
- History recorder: disabled by default; when enabled records samples in a 30 s bucket cadence.
- Frontend: only visible-panel timers run; `document.visibilityState !== "visible"` skips refresh; `TrafficStrip` uses lightweight backend polling without connection details.
- System checks dispatch through `platform.rs` (native Toolhelp / IP Helper on Windows; `pgrep`/`ps`/sysfs/scutil elsewhere) and avoid Windows console subprocesses on the main path.

## 7. Security boundaries

- Tauri capabilities allow only `core:default`, `dialog:default`, `notification:default` for the main window; `fs` and `shell` plugins are not included.
- Production CSP: `default-src 'self'`, `script-src 'self'`, explicit `connect-src` for Tauri IPC and loopback, `object-src 'none'`, `frame-ancestors 'none'`.
- All frontend input reaching SQL is parameterized or read-only; route edits back up SQLite/config files first.
- See [SECURITY.md](../SECURITY.md) for reporting and threat-model details.

## 8. Platform abstraction boundary (for macOS / Android)

v0.12.1 introduced `src-tauri/src/platform.rs` as the first concrete platform layer (extended in v0.13.0 with no Windows-only calls on the update-check path):

- `platform::is_process_running`, `process_names_by_pid`, `is_tun_adapter_present`;
- `platform::autostart_enabled`, `apply_autostart`, `cleanup_legacy_autostart`;
- `platform::system_proxy_enabled`;
- `platform::open_path`, `platform::curl_program`.

Windows keeps native Win32 APIs; macOS/Linux use `pgrep`/`ps`, sysfs, LaunchAgent / XDG autostart, `scutil --proxy`, `open` / `xdg-open` and `curl`. Formal takeover writes in `standalone/takeover.rs` remain Windows-only and return explicit errors elsewhere. `main.rs` still contains Win32 window/single-instance/tray behavior and `netstat.exe` connection-port enumeration; these are the next items to isolate for a full macOS port. CI adds a `macos-cross-platform` job that runs frontend tests/build and `cargo check --locked --features tauri/custom-protocol`; see [CROSS-PLATFORM.md](CROSS-PLATFORM.md) for the phased roadmap.

The React UI and pure TS logic are already platform-neutral. See [CROSS-PLATFORM.md](CROSS-PLATFORM.md).