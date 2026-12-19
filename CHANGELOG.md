# Changelog

All notable changes to Peripheral Studio are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/). The release workflow copies a version's section
into its GitHub release notes and into the in-app "What's new" notice.

## [Unreleased]

### Added (community ecosystem)
- A **Community** tab: browse community device support, layouts, RGB effects and lighting profiles from the community registry, with search, filters, verification levels, package pages, live effect previews (no device is touched), version history and rollback.
- Community packages install, update, roll back, disable and uninstall without restarting. Every file is checked against the registry's size and SHA-256 before install; new permissions always need your approval, and automatic package updates (off by default) never approve them for you. Removing a package never changes your own profiles, desks or calibration.
- **PSFX community effects**: a small sandboxed effect language. Effects adapt to any keyboard layout, mouse, mousepad and the shared desk, and their settings (numbers, colours, palettes, choices, toggles) appear as normal controls in Chroma Studio and on the desk.
- Connected devices without lighting control are matched to community packages by USB id, with "Create support for this device" when there is none.
- **Community › Create**: an AI prompt generator ("What would you like to create?") with seven prompts (device support, RGB effect, layout, lighting profile, device improvement, integration, core feature). It fills in a connected device's details, strips serial numbers and personal paths, and works offline.
- Developer tools: import and validate a local package (labelled Development), an effect playground, and Submit, which exports a package for upload to the community repository from your own GitHub account (the app never asks for a password or token).
- The community kit (`community-kit/`), the community repository with automatic validation and a registry rebuilt after every merge, and a Community page on the website.

### Not yet available
- Integrations: shown as planned only. Community packages cannot run code, so integrations wait for a sandbox.

### Changed (release channels)
- Settings › Updates › Release channel now offers two choices: **Stable** (fully tested releases only) and **Latest Release** (the newest version published, whether alpha, beta or stable, chosen by semantic version). GitHub still publishes stable, beta and alpha releases; the installed version shows its Alpha or Beta badge.
- Existing preferences move over automatically: Stable stays Stable, Alpha becomes Latest Release, and Beta becomes Latest Release after a one-time notice that alphas are now included, with the option to choose Stable (until you answer, only betas and stable releases are offered). Settings, profiles and calibration are unchanged.
- Choosing Latest Release asks for confirmation. Choosing Stable on a beta or alpha offers to install the latest Stable version, even when that is older; it is never installed without your confirmation, and your settings are backed up first.
- The downloads page reads every page of GitHub's release list, so older stable releases stay listed after many pre-releases.

### Fixed (RGB performance)
- AULA F75 Max: animations were slow, jerky and uneven. A frame offered while the keyboard was still within its frame time was treated as sent and thrown away, and the frame time was counted from the end of the previous write instead of its start, so the keyboard showed about one frame every 150 ms. Frames are now kept until the keyboard is ready and paced start to start: about 14 frames per second at even steps (measured on a simulated link with the reference driver's timings; the keyboard itself still needs a re-test).
- Lower background CPU use: a device's output thread now sleeps until a new frame is ready instead of checking every millisecond (the Naga Pro's output thread used 1.6 % of a CPU core in the tray on 0.4.0-alpha.1).
- Devices whose writes take longer than their protocol's frame time are now rendered at the pace they take frames, so each frame moves the animation the same amount (no 50-50-100 ms steps).

### Added
- Settings › Diagnostics › each device: a "Lighting link" line with frames per second, write time, frames replaced by newer ones, failed writes and the last write error.
- An Alpha release channel (Settings › Updates): experimental builds, offered together with newer betas and stable releases. Beta users are never offered alphas; Stable users only stable releases.
- Installing a beta or alpha from GitHub keeps that copy on its channel, so the next one arrives automatically.
- A note in Settings › Updates when the installed build is newer than anything on the chosen channel (no automatic downgrade; how to go back).
- A downloads page with Stable, Beta and Alpha side by side.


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

## [0.4.0-alpha.4] - 2026-12-19

**Alpha 0.4.0-alpha.4** — an experimental build: new features and hardware drivers that may be unfinished or unstable. Changes since v0.4.0-alpha.3. Installed copies on the Alpha channel update to it automatically; Beta and Stable users are not offered it.

### Other changes
- Simplify release channels to Stable and Latest Release (45e27ef)

