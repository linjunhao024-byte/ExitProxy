# Security Policy

## Supported versions

| Version | Supported |
| --- | --- |
| 0.12.x | Yes |
| 0.11.x | Security fixes only |
| < 0.11 | No (renamed pre-release line) |

## Reporting a vulnerability

Please **do not** open a public issue for security vulnerabilities. Report privately to the repository maintainers (for example via GitHub Security Advisory "Report a vulnerability" once the repository is published) with:

- affected version and OS build,
- reproduction steps or proof-of-concept,
- potential impact and any suggested mitigation.

We aim to acknowledge reports within 72 hours and coordinate a fix and disclosure timeline with the reporter.

## Security model and hardening in v0.12.0

- **Local-first**: GateDock is a desktop control panel; it does not expose a listening network service. Communication with proxy cores happens over localhost IPC/HTTP only.
- **Tauri capabilities**: the main window is granted only `core:default`, `dialog:default`, and `notification:default`. The unused `fs` and `shell` plugins and their JS packages were removed in v0.11.0 to reduce attack surface.
- **CSP**: production content security policy uses `default-src 'self'`, `script-src 'self'`, `object-src 'none'`, `base-uri 'self'`, `frame-ancestors 'none'`, with explicit loopback/IPC connect-src. Theme initialization was moved out of inline `<script>` into `src/theme-boot.ts`.
- **Write safety**: changing the active node or routing rules backs up the SQLite database or config file before writing; unknown high-level fields are preserved; changes are serialized.
- **No silent process killing**: restarting v2rayN uses graceful main-window close (`CloseMainWindow`) with timeout and cancellation, never a force kill.
- **Least privilege**: TUN/takeover actions require explicit user confirmation and UAC elevation on Windows; the app does not auto-elevate on startup.
- **Data stays local**: history statistics and health guard are opt-in and default off; no telemetry is sent anywhere. Diagnostic report export sanitizes user paths and IP addresses in the JSON "脱敏诊断包".
- **Release integrity**: CI runs tests and design checks; release workflow produces SHA-256 checksums, supports Authenticode signing, and creates GitHub OIDC build-provenance and SBOM attestations. Checksums, signatures, and attestations can be verified with `scripts/verify-release.ps1`. Unsigned builds are clearly documented as unsigned.
- **Repository controls**: `main` is branch-protected (`build-and-test` required, force-push/deletion blocked, admins enforced), `v*` tags are protected by a ruleset against update/delete/non-fast-forward, and secret scanning with push protection plus Dependabot alerts/security updates are enabled. Non-provider secret scanning patterns and validity checks are plan-gated on the current public repository and remain disabled (documented limitation).
- **Upstream binaries**: v2rayN, sing-box, Mihomo, Xray, and `wintun.dll` are not shipped in this repository. If you supply them locally, verify their source and checksums; review their licenses in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Out of scope / known limitations

- The app reads third-party SQLite databases and configuration files selected by the user; a maliciously crafted local file could cause parsing errors or degraded UI, though writes are backed up and validated.
- Standalone mode executes third-party proxy binaries supplied by the user or downloaded from upstream channels. GateDock cannot guarantee the behavior of binaries you provide.
- Unsigned Windows builds may trigger SmartScreen warnings; verify the SHA-256 checksum and ideally build from source or use a signed release.
- macOS cross-platform CI only performs compile checks; macOS runtime hardening (TUN, system proxy, takeover, packaging/signing) is not yet implemented.
- Local machine compromise (malware with the same user privileges) is outside the threat model.