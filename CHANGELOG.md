# Changelog

All notable changes to Peripheral Studio are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/). The release workflow copies a version's section
into its GitHub release notes and into the in-app "What's new" notice.

## [Unreleased]

### Added
- One branded installer per system: `PeripheralStudio.exe` (Windows), `PeripheralStudio.run` (Linux beta) and `PeripheralStudio.dmg` (macOS beta, universal). It shows only the installation methods that work on the computer: Standard, Custom or Portable on Windows; DEB, RPM or AppImage on Linux; Applications on macOS. Every stage reports real progress, and details are a click away. It can update, repair, modify, reinstall or uninstall an existing copy, never downgrades, and keeps your settings unless you choose otherwise.
- Silent start at sign-in: no window, no taskbar button and no focus change. The device service and your lighting start first, and the interface is created only when you open it. While the window is hidden, it stops drawing and uses less memory.
- Closing the window keeps Peripheral Studio in the tray (can be turned off). The tray menu switches profiles, pauses and resumes lighting, checks for updates, opens Settings and exits.
- A short first-launch guide (connected devices, start-up and update choices, lighting profile). It never repeats questions the installer already asked, and can be skipped.
- Settings › Start-up and tray: launch at sign-in, start silently, close to tray, restore lighting at start.
- Settings › Updates: a refresh button that really checks again, clearer states (checking, downloading, verifying, preparing, ready to restart, failed, offline), and choices for the "update ready" notice and release notes.
- macOS (beta) builds of the app, with automatic updates.

### Changed
- Updates are checked shortly after every start, including silent start-ups.
- Each operating system has its own update feed, so a release that leaves out a beta platform never affects that platform's users.
- Release assets: the three installers, plus `update-*` packages used only by automatic updates. The portable ZIP is replaced by the installer's Portable option.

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
