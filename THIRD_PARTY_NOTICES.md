# Third-Party Notices

GateDock itself is licensed under **GPL-3.0-only** (see [LICENSE](LICENSE)). This file lists third-party software referenced, linked, or optionally used by GateDock. It is provided for attribution convenience and is not a substitute for the actual license texts of those projects.

## 1. Direct build/runtime dependencies (not redistributed as separate binaries)

| Component | License | Copyright / Project |
| --- | --- | --- |
| Tauri 2 (`tauri`, `tauri-build`, `@tauri-apps/api`, `@tauri-apps/cli`, official plugins) | MIT OR Apache-2.0 | Tauri Contributors |
| React / React DOM | MIT | Meta Platforms, Inc. and affiliates |
| Lucide (`lucide-react`) | ISC | Lucide Contributors |
| Vite | MIT | VoidZero Inc. and Vite Contributors |
| TypeScript | Apache-2.0 | Microsoft Corporation |
| Tailwind CSS | MIT | Tailwind Labs, Inc. |
| PostCSS / Autoprefixer | MIT | PostCSS Contributors / Andrey Sitnik |
| Playwright Core (dev/test only) | Apache-2.0 | Microsoft Corporation |
| esbuild (dev/test only) | MIT | Evan Wallace |
| serde / serde_json | MIT OR Apache-2.0 | Serde Contributors |
| rusqlite (bundled SQLite) | MIT (SQLite itself is Public Domain) | Rusqlite Contributors |
| base64 | MIT OR Apache-2.0 | Alice Ryhl |
| regex | MIT OR Apache-2.0 | The Rust Project Developers |
| serde_yaml | MIT OR Apache-2.0 | David Tolnay |
| windows-sys | MIT OR Apache-2.0 | Microsoft Corporation |

The complete dependency graph and versions are pinned by `package-lock.json` and `src-tauri/Cargo.lock`. Transitive dependencies remain under their respective licenses; run `cargo metadata` or `npm ls` for the full inventory.

## 2. Third-party proxy cores and TUN components

GateDock can read data from, optionally launch, or install the following independent projects. These projects are **not** part of GateDock's source repository and are **not** affiliated with or endorsed by GateDock.

**Source repository vs. full release package:** the source code repository contains no third-party binaries. Starting with v0.13.0, the GitHub Release **full package** (`GateDock-v<version>-windows-x64-full.zip`) redistributes only the unmodified official binaries listed below as "bundled in full package", together with their license texts, this notice, a source-availability note and a CycloneDX SBOM. The **lite package** (single exe) does not bundle any of them; users obtain cores from official channels, offline ZIP import, or GateDock's core manager.

| Project | Version / license | Distribution status and notes |
| --- | --- | --- |
| v2rayN | GPL-3.0 | Windows desktop client; **not bundled**. Main mode only reads its `guiConfigs` data read-only and can optionally launch a locally installed copy. |
| sing-box | v1.14.10, GPL-3.0-or-later | **Bundled unmodified in the full package** under `cores/sing-box/` (`sing-box.exe`, `libcronet.dll`, `LICENSE`). The source repository and lite package do not include it. Upstream project: https://github.com/SagerNet/sing-box; exact corresponding source tag `v1.14.10`. |
| Wintun (`wintun.dll`) | v0.14.1, **Wintun Prebuilt Binaries License** (WireGuard LLC) | **Bundled unmodified in the full package** as `wintun.dll`, with the upstream license text in `licenses/wintun-LICENSE.txt`. This is a prebuilt-binary license, **not** GPL-2.0: it allows redistribution alongside software that uses the DLL only through its public API, but prohibits reverse engineering, modification and standalone redistribution without prior written consent. The source repository and lite package do not include it. Upstream: https://www.wintun.net/ |
| Mihomo (Clash Meta) | v1.19.35, GPL-3.0-or-later | Optional core installed by user action from official releases or offline ZIP; **not bundled**. Upstream: https://github.com/MetaCubeX/mihomo |
| Xray-core | v26.11.9, MPL-2.0 | Optional adapter core installed by user action from official releases or offline ZIP; **not bundled**. Upstream: https://github.com/XTLS/Xray-core |
| GeoIP / GeoSite data (`geoip.dat`, `geosite.dat`, `Country.mmdb`, `.srs` rulesets) | Upstream data licenses | Copied from the user's local installation or downloaded from upstream rule providers; not bundled in the source repository. |

The pinned upstream versions, official download URLs and SHA-256 values are recorded in `src-tauri/runtime-sources.json`; the bundled Wintun version, archive SHA-256 and DLL SHA-256 are recorded in `scripts/bundled-runtime.json` and repeated in the full package's `BUNDLED_RUNTIME.json`. The full package's `licenses/SOURCE_AVAILABILITY.md` lists exact source locations for every bundled component.

**Compliance notes for redistribution:**

- **sing-box (GPL-3.0-or-later):** redistributing the unmodified binary requires passing along the GPL license text, copyright/attribution notices and providing corresponding source availability. The full package includes `sing-box-LICENSE.txt`, `SOURCE_AVAILABILITY.md` and the exact upstream tag/source link; GateDock does not modify sing-box.
- **Wintun (Prebuilt Binaries License):** keep `wintun-LICENSE.txt` intact, do not reverse engineer or modify the DLL, do not redistribute it as a standalone product, and distribute it only alongside software that uses it via the permitted public API. Do not imply endorsement by WireGuard LLC or the Wintun project.
- **Mihomo / Xray:** if you redistribute packages that include them, comply with their licenses (GPL-3.0-or-later / MPL-2.0) and include their notices and source availability as applicable.

## 3. Trademarks

"v2rayN", "sing-box", "Mihomo", "Clash", "Xray", "Wintun", "WireGuard", and other names are used solely to identify compatibility targets, data formats or bundled-component origins. All trademarks remain the property of their respective owners. GateDock is an independent project and is not affiliated with, sponsored by or endorsed by any of these projects.

_Last updated: 2026-12-21 (v0.13.0)_