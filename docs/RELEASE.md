# Release Engineering

GateDock releases are built from a clean Git checkout on Windows x64. The repository includes both a local release script and GitHub Actions workflows.

## 1. Local release

Prerequisites: Windows 10/11, Node.js `22.23.2` (`.nvmrc`), Rust `1.97.1` (`rust-toolchain.toml`), MSVC build tools, WebView2 Runtime (development machine). Dependencies are locked by `package-lock.json` and `src-tauri/Cargo.lock`; use `npm ci` and `cargo ... --locked`. In low-memory environments set `CARGO_BUILD_JOBS=1`.

```powershell
pwsh -File scripts/release-windows.ps1
```

The script performs:

1. `npm ci`
2. `npm run test:unit`
3. `npm run build`
4. `cargo test --release --features tauri/custom-protocol --locked -- --test-threads=1`
5. `cargo build --release --features tauri/custom-protocol --locked`
6. Copies `src-tauri/target/release/gatedock.exe` to `release/GateDock-v<version>-windows-x64.exe`
7. Writes `release/SHA256SUMS.txt`
8. Writes `release/sbom.cdx.json` (CycloneDX 1.5 dependency SBOM)

Test reproducibility: before running Rust tests, generate the synthetic v2rayN fixture and point `GATEDOCK_TEST_V2RAYN_DIR` at it:

```powershell
python scripts/make-v2rayn-fixture.py "$env:TEMP\v2rayN-fixture"
$env:GATEDOCK_TEST_V2RAYN_DIR = "$env:TEMP\v2rayN-fixture"
```

Optional code signing: set `GATEDOCK_SIGN_CERT_THUMBPRINT` (and optionally `GATEDOCK_SIGN_TIMESTAMP_URL`) and run the script with `-Sign`. It uses `signtool.exe` from the Windows SDK; without a certificate the output is unsigned and the build log states so. Never commit certificates, PFX files, passwords, or tokens.

## 2. GitHub Actions

- `.github/workflows/ci.yml`: runs on push and pull request — frontend type check/build, unit tests, design-guard check (`scripts/check-design.py`), release hygiene check, SBOM generation, synthetic v2rayN fixture generation, Rust tests (`cargo test --release --features tauri/custom-protocol --locked`), and a release build smoke test. A separate report-only `dependency-audit` job runs `npm audit --audit-level=high` and `cargo audit` (`rustsec/audit-check`) so upstream advisories are visible without blocking unrelated builds. A `macos-cross-platform` job (`macos-latest`) runs `npm ci`, `npm run test:unit`, `npm run build` and `cargo check --locked --features tauri/custom-protocol` as a compile-safety net for the platform layer.
- `.github/workflows/release.yml`: triggered by pushing a tag `v*` (for example `v0.12.0`) — builds the Windows release exe, optionally signs it when repository secrets are configured, generates `SHA256SUMS.txt` and `sbom.cdx.json`, creates GitHub build-provenance and SBOM attestations (`actions/attest-build-provenance` / `actions/attest-sbom`, signed by GitHub's OIDC identity), uploads workflow artifacts, and creates a GitHub Release with the exe, checksum file and SBOM.
- Toolchains: Node version comes from `.nvmrc` (`22.23.2`), Rust version from `rust-toolchain.toml` (`1.97.1`); both workflows use the same pinned versions. Python `3.12` runs fixture/SBOM generation and design checks.

## 2.1 Unsigned release and SmartScreen guidance

Public builds are **unsigned** unless signing secrets are configured. There is no Authenticode signature in the default release workflow, so Windows SmartScreen may show "Windows protected your PC" or "Unknown publisher". This is normal for a new unsigned open-source publisher and is not a malware verdict.

- Download only from this repository's GitHub Releases (or build from source).
- Verify SHA-256 against the attached `SHA256SUMS.txt` before running:
  ```powershell
  certutil -hashfile .\GateDock-v0.12.0-windows-x64.exe SHA256
  ```
- If the hash matches, the SmartScreen prompt can be bypassed via "More info → Run anyway" only after verifying provenance; mismatches must be treated as tampered and reported.
- Do not redistribute repacked binaries from third-party mirrors. Maintainers should publish release notes stating that the build is unsigned when no certificate is configured.
- The release workflow consumes `WINDOWS_CERT_PFX_BASE64`, `WINDOWS_CERT_PASSWORD`, and optional `WINDOWS_TIMESTAMP_URL`; configuring them enables signing without code changes. The thumbnail is read from the imported PFX and removed from the runner after the build; no `WINDOWS_CERT_THUMBPRINT` secret is required.
- Every tagged release also gets a keyless GitHub build-provenance attestation and an SBOM attestation. After downloading the exe and `SHA256SUMS.txt`, verify all three layers locally:
  ```powershell
  pwsh -File scripts/verify-release.ps1 -AssetPath .\GateDock-v0.12.0-windows-x64.exe
  ```
  The script checks SHA-256, reports Authenticode status (use `-RequireSignature` when a signed build is expected), and runs `gh attestation verify --repo linjunhao024-byte/GateDock` when the GitHub CLI is available. Attestations only exist for releases built after v0.11.1 (they are created by the tag workflow, not by local builds).

### Signing secrets (optional)

Configure these repository secrets to enable Authenticode signing in `release.yml`:

| Secret | Required | Meaning |
| --- | --- | --- |
| `WINDOWS_CERT_PFX_BASE64` | For signing | Base64-encoded PFX code-signing certificate |
| `WINDOWS_CERT_PASSWORD` | For signing | PFX password |
| `WINDOWS_TIMESTAMP_URL` | Optional | RFC 3161 timestamp server URL |

When the secrets are absent the workflow skips signing and publishes an unsigned exe plus SHA-256 checksum. Signing is recommended for public releases to reduce SmartScreen warnings and verify provenance.

### Repository security controls

- **Branch protection** on `main`: pull requests required, `build-and-test` must pass, admins are enforced, force pushes and deletions are blocked, and conversations must be resolved.
- **Tag protection** (`Protect version tags` ruleset): `refs/tags/v*` cannot be deleted, updated, or force-pushed.
- **Secret scanning** and **push protection** are enabled on the public repository; **Dependabot alerts** and **Dependabot security updates** are enabled.
- GitHub's paid-only/non-provider pattern and validity checks are not available on the current public-repository plan; the local `scripts/check-release.ps1` scan and CI hygiene check remain the backstop.
- Releases are produced only by the tag workflow on GitHub-hosted runners; local builds are for development and smoke testing. Never upload a locally built exe to a public Release.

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