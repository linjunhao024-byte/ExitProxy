# Release Engineering

ExitProxy releases are built from a clean Git checkout on Windows x64. The repository includes both a local release script and GitHub Actions workflows.

## 1. Local release

Prerequisites: Windows 10/11, Node.js 20+, Rust stable, MSVC build tools, WebView2 Runtime (development machine). In low-memory environments set `CARGO_BUILD_JOBS=1`.

```powershell
pwsh -File scripts/release-windows.ps1
```

The script performs:

1. `npm ci`
2. `npm run test:unit`
3. `npm run build`
4. `cargo test --release --features tauri/custom-protocol --locked -- --test-threads=1`
5. `cargo build --release --features tauri/custom-protocol --locked`
6. Copies `src-tauri/target/release/exitproxy.exe` to `release/ExitProxy-v<version>-windows-x64.exe`
7. Writes `release/SHA256SUMS.txt`

Optional code signing: set `EXITPROXY_SIGN_CERT_THUMBPRINT` (and optionally `EXITPROXY_SIGN_TIMESTAMP_URL`) and run the script with `-Sign`. It uses `signtool.exe` from the Windows SDK; without a certificate the output is unsigned and the build log states so. Never commit certificates, PFX files, passwords, or tokens.

## 2. GitHub Actions

- `.github/workflows/ci.yml`: runs on push and pull request — frontend type check/build, unit tests, design-guard check (`scripts/check-design.py`), Rust tests (`cargo test --release --features tauri/custom-protocol`), and a release build smoke test.
- `.github/workflows/release.yml`: triggered by pushing a tag `v*` (for example `v0.11.0`) — builds the Windows release exe, optionally signs it when repository secrets are configured, generates `SHA256SUMS.txt`, uploads workflow artifacts, and creates a GitHub Release with the exe and checksum file.

### Signing secrets (optional)

Configure these repository secrets to enable Authenticode signing in `release.yml`:

| Secret | Required | Meaning |
| --- | --- | --- |
| `WINDOWS_CERT_PFX_BASE64` | For signing | Base64-encoded PFX code-signing certificate |
| `WINDOWS_CERT_PASSWORD` | For signing | PFX password |
| `WINDOWS_CERT_THUMBPRINT` | For signing | SHA-1 thumbprint of the certificate in the PFX |
| `WINDOWS_TIMESTAMP_URL` | Optional | RFC 3161 timestamp server URL |

When the secrets are absent the workflow skips signing and publishes an unsigned exe plus SHA-256 checksum. Signing is recommended for public releases to reduce SmartScreen warnings and verify provenance.

## 3. Versioning checklist

1. Update version in `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, UI version chip (`src/components/StatusBar.tsx`), and `scripts/visual-regression.mjs` report version if needed.
2. Add a `CHANGELOG.md` section.
3. Regenerate `package-lock.json` (`npm install --package-lock-only`) and `src-tauri/Cargo.lock` (`cargo check` / build) so lockfiles match package metadata.
4. Run the full checks and update visual baselines if the UI intentionally changed (`npm run test:visual -- --update`) — inspect diff images before committing.
5. Create a signed git tag `vX.Y.Z`; GitHub Actions builds and attaches artifacts.
6. Verify `SHA256SUMS.txt`, exe signature (`Get-AuthenticodeSignature`), and license/NOTICE presence before announcing.

## 4. Release hygiene

- Never commit `node_modules/`, `dist/`, `src-tauri/target/`, `test-bundle/`, `release/`, `.backup-*`, logs, PID files, or local test fixtures.
- Do not commit personal paths, user names, internal hosts, certificates, or tokens. `scripts/check-release.ps1` scans tracked files for common personal-info patterns and forbidden artifacts.
- The source repository intentionally does not distribute v2rayN, sing-box, Mihomo, or Xray binaries; see [V2RAYN-INTEGRATION.md](V2RAYN-INTEGRATION.md).