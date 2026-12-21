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

## 2. Optional upstream proxy software (NOT bundled in this source repository)

GateDock can read data from, launch, or copy binaries belonging to the following independent projects when the user has installed them locally. These projects are **not** part of GateDock's source distribution and are **not** affiliated with or endorsed by GateDock.

| Project | Typical license | Notes |
| --- | --- | --- |
| v2rayN | GPL-3.0 | Windows desktop client; GateDock only reads its `guiConfigs` data in read-only mode and can optionally launch it. |
| sing-box | GPL-3.0 | Independent core used by standalone mode if the user supplies it. |
| Mihomo (Clash Meta) | GPL-3.0 | Independent core used by standalone mode if the user supplies it. |
| Xray-core | MPL-2.0 | Adapter core used by standalone mode if the user supplies it. |
| Wintun (`wintun.dll`) | GPL-2.0 (with the upstream Wintun open-source exception) | TUN driver DLL copied from a user's local installation when standalone mode prepares its runtime; not shipped in this repository. The standalone settings UI shows this license/origin notice and local detection status; TUN is optional and off by default. |
| GeoIP / GeoSite data (`geoip.dat`, `geosite.dat`, `.srs` rulesets) | Upstream data licenses | Copied from the user's local installation or downloaded from upstream rule providers. |

**Distribution caution:** if you publish a binary package that bundles any GPL-3.0 upstream executable (for example v2rayN, sing-box, or Mihomo), you must comply with that project's license, including providing the corresponding source and license notices. The recommended approach is to keep upstream binaries as user-supplied external dependencies and verify checksums when downloading from official release channels.

## 3. Trademarks

"v2rayN", "sing-box", "Mihomo", "Clash", "Xray", and other names are used solely to identify compatibility targets or data formats. All trademarks remain the property of their respective owners.

_Last updated: 2026-12-21 (v0.12.0)_