### Details (CHANGELOG, unreleased)
#### Added (community ecosystem)
- A **Community** tab: browse community device support, layouts, RGB effects and lighting profiles from the community registry, with search, filters, verification levels, package pages, live effect previews (no device is touched), version history and rollback.
- Community packages install, update, roll back, disable and uninstall without restarting. Every file is checked against the registry's size and SHA-256 before install; new permissions always need your approval, and automatic package updates (off by default) never approve them for you. Removing a package never changes your own profiles, desks or calibration.
- **PSFX community effects**: a small sandboxed effect language. Effects adapt to any keyboard layout, mouse, mousepad and the shared desk, and their settings (numbers, colours, palettes, choices, toggles) appear as normal controls in Chroma Studio and on the desk.
- Connected devices without lighting control are matched to community packages by USB id, with "Create support for this device" when there is none.
- **Community › Create**: an AI prompt generator ("What would you like to create?") with seven prompts (device support, RGB effect, layout, lighting profile, device improvement, integration, core feature). It fills in a connected device's details, strips serial numbers and personal paths, and works offline.
- Developer tools: import and validate a local package (labelled Development), an effect playground, and Submit, which exports a package for upload to the community repository from your own GitHub account (the app never asks for a password or token).
- The community kit (`community-kit/`), the community repository with automatic validation and a registry rebuilt after every merge, and a Community page on the website.

#### Not yet available
- Integrations: shown as planned only. Community packages cannot run code, so integrations wait for a sandbox.

#### Changed (release channels)
- Settings › Updates › Release channel now offers two choices: **Stable** (fully tested releases only) and **Latest Release** (the newest version published, whether alpha, beta or stable, chosen by semantic version). GitHub still publishes stable, beta and alpha releases; the installed version shows its Alpha or Beta badge.
- Existing preferences move over automatically: Stable stays Stable, Alpha becomes Latest Release, and Beta becomes Latest Release after a one-time notice that alphas are now included, with the option to choose Stable (until you answer, only betas and stable releases are offered). Settings, profiles and calibration are unchanged.
- Choosing Latest Release asks for confirmation. Choosing Stable on a beta or alpha offers to install the latest Stable version, even when that is older; it is never installed without your confirmation, and your settings are backed up first.
- The downloads page reads every page of GitHub's release list, so older stable releases stay listed after many pre-releases.

#### Fixed (RGB performance)
- AULA F75 Max: animations were slow, jerky and uneven. A frame offered while the keyboard was still within its frame time was treated as sent and thrown away, and the frame time was counted from the end of the previous write instead of its start, so the keyboard showed about one frame every 150 ms. Frames are now kept until the keyboard is ready and paced start to start: about 14 frames per second at even steps (measured on a simulated link with the reference driver's timings; the keyboard itself still needs a re-test).
- Lower background CPU use: a device's output thread now sleeps until a new frame is ready instead of checking every millisecond (the Naga Pro's output thread used 1.6 % of a CPU core in the tray on 0.4.0-alpha.1).
- Devices whose writes take longer than their protocol's frame time are now rendered at the pace they take frames, so each frame moves the animation the same amount (no 50-50-100 ms steps).

#### Added
- Settings › Diagnostics › each device: a "Lighting link" line with frames per second, write time, frames replaced by newer ones, failed writes and the last write error.
- An Alpha release channel (Settings › Updates): experimental builds, offered together with newer betas and stable releases. Beta users are never offered alphas; Stable users only stable releases.
- Installing a beta or alpha from GitHub keeps that copy on its channel, so the next one arrives automatically.
- A note in Settings › Updates when the installed build is newer than anything on the chosen channel (no automatic downgrade; how to go back).
- A downloads page with Stable, Beta and Alpha side by side.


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
- Not yet tested on the device: F75 Max (AULA SONiX): Partial: lights respond on the device, but frames were slow and uneven (tested 2026-12-19); pacing fixed in 0.4.0-alpha, re-test pending.
- Not yet tested on the device: W60 Pro, W70 Max, W90 Max, W90 Pro, W95 Max, MP-50RS (Bloody direct colour): Implemented, unverified.

### Known issues and remaining limitations
- Alpha builds are experimental: report problems with Settings › Diagnostics › Copy report.
- Bloody J90S, W60 Max (09DA:7966 / 09DA:704E): no public protocol or LED map
- Bloody single-colour generation (A70 class): documented only under a non-commercial licence
- EPOMAKER keyboards: no public protocol
- AULA F108 Pro, F98 Pro, S75 Pro: no live frame or LED map published
- AULA wireless (3554:FA09 receiver) control: not documented
- Wooting 80HE (31E3:1400): the official SDK (MPL-2.0) documents the protocol; not implemented yet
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
