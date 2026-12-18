# Changelog

All notable changes to Peripheral Studio are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/). The release workflow copies a version's section
into its GitHub release notes and into the in-app "What's new" notice.

## [Unreleased]

### Added (second pass)
- Live per-key lighting for the AULA F87, F87 Pro, F99, F99 Pro, F108 and H108 over the cable (live frames only; nothing written to the keyboard's stored settings).
- AULA F75 Max live per-key lighting over the cable (new SONiX driver).
- A4Tech Bloody W60 Pro, W70 Max, W90 Max, W90 Pro, W95 Max and the MP-50RS mousepad (direct colour; volatile).
- Quick key selections (WASD, arrows, function row and more) on every keyboard, not only the F75.
- Note: none of these has been tested on the device yet.

### Added
- Razer keyboards and keypads: 53 models, including the BlackWidow, Huntsman, Ornata, Cynosa and DeathStalker ranges and the Tartarus V2 and Pro, each with a drawing in which every key lights its own LED. They get the full lighting page, Chroma Studio, Ambient, audio and calibration, like the Naga Pro.
- Lighting for more Razer mice: DeathAdder V2, DeathAdder V2 Lite, Naga X, and older models lit LED by LED (DeathAdder Chroma, Naga Epic Chroma, Mamba 2012).
- Razer Mouse Dock, Mouse Dock Pro, Mouse Dock V2 Pro and Mouse Bungee V3 Chroma.
- AULA F87, F87 Pro, F108, H108, S75 Pro, F108 Pro and F98 Pro are drawn from the official apps' key positions.
- `docs/device-support.md`: what each support class means, and why some devices still have no controls.

### Changed
- Razer mice without any controllable LED (such as the Viper V2 Pro and DeathAdder V3) now say so instead of showing "partial support".

None of the newly added models has been tested on real hardware yet: they are marked unverified, and nothing is sent to one until you turn on Sync for it.

## [0.3.0-beta.1] - 2026-12-18

**Beta 0.3.0-beta.1** — a preview for testing. Changes since v0.2.1. Installed copies on the Beta channel update to it automatically; Stable users are not offered it.

### Newly supported hardware
- Show every peripheral, with or without a driver, and add Diagnostics (d039db3)
- Live lighting for more AULA keyboards, the F75 Max and Bloody mice (8bcee0b)
- Add Razer keyboards and keypads, and draw AULA keyboards from official positions (de8473e)
- Give more Razer models working lighting and label mice without lighting (53a3c26)

### Other changes
- Ignore the installer build's staging folder (b6ff3c2)
- Publish a beta prerelease on every push to the beta branch (ba8821a)
- Record the device support changes in the changelog (6218bb9)

### Details (CHANGELOG, unreleased)
#### Added (second pass)
- Live per-key lighting for the AULA F87, F87 Pro, F99, F99 Pro, F108 and H108 over the cable (live frames only; nothing written to the keyboard's stored settings).
- AULA F75 Max live per-key lighting over the cable (new SONiX driver).
- A4Tech Bloody W60 Pro, W70 Max, W90 Max, W90 Pro, W95 Max and the MP-50RS mousepad (direct colour; volatile).
- Quick key selections (WASD, arrows, function row and more) on every keyboard, not only the F75.
- Note: none of these has been tested on the device yet.

#### Added
- Razer keyboards and keypads: 53 models, including the BlackWidow, Huntsman, Ornata, Cynosa and DeathStalker ranges and the Tartarus V2 and Pro, each with a drawing in which every key lights its own LED. They get the full lighting page, Chroma Studio, Ambient, audio and calibration, like the Naga Pro.
- Lighting for more Razer mice: DeathAdder V2, DeathAdder V2 Lite, Naga X, and older models lit LED by LED (DeathAdder Chroma, Naga Epic Chroma, Mamba 2012).
- Razer Mouse Dock, Mouse Dock Pro, Mouse Dock V2 Pro and Mouse Bungee V3 Chroma.
- AULA F87, F87 Pro, F108, H108, S75 Pro, F108 Pro and F98 Pro are drawn from the official apps' key positions.
- `docs/device-support.md`: what each support class means, and why some devices still have no controls.

#### Changed
- Razer mice without any controllable LED (such as the Viper V2 Pro and DeathAdder V3) now say so instead of showing "partial support".

None of the newly added models has been tested on real hardware yet: they are marked unverified, and nothing is sent to one until you turn on Sync for it.

### Hardware verification status
- Tested on the physical device: F75 (AULA F75 (dedicated)); Naga Pro (Razer Naga Pro (dedicated)); FA401 (ASUS TUF A14 backlight).
- Not yet tested on the device: 63+ mice, keyboards, keypads, mousepads, docks (Razer shared protocol): Implemented, unverified.
- Not yet tested on the device: F87, F87 Pro, F99, F99 Pro, F108, H108 (AULA live frame): Implemented, unverified (live only).
- Not yet tested on the device: F75 Max (AULA SONiX): Implemented, unverified (live only).
- Not yet tested on the device: W60 Pro, W70 Max, W90 Max, W90 Pro, W95 Max, MP-50RS (Bloody direct colour): Implemented, unverified.

### Known issues and remaining limitations
- Beta builds are previews: report problems with Settings › Diagnostics › Copy report.
- Bloody J90S, W60 Max (09DA:7966 / 09DA:704E seen on the owner's laptop; no public protocol or LED map)
- Bloody single-colour generation (A70 class): documented only under a non-commercial licence
- EPOMAKER keyboards: no public protocol
- AULA F108 Pro, F98 Pro, S75 Pro: no live frame or LED map published
- AULA wireless (3554:FA09 receiver) control: not documented
- Wooting (owner had an 80HE, 31E3:1400): official SDK documents the protocol; not implemented yet
- HERO 68 HE (372E:103E): unknown vendor, nothing published

## [0.2.1] - 2026-12-18

### Fixed
- Razer Naga Pro adaptive calibration: while the side panel showed a test colour, the scroll wheel took on that colour too. The calibration was only ever applied to the selected zone; the wheel was following the test swatch on the screen through an Ambient Awareness (screen) effect. While a calibration test colour is showing, Ambient lighting now keeps the screen as it was just before the test, so every other zone keeps its own lighting. Other effects keep running as normal.

## [0.2.0] - 2026-12-17

### Added
- A new Windows installer, `PeripheralStudio-Setup.exe`, in Peripheral Studio's own design: welcome, installation folder, desktop and Start menu shortcuts, start with Windows, real progress (percentage, current step, elapsed time) and a finish screen with *Launch Peripheral Studio*. Run again, it updates, repairs, changes options or uninstalls. It is also what Windows Settings opens to uninstall.
- Silent start at sign-in: no window, no taskbar button and no focus change. The device service and your lighting start first, and the interface is created only when you open it.
- Closing the window keeps Peripheral Studio in the tray (can be turned off). The tray menu switches profiles, pauses and resumes lighting, checks for updates, opens Settings and exits.
- A short first-launch guide, which can be skipped.
- Settings › Start-up and tray, and a refresh button in Settings › Updates that really checks again.
- A device database for Razer mice, Razer mousepads and AULA keyboards. Only the Razer Naga Pro, AULA F75 and the ASUS TUF A14 keyboard have been tested on real hardware; the others are built from public protocol documentation and are marked unverified.
- macOS (beta) builds: one universal app for Apple silicon and Intel.

### Changed
- Each release has three downloads: `PeripheralStudio-Setup.exe` (Windows), `PeripheralStudio.deb` (Linux, beta) and `PeripheralStudio.dmg` (macOS, beta). Update packages and their metadata live on the separate `update-feed` release.
- Updates are checked shortly after every start, including silent start-ups. Each operating system has its own update feed, so a release that leaves out a beta platform never affects that platform's users.
- The portable ZIP, AppImage and RPM are no longer offered as downloads. Copies of 0.1.0 installed from the AppImage or RPM keep receiving updates.

## [0.1.0] - 2026-12-16

First public preview. Windows is the primary platform; Linux builds are a beta.

### Added
- Synapse-style desktop app (Rust, Tauri 2, React): device tabs, dashboard and Settings.
- Device discovery and hot-plug for the supported devices.
- AULA F75: hardware lighting effects, per-key colours, brightness and speed, and live Chroma Studio streaming. Verified on the owner's keyboard.
- Razer Naga Pro (wired): live lighting for its three LEDs, and adaptive calibration for each zone you choose, with an Identify lighting zones helper. Lighting was verified by eye on the owner's mouse. Per-zone calibration is awaiting hardware confirmation.
- ASUS TUF Gaming A14 keyboard backlight (four levels): static, breathing, audio meter and Ambient Awareness, with White coverage or Perceived brightness detection. The levels were verified on the owner's laptop. Ambient Awareness response is awaiting hardware confirmation.
- Chroma Studio: layered effects, desk scenes shared across devices, Ambient Awareness with screen mapping, and audio-reactive effects.
- Colour calibration per device.
- Automatic updates from GitHub Releases, verified with minisign signatures. Updates download in the background, show "Update ready", and install when you choose Restart now or quit from the tray.
- Stable and Beta update channels, update history, and a one-time notice after a successful update.
- Versioned settings with backups before migrations and before every update.
- Launch at startup option.
- Portable Windows ZIP that keeps its settings beside the executable.
- Linux beta packages (AppImage, DEB, RPM) and narrowly scoped udev rules for the supported devices.
- Extension manifest format (API version 1) and registry index format, as a foundation for a future community marketplace. Extensions cannot run code yet.

### Known limitations
- Linux: Ambient Awareness (screen capture) and audio-reactive effects are not available yet. Device support on Linux has not been verified on hardware.
- Windows installers are not Authenticode-signed, so SmartScreen may warn on first install. Updates are still cryptographically verified.
- Key remapping, macros, DPI and other non-lighting features of the devices are not implemented yet.
