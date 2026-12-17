# Building Peripheral Studio

## Requirements

| | Windows | Linux |
|---|---|---|
| Rust | stable (edition 2024, 1.85 or newer) with the MSVC toolchain | stable |
| Node.js | 22 or newer, with pnpm (`corepack enable`) | same |
| System | Visual Studio Build Tools (C++), WebView2 (included in Windows 11) | `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf` (Debian/Ubuntu/Mint) |
| Tauri CLI | `cargo install tauri-cli --version "^2" --locked` | same |

## Run

```sh
cd app
pnpm install --frozen-lockfile
pnpm tauri dev
```

**UI without hardware:** run `pnpm dev`, then open `http://localhost:1420/?demo`. It shows simulated devices; nothing reaches real hardware. Add `&updated` to see the post-update notice, and `&linux` for the Linux beta badge. In the browser console, `demoUpdate()` runs a simulated update.

## Test

```sh
cargo test --workspace                 # Rust (mocked devices, synthetic screens, updater logic)
cd app && pnpm test                    # UI layout rules
cd app && pnpm exec tsc --noEmit       # types
```

## Build installers

Windows, from Git Bash in the repository root (builds the app, then `PeripheralStudio-Setup.exe`):

```sh
(cd app && pnpm tauri build --no-bundle)
bash tools/release/windows-setup.sh 0.2.0 dist/PeripheralStudio-Setup.exe
```

Linux and macOS:

```sh
cd app
pnpm tauri build --bundles deb                                        # Linux: target/release/bundle/deb/
pnpm tauri build --target universal-apple-darwin --bundles app,dmg   # macOS
```

The installer's screens can be previewed in a browser with `pnpm dev` at `/installer.html` (add `?existing`, `?uninstall`, `?update` or `?fail` to see the other modes); the preview uses a stand-in and changes nothing on the computer.

Local builds are not signed for updates. Release builds are made and signed by GitHub Actions (see [releasing.md](releasing.md)).

## Layout

| Path | What |
|---|---|
| `app/src` | React UI |
| `app/src-tauri` | Desktop shell: commands, lighting service, update service (`updates.rs`) |
| `crates/ps-core` | Shared device types |
| `crates/ps-hid` | HID transport (Windows, Linux hidraw) |
| `crates/ps-discovery` | Device detection and hot-plug |
| `crates/ps-rgb` | Effect engine, ambient, calibration |
| `crates/ps-capture` | Screen and audio capture (Windows) |
| `crates/ps-profiles` | Profiles, data folders (`paths.rs`), versioned migrations (`schema.rs`) |
| `crates/ps-extensions` | Extension manifests, registry and store |
| `crates/adapters/*` | One crate per device family |
| `packaging/linux` | udev rules |
| `app/src-tauri/installer` | NSIS hooks and installer images |
| `research/` | Protocol notes and captures (facts only) |
| `app/launcher` | Developer launcher that rebuilds a local copy when sources change (not shipped) |

## Where user data lives

| Installation | Settings and profiles | Downloaded updates |
|---|---|---|
| Windows (installed) | `%APPDATA%\PeripheralStudio` | `%LOCALAPPDATA%\PeripheralStudio` |
| Windows (portable) | `data\` next to the executable | `data\cache` |
| Linux | `~/.config/PeripheralStudio` | `~/.cache/PeripheralStudio` |

`PERIPHERAL_STUDIO_DATA=<absolute path>` overrides both, for tests.
