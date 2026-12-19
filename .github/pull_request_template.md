## What and why

## How it was tested
- [ ] `cargo test --workspace`
- [ ] `pnpm test` and `tsc --noEmit` in `app/`
- [ ] Community kit changed: `node community-kit/tools/check-kit.mjs` and the kit tests pass, and the change is synced (`sync.mjs`)
- [ ] Tested with mocks or the `?demo` UI
- [ ] Verified on hardware: device, connection, OS: …

## Checklist
- [ ] No new device command without a recorded source (see CONTRIBUTING.md)
- [ ] Matches the existing design: shared components, monochrome palette, real progress only
- [ ] `CHANGELOG.md` updated under **Unreleased**
- [ ] Package format, permissions or PSFX changed: Rust and JavaScript validators agree, `community-kit/docs/security.md` updated
