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

## Extensions

The extension format is defined, but extensions cannot run code yet. See [docs/extensions/README.md](docs/extensions/README.md).

## Licence

By contributing you agree that your contribution is licensed under the Apache License 2.0, the project's licence.
