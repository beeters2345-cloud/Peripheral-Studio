# Changelog

All notable changes to Peripheral Studio are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/). The release workflow copies a version's section
into its GitHub release notes and into the in-app "What's new" notice.

## [Unreleased]

### Added (mouse buttons and connections)
Not tested on a real mouse yet. Nothing is sent to a mouse until you assign something and press Apply.
- **Customize** for 43 Razer mice: click a button on the drawing and choose a key or combination, mouse button, wheel tilt, media, sensitivity, on-board profile, second layer, program or nothing. Assignments run in the mouse itself. 12 models use commands confirmed on that model; 31 are experimental and stay off until you allow them.
- Button profiles: several per mouse, duplicate, rename, import, export, and automatic use while a chosen program is in front.
- Razer Naga Pro: separate assignments for the 2, 6 and 12 button side plates. The fitted plate is read when the mouse reports it, and can always be chosen by hand.
- Moving the left click asks for confirmation and undoes itself after 15 seconds without one. **Restore mouse buttons** is in the tray menu and can have a global shortcut.
- One card per device, whether it is connected by cable, receiver or Bluetooth. When nothing proves that a new connection is a mouse you already have, the app asks once.
- **Connections** page: rename, link, unlink, merge, forget, and undo with both configurations restored.
- Sensitivity stages, polling rate, sleep timer and low battery level where the commands are known, for all connections or one. What a connection cannot set is kept and applied over one that can.
- A lighting brightness limit per connection.

### Added (interface)
- Settings › **Appearance**: turn interface animations on or off, choose Minimal, Standard or Enhanced, and follow the Windows animation setting. Changes apply at once and never affect the lighting of your devices.
- One motion system for the whole app: pages, tabs, menus, dialogs, panels and selections move with the same timing, can be interrupted at any point, and stand still when nothing changes.
- Studio › **Global shortcuts**: key combinations for next profile, previous profile, pause lighting and open Peripheral Studio (Windows). None is assigned until you choose one, and a combination another program already uses is reported.
- Drop-down lists use the app's own design and work fully from the keyboard.
- "Test this device" can open a public report form on GitHub with your report on the clipboard. You read it, paste it and submit it yourself; the app uploads nothing.

### Changed (interface)
- Layers in Chroma Studio show where they will land while you drag them. Scrollbars are dark and slim everywhere. Secondary text is easier to read.
- After five minutes hidden in the tray, the window gives its memory back. Lighting carries on; opening the window again takes about a second.
- Corsair, Logitech and other keyboards with long updates animate more smoothly: the frame time now counts from the start of an update instead of its end.

### Fixed (interface)
- AULA F75: a keyboard that an earlier version had left in empty per-key mode gets the effect saved in your profile back when Sync is turned off, instead of going dark.
- The "has been updated" message no longer describes an older version when it was not opened in time.
- Switching a profile from the tray menu now also changes the open page; before, the page kept showing the old profile and could save over the new one.
- Pausing an effect and then leaving the page no longer leaves the effect frozen.
- The desk's side panel no longer scrolls sideways in small windows.

### Added (hardware support, Latest Release only)
Everything in this section is experimental: it was tested with simulated devices only, is off by default and sends nothing until you turn on Sync for the device. The Stable version recognises these models but does not control them.
- Lighting for 160 more models from ASUS, Corsair, Logitech, SteelSeries, HyperX, Roccat, EVGA and Cooler Master, with the same effects, Chroma Studio, calibration and desk as the devices already supported.
- 55 more Razer products, including 36 Blade laptops.
- Devices with the standard lighting interface (HID LampArray, the one behind Windows Dynamic Lighting), including built-in laptop lighting. The device describes its own lights and Peripheral Studio draws them where it says they are.
- Laptop lighting controllers: per-key lighting on Lenovo Legion laptops with Spectrum lighting, MSI laptops with the SteelSeries per-key keyboard (1038:113A), and the four zones of the Dell G5 SE 5505 and G15 5511, 5520 and 5530. The laptop is asked what it has before anything is lit; commands that store something are blocked.
- Settings › Hardware tests: Peripheral Studio can ask a Logitech, ASUS or Corsair wireless receiver which devices are paired with it. The question is read-only and is sent only if you allow it. Lighting over these receivers is not available yet.
- "Test this device" on the Lighting page of untested models: lights one light at a time, asks what you see, and writes a report you can read, save and share. Nothing is uploaded, and the report holds no serial number, name or folder.

### Changed (hardware support)
- Keyboard layout: about 95 keyboard models can be drawn as ISO, and many also as ABNT2 (Brazilian) or JIS (Japanese), with the lights of the extra keys.
- The Overview page says how a device's drawing and light positions are known: checked on the device, reported by it, from documentation, or estimated.
- Devices show how far their support has been proven: tested, tested by owners, not yet tested, or recognised only.
- About 850 more USB devices are shown by name when they do not report one themselves.
- A device connected by cable and by its receiver or Bluetooth at the same time is listed once. If you own two of the same model, "I have two" on the device's page lists both; serial numbers and the number of connections are used where they tell them apart.
- The device database is read one entry at a time when a device is found, instead of all at once.

