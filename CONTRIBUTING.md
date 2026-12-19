# Contributing to Peripheral Studio

Thank you for helping. This project talks to real hardware, so a few rules matter more than usual.

## Ground rules for hardware code

1. **Never invent a command.** Every byte sent to a device must come from a capture of the vendor's own software or from verified documentation. Record its source in `research/` (see `research/aula-f75.md` for the format).
2. **Volatile first.** Live lighting must use volatile commands. Writes that persist on the device (saved profiles, BIOS, firmware) need an explicit reason and the user's confirmation in the UI.
3. **Never flash firmware**, and never add code paths that could.
4. **Allow-lists, not deny-lists.** Each adapter sends only the commands and device ids it lists (see `crates/adapters/asus-tuf-a14/src/acpi.rs`).
5. **Gate first contact.** New devices start in Settings › Hardware tests: nothing is sent until the user allows the device.
6. **Do not copy GPL code.** OpenRGB, OpenRazer and similar projects may be read as protocol references only. Re-derive the facts and verify them on hardware. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
7. **Say what was verified.** In pull requests, separate "verified on hardware (model, connection, OS)" from "tested with mocks".

## Development

See [docs/building.md](docs/building.md). In short:

```sh
cd app && pnpm install
pnpm tauri dev                     # the app
pnpm dev  # then open http://localhost:1420/?demo   (UI with simulated devices, no hardware)
cargo test --workspace             # Rust tests (from the repository root)
pnpm test && pnpm exec tsc --noEmit
```

## Pull requests

- Keep each change focused. Use one pull request per feature or fix.
- Match the existing design: monochrome palette, white accent, the shared components in `app/src/components`, and motion only through `app/src/styles/motion.css`. No new UI libraries.
- Progress shown to users must be real. Use a percentage only when the total is known, plus the current operation and elapsed time. Never simulate progress.
- Add tests: Rust unit tests next to the code, mocks or simulators for devices (`crates/adapters/*/src/sim.rs`).
- Add a line to `CHANGELOG.md` under **Unreleased**.
- CI must pass on Windows and Linux.

## Reporting bugs and requesting devices

Use the issue templates. For a new device, include its USB VID:PID (`lsusb` on Linux; Device Manager › Hardware Ids on Windows). If you can, also attach a capture of the vendor app changing the lighting (USBPcap or Wireshark). Remove serial numbers before attaching.

## Community packages

Device definitions, layouts, RGB effects and profiles can be contributed as **community packages**, without changing the app. They go to the [Peripheral-Studio-Community](https://github.com/beeters2345-cloud/Peripheral-Studio-Community) repository, not here. Start with the [community kit](community-kit/README.md); the app's **Community › Create** page (and the README's prompt table) gives you an AI prompt for each kind.

Changes to the package format itself (schemas, the PSFX language, validation, permissions) belong in this repository:

- `community-kit/` is the single source. After changing it run `node community-kit/tools/check-kit.mjs` and the kit tests (see `community-kit/README.md`), then copy it to the community repository and the website with `node community-kit/tools/sync.mjs`.
- The Rust validator (`crates/ps-extensions`) and the JavaScript validator (`community-kit/tools/validate.mjs`) must agree; the PSFX engine exists in Rust (`crates/ps-fx`) and JavaScript (`community-kit/psfx.mjs`) and `check-kit.mjs` checks they offer the same functions.
- New package powers need a permission, a security review and an entry in `community-kit/docs/security.md`. Packages never run native code.

## Licence

By contributing you agree that your contribution is licensed under the Apache License 2.0, the project's licence.
