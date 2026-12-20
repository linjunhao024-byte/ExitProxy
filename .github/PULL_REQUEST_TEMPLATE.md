## Summary

Describe what this PR changes and why.

## Verification

- [ ] `npm run test:unit`
- [ ] `npm run build`
- [ ] `python scripts/check-design.py index.html src/index.css`
- [ ] `cargo test --release --features tauri/custom-protocol -- --test-threads=1`
- [ ] Visual regression checked/updated if UI changed

## Checklist

- [ ] No personal paths, credentials, node addresses, certificates, or local DB copies included
- [ ] Docs / CHANGELOG updated when behavior changes
- [ ] Security-sensitive changes (CSP, Tauri permissions, plugins, IPC) explained
- [ ] UI changes verified in both light/dark themes and at 320px width