### Fixed (lighting output)
- AULA F75: turning Sync off now gives the keyboard its own effect back; before, it kept the per-key mode Peripheral Studio had switched on.
- AULA F75: an interrupted start of live lighting could lose track of the keyboard's own effect, so it was not restored later.
- A Razer or Bloody device that stopped answering slowed down the other devices of its brand.
- Choosing another model for a device kept driving it with the old model's lights until it was reconnected.
- Closing the app waits until every device has been given back (up to 2.5 s) instead of always 0.8 s.
- Settings are saved in one step, and a damaged settings file is kept as `settings.damaged.json` instead of being overwritten.
- The Backslash key of the Corsair K100 is lit.

### Fixed (privacy)
- The list of community packages is downloaded only after you open the Community tab or have a package installed; before, it was downloaded each time the window opened. Settings › General now names both uses of the internet.

### Fixed (hardware support)
- The Calibration tab of keyboards, mice and mousepads now has the calibration controls; before, they were only on the Lighting tab.
- Light layout of six Razer models: Basilisk V3 35K, Basilisk V3 Pro 35K Phantom Green Edition, Huntsman V3 Pro TKL White, Mamba Wireless, Mouse Dock Pro and Naga V2 Pro.
- The "Identify lighting zones" dialog was narrower than its content.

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

## [0.4.0-alpha.6] - 2026-12-26

**Alpha 0.4.0-alpha.6** — an experimental build: new features and hardware drivers that may be unfinished or unstable. Changes since v0.4.0-alpha.5. Installed copies on the Latest Release channel update to it automatically; Stable users are not offered it.

### Newly supported hardware
- Document mouse buttons, device identity and the first hardware test (4097e6c)
- Add the mouse button editor, link dialog and Connections page (36678ae)
- Connect button assignments, settings and device identity to the app (55dd54c)

### UI improvements
- Add button remapping engine and physical device identity registry (05e8434)

### Other changes
- Document verified publication as a permanent rule and mouse buttons in the README (d4d36a3)
- Regenerate the device data after the side plate note (0fabd0e)
- Test the one-card rule, kept answers and the editor's catalogue (8349448)

### Details (CHANGELOG, unreleased)
#### Added (mouse buttons and connections)
Not tested on a real mouse yet. Nothing is sent to a mouse until you assign something and press Apply.
- **Customize** for 43 Razer mice: click a button on the drawing and choose a key or combination, mouse button, wheel tilt, media, sensitivity, on-board profile, second layer, program or nothing. Assignments run in the mouse itself. 12 models use commands confirmed on that model; 31 are experimental and stay off until you allow them.
- Button profiles: several per mouse, duplicate, rename, import, export, and automatic use while a chosen program is in front.
- Razer Naga Pro: separate assignments for the 2, 6 and 12 button side plates. The fitted plate is read when the mouse reports it, and can always be chosen by hand.
- Moving the left click asks for confirmation and undoes itself after 15 seconds without one. **Restore mouse buttons** is in the tray menu and can have a global shortcut.
- One card per device, whether it is connected by cable, receiver or Bluetooth. When nothing proves that a new connection is a mouse you already have, the app asks once.
- **Connections** page: rename, link, unlink, merge, forget, and undo with both configurations restored.
- Sensitivity stages, polling rate, sleep timer and low battery level where the commands are known, for all connections or one. What a connection cannot set is kept and applied over one that can.
- A lighting brightness limit per connection.

#### Added (interface)
- Settings › **Appearance**: turn interface animations on or off, choose Minimal, Standard or Enhanced, and follow the Windows animation setting. Changes apply at once and never affect the lighting of your devices.
- One motion system for the whole app: pages, tabs, menus, dialogs, panels and selections move with the same timing, can be interrupted at any point, and stand still when nothing changes.
- Studio › **Global shortcuts**: key combinations for next profile, previous profile, pause lighting and open Peripheral Studio (Windows). None is assigned until you choose one, and a combination another program already uses is reported.
- Drop-down lists use the app's own design and work fully from the keyboard.
- "Test this device" can open a public report form on GitHub with your report on the clipboard. You read it, paste it and submit it yourself; the app uploads nothing.

#### Changed (interface)
- Layers in Chroma Studio show where they will land while you drag them. Scrollbars are dark and slim everywhere. Secondary text is easier to read.
- After five minutes hidden in the tray, the window gives its memory back. Lighting carries on; opening the window again takes about a second.
- Corsair, Logitech and other keyboards with long updates animate more smoothly: the frame time now counts from the start of an update instead of its end.

#### Fixed (interface)
- AULA F75: a keyboard that an earlier version had left in empty per-key mode gets the effect saved in your profile back when Sync is turned off, instead of going dark.
- The "has been updated" message no longer describes an older version when it was not opened in time.
- Switching a profile from the tray menu now also changes the open page; before, the page kept showing the old profile and could save over the new one.
- Pausing an effect and then leaving the page no longer leaves the effect frozen.
- The desk's side panel no longer scrolls sideways in small windows.

