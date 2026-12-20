# Contributing to ExitProxy

Thanks for considering a contribution! ExitProxy is an independent open-source project; please keep discussions respectful and focused on the product and its users.

## Development setup

1. Install Windows 10/11, Node.js 20+, Rust stable, MSVC build tools, and WebView2 Runtime.
2. Clone the repository and install frontend dependencies:

   ```powershell
   npm ci
   ```

3. Run the frontend dev server: `npm run dev`.
4. Run the desktop app: `npx tauri dev` (or build with `npx tauri build --no-bundle`).
5. Run checks:

   ```powershell
   npm run test:unit
   npm run build
   python scripts/check-design.py src/index.css index.html
   Set-Location src-tauri
   cargo test --release --features tauri/custom-protocol -- --test-threads=1
   ```

   Some legacy database integration tests require a real v2rayN 7.x data directory; set `EXITPROXY_TEST_V2RAYN_DIR` to a local copy, otherwise those tests skip automatically.

## Code guidelines

- Keep TypeScript strict and avoid adding runtime dependencies without discussion; prefer existing libraries and small pure modules.
- UI changes must preserve both dark and light themes, 375px/320px no-horizontal-scroll layout, keyboard focus-visible states, and `prefers-reduced-motion`.
- Follow existing design tokens in `src/design-tokens.css`; do not hardcode colors or add glass blur to data tables.
- Rust changes should keep all SQLite reads read-only unless a write path is explicitly backed up and serialized.
- Never log or commit personal paths, real node credentials, subscription URLs, API keys, certificates, or local database copies.
- Security-sensitive changes (Tauri capabilities, CSP, plugin additions, command surface) must explain the rationale in the PR.

## Pull requests

- Keep changes focused; describe what changed, how it was verified, and any risks.
- Update `CHANGELOG.md` for user-visible changes and docs when behavior or architecture changes.
- Include screenshots or a short recording for visible UI changes when possible.
- By contributing, you agree your contributions are licensed under **GPL-3.0-only**.

## Commit messages

Use clear, imperative subjects (for example `feat: ...`, `fix: ...`, `docs: ...`, `perf: ...`). Squash work-in-progress commits before merging where practical.