# GateDock

A Windows proxy desktop client. It can read v2rayN 7.x data or manage sing-box, Mihomo and Xray directly.

[简体中文](README.md) · [Download](https://github.com/linjunhao024-byte/GateDock/releases/latest) · [Docs](#docs)

![Main window](docs/assets/screenshot-main.png)

## Features

- **v2rayN mode**: reads `guiConfigs/guiNDB.db` and `guiNConfig.json` to show nodes, routing, traffic and runtime status. Writes are backed up automatically.
- **Standalone core**: runs without v2rayN. Supports sing-box, Mihomo and Xray with nodes, subscriptions, routing, policy groups, rule providers, TUN, system proxy takeover and rollback.
- **Core management**: the full package bundles sing-box and `wintun.dll` and enables them on first launch. The lite package supports online install, mirror downloads, offline import, update checks and rollback.
- **Diagnostics**: health check, route-hit analysis, active connections, logs, backup and restore, optional local history and health guard.
- **Desktop**: dark / light themes, tray, `Ctrl+Alt+V` hotkey, `Ctrl+K` command palette and virtualized node list.

## Download

Get the latest build from [Releases](https://github.com/linjunhao024-byte/GateDock/releases/latest):

| File | Description |
| --- | --- |
| `GateDock-v<version>-windows-x64-full.zip` | Full package with bundled sing-box and `wintun.dll` |
| `GateDock-v<version>-windows-x64.exe` | Lite single executable without cores |

Windows builds are currently unsigned, so SmartScreen may show an "Unknown publisher" warning. Verify files with `SHA256SUMS.txt` or:

```powershell
pwsh -File scripts/verify-release.ps1 -Version <version>
```

## Quick start

1. Extract the full package or run the lite executable.
2. Choose **v2rayN** (select the v2rayN data directory) or **Standalone core** (sing-box / Mihomo / Xray).

See [docs/](docs/) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for details.

## Docs

- [Architecture](docs/ARCHITECTURE.md)
- [Release and verification](docs/RELEASE.md)
- [Performance](docs/PERFORMANCE.md)
- [Cross-platform notes](docs/CROSS-PLATFORM.md)
- [Security policy](SECURITY.md)
- [Contributing](CONTRIBUTING.md)

## Development

```powershell
npm ci
npm run test:unit
npm run build
npm run test:visual
cargo test --release --features tauri/custom-protocol --locked --manifest-path src-tauri/Cargo.toml
```

## License

GPL-3.0-only. GateDock is not affiliated with v2rayN, sing-box, Mihomo or Xray. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for bundled third-party components and licenses.