#### Added (hardware support, Latest Release only)
Everything in this section is experimental: it was tested with simulated devices only, is off by default and sends nothing until you turn on Sync for the device. The Stable version recognises these models but does not control them.
- Lighting for 160 more models from ASUS, Corsair, Logitech, SteelSeries, HyperX, Roccat, EVGA and Cooler Master, with the same effects, Chroma Studio, calibration and desk as the devices already supported.
- 55 more Razer products, including 36 Blade laptops.
- Devices with the standard lighting interface (HID LampArray, the one behind Windows Dynamic Lighting), including built-in laptop lighting. The device describes its own lights and Peripheral Studio draws them where it says they are.
- Laptop lighting controllers: per-key lighting on Lenovo Legion laptops with Spectrum lighting, MSI laptops with the SteelSeries per-key keyboard (1038:113A), and the four zones of the Dell G5 SE 5505 and G15 5511, 5520 and 5530. The laptop is asked what it has before anything is lit; commands that store something are blocked.
- Settings › Hardware tests: Peripheral Studio can ask a Logitech, ASUS or Corsair wireless receiver which devices are paired with it. The question is read-only and is sent only if you allow it. Lighting over these receivers is not available yet.
- "Test this device" on the Lighting page of untested models: lights one light at a time, asks what you see, and writes a report you can read, save and share. Nothing is uploaded, and the report holds no serial number, name or folder.

#### Changed (hardware support)
- Keyboard layout: about 95 keyboard models can be drawn as ISO, and many also as ABNT2 (Brazilian) or JIS (Japanese), with the lights of the extra keys.
- The Overview page says how a device's drawing and light positions are known: checked on the device, reported by it, from documentation, or estimated.
- Devices show how far their support has been proven: tested, tested by owners, not yet tested, or recognised only.
- About 850 more USB devices are shown by name when they do not report one themselves.
- A device connected by cable and by its receiver or Bluetooth at the same time is listed once. If you own two of the same model, "I have two" on the device's page lists both; serial numbers and the number of connections are used where they tell them apart.
- The device database is read one entry at a time when a device is found, instead of all at once.

#### Fixed (lighting output)
- AULA F75: turning Sync off now gives the keyboard its own effect back; before, it kept the per-key mode Peripheral Studio had switched on.
- AULA F75: an interrupted start of live lighting could lose track of the keyboard's own effect, so it was not restored later.
- A Razer or Bloody device that stopped answering slowed down the other devices of its brand.
- Choosing another model for a device kept driving it with the old model's lights until it was reconnected.
- Closing the app waits until every device has been given back (up to 2.5 s) instead of always 0.8 s.
- Settings are saved in one step, and a damaged settings file is kept as `settings.damaged.json` instead of being overwritten.
- The Backslash key of the Corsair K100 is lit.

#### Fixed (privacy)
- The list of community packages is downloaded only after you open the Community tab or have a package installed; before, it was downloaded each time the window opened. Settings › General now names both uses of the internet.

#### Fixed (hardware support)
- The Calibration tab of keyboards, mice and mousepads now has the calibration controls; before, they were only on the Lighting tab.
- Light layout of six Razer models: Basilisk V3 35K, Basilisk V3 Pro 35K Phantom Green Edition, Huntsman V3 Pro TKL White, Mamba Wireless, Mouse Dock Pro and Naga V2 Pro.
- The "Identify lighting zones" dialog was narrower than its content.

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
- Not yet tested on the device: 160 models: Corsair 56, ASUS 32, Logitech 26, SteelSeries 20, HyperX 17, Roccat 6, EVGA 2, Cooler Master 1 (Shared direct-colour drivers): Implemented, simulated only, Latest Release only.
- Not yet tested on the device: 55 models, 36 of them Blade laptops (Razer additions): Implemented, simulated only, Latest Release only.
- Not yet tested on the device: Any device with the standard lighting interface (HID LampArray): Implemented, simulated only, Latest Release only.
- Not yet tested on the device: Lenovo Legion Spectrum (048D:C1xx-CFxx), MSI per-key (1038:113A), Dell G5 SE 5505, G15 5511, 5520, 5530 (Laptop controllers): Implemented, simulated only, Latest Release only.
- Not yet tested on the device: Logitech Unifying, Lightspeed and Bolt; ASUS OMNI; Corsair Slipstream (Receiver queries): Names paired devices, no lighting; simulated only.

### Known issues and remaining limitations
- Alpha builds are experimental: report problems with Settings › Diagnostics › Copy report.
- Lighting over shared receivers: waits until one real receiver of the brand has answered the query
- Acer, HP OMEN, Lenovo four-zone, other MSI and other Alienware laptops without a LampArray interface: it is not established whether the command is stored, or only one source describes it. Each needs one owner's laptop
- Ten Razer grid sizes: the sources disagree (`research/readiness/definition-corrections.md` in the research folder)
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
