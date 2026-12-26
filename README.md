<div align="center">

<img src="app/src-tauri/icons/128x128@2x.png" width="96" alt="Peripheral Studio logo">

# Peripheral Studio

**Open-source lighting and device control for gaming peripherals.**
One monochrome, Synapse-style app for keyboards, mice and laptop backlights from different brands.

[Download](#download-peripheral-studio) ·
[Changelog](CHANGELOG.md) ·
[Supported devices](docs/hardware-compatibility.md) ·
[Build from source](docs/building.md) ·
[Contribute](CONTRIBUTING.md)

![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-white?style=flat-square&labelColor=111)
![Linux](https://img.shields.io/badge/Linux-beta-white?style=flat-square&labelColor=111)
![macOS](https://img.shields.io/badge/macOS-beta-white?style=flat-square&labelColor=111)
![License](https://img.shields.io/badge/license-Apache--2.0-white?style=flat-square&labelColor=111)

</div>

---

<p align="center">
  <img src="docs/images/dashboard.jpg" width="49%" alt="Dashboard with the connected devices">
  <img src="docs/images/chroma-studio.jpg" width="49%" alt="Chroma Studio with the AULA F75">
</p>
<p align="center"><sub>Screenshots from the app's built-in demo mode, which shows simulated devices.</sub></p>

## Download Peripheral Studio

| | Download | For |
|---|---|---|
| **Windows** — Recommended | **[PeripheralStudio-Setup.exe](https://github.com/beeters2345-cloud/Peripheral-Studio/releases/latest/download/PeripheralStudio-Setup.exe)** | Windows 10 and 11, 64-bit |
| **Linux** — Beta | [PeripheralStudio.deb](https://github.com/beeters2345-cloud/Peripheral-Studio/releases/latest/download/PeripheralStudio.deb) | Ubuntu 22.04+, Linux Mint 21+, Debian 12+; 64-bit x86 |
| **macOS** — Beta | [PeripheralStudio.dmg](https://github.com/beeters2345-cloud/Peripheral-Studio/releases/latest/download/PeripheralStudio.dmg) | macOS 11+, Apple silicon and Intel |

- **Windows:** open the file and follow the installer. Windows may show "Windows protected your PC" because the installer is not code-signed yet: choose **More info › Run anyway**.
- **Linux:** open the file with your software installer, or run `sudo apt install ./PeripheralStudio.deb`.
- **macOS:** open the file and drag Peripheral Studio into Applications. The app is not notarised yet, so the first time approve it in **System Settings › Privacy & Security › Open Anyway**.

Peripheral Studio then updates itself. Your devices, lighting profiles, calibration and settings are kept. To uninstall on Windows, use **Settings › Apps** (or run the installer again).

### Stable, Beta and Alpha

The table above is the **Stable** release. Two earlier channels are available for people who want new features and hardware support first:

| Channel | Stability | What you get | Download |
|---|---|---|---|
| **Stable** | Recommended | Fully tested releases for everyday use | [Download Stable](https://github.com/beeters2345-cloud/Peripheral-Studio/releases/latest) |
| **Beta** | Early access | Upcoming features, improvements and hardware support before their stable release; some bugs may be present | [Download Beta](https://beeters2345-cloud.github.io/Peripheral-Studio/#beta) |
| **Alpha** | Experimental | The newest builds, unfinished features and experimental hardware drivers; may be unstable | [Download Alpha](https://beeters2345-cloud.github.io/Peripheral-Studio/#alpha) |

The [downloads page](https://beeters2345-cloud.github.io/Peripheral-Studio/) shows the latest version of each channel with its date, Windows installer, release notes, known issues and earlier versions. In the app, **Settings › Updates › Release channel** offers two choices: **Stable** (fully tested releases only) or **Latest Release** (the newest version published, whether alpha, beta or stable). A beta or alpha installed from the downloads page starts on Latest Release; you can switch to Stable at any time.

All versions are on the [Releases page](https://github.com/beeters2345-cloud/Peripheral-Studio/releases). More detail is in [docs/installing.md](docs/installing.md).

## Make your device work with Peripheral Studio

Peripheral Studio has a **community ecosystem**: anyone can add support for a device, draw a layout, write an RGB effect or share a lighting profile, and everyone gets it from the app's **Community** tab without waiting for an app release.

You do not need to be a programmer. Open **Community › Create** in the app (or the [prompt generator on the website](https://beeters2345-cloud.github.io/Peripheral-Studio/community/#create)), pick what you want to make, and copy the generated prompt into an AI coding assistant such as Claude Code. The prompt walks the assistant through research, building, testing and submitting, and makes it ask you before anything is installed or published. In the app it fills in your connected device's details for you.

| I want to… | Prompt | Guide |
|---|---|---|
| Add support for my keyboard, mouse or other device | [device-compatibility](community-kit/prompts/device-compatibility.md) | [Devices](community-kit/docs/devices.md) |
| Create an RGB effect | [rgb-effect](community-kit/prompts/rgb-effect.md) | [PSFX effects](community-kit/docs/effects.md) |
| Draw a device layout (ISO, JIS, mouse, mousepad) | [device-layout](community-kit/prompts/device-layout.md) | [Layouts](community-kit/docs/layouts.md) |
| Share a lighting profile or desk | [lighting-profile](community-kit/prompts/lighting-profile.md) | [Profiles](community-kit/docs/profiles.md) |
| Fix or improve a device that already works | [device-improvement](community-kit/prompts/device-improvement.md) | [Devices](community-kit/docs/devices.md) |
| Propose an integration | [integration](community-kit/prompts/integration.md) | [Integrations](community-kit/docs/integrations.md) |
| Contribute to the app itself | [core-feature](community-kit/prompts/core-feature.md) | [CONTRIBUTING.md](CONTRIBUTING.md) |

Packages live in the [Peripheral-Studio-Community](https://github.com/beeters2345-cloud/Peripheral-Studio-Community) repository, are checked automatically on every pull request, and are data and sandboxed effects only: they cannot run programs, read your files, use the network or write to devices. See the [community kit](community-kit/README.md) and the [security model](community-kit/docs/security.md).

## What it does

| | |
|---|---|
| **Lighting** | Hardware effects, per-key colours, brightness and speed. Live software effects such as static, breathing, spectrum, wave, reactive and more. |
| **Chroma Studio** | Layered effects you can paint across devices, and desk scenes that span your whole setup. |
| **Ambient Awareness** | Lighting that follows what is on your screen. On a single-colour backlight it follows how bright the screen is. *(Windows)* |
| **Audio reactive** | Audio meter and visualiser effects driven by what your PC is playing. *(Windows)* |
| **Mouse buttons** | Assign keys, combinations, media, sensitivity and more to the buttons of 43 Razer mice, with profiles per program. *(Alpha, not tested on a real mouse yet)* |
| **One card per device** | A device used by cable, receiver or Bluetooth is one device with one set of settings; link, merge or undo on the Connections page. *(Alpha)* |
| **Calibration** | Colour calibration per device, and adaptive calibration per lighting zone for LEDs that misbehave at some colours. |
| **Automatic updates** | Updates download in the background, are verified with a signature, and install when you choose Restart now. |

Peripheral Studio has no account and stores everything on your computer. It uses the internet for the update check, which reads release information from GitHub, and for the Community tab, which downloads the package list from GitHub once you have opened it.

## Supported devices

| Device | Status | Notes |
|---|---|---|
| AULA F75 (wired) | **Supported** | Hardware effects, per-key colours, live streaming. Verified on hardware. |
| Razer Naga Pro (wired) | **Supported** | Live lighting for the logo, scroll wheel and side panel. Verified on hardware. Wireless use is not verified. |
| ASUS TUF Gaming A14 keyboard (FA401W) | **Supported** | Single-zone white backlight with four levels. Verified on hardware. |

### Experimental support (Latest Release only)

The alpha versions also control more devices. This support was built from documented protocols and tested with **simulated devices only**: nobody has confirmed it on the real product yet (one AULA F75 Max lit up in an early test, too slowly; it was changed since). It is off by default, and nothing is sent to such a device until you turn on Sync for it.

| Brand | What is covered |
|---|---|
| Razer | Keyboards, keypads, mice, mousepads, docks and Blade laptops |
| ASUS | ROG and TUF keyboards and mice |
| AULA | F75 Max, F87, F87 Pro, F99, F99 Pro, F108 and H108 key lighting (never their screens) |
| Logitech, Corsair, SteelSeries, HyperX, Roccat, EVGA, Cooler Master, A4Tech Bloody | Selected wired models |
| Laptops | Lenovo Legion (Spectrum), MSI per-key SteelSeries keyboards, four Dell G models, and any laptop with the standard Windows Dynamic Lighting interface |

Each model page says whether its support is verified, experimental or recognition only. [docs/hardware-compatibility.md](docs/hardware-compatibility.md) lists every model: 3 verified, 354 experimental, 29 with partial support and 5 recognised only. If you own one of the experimental devices, **Test this device** on its Lighting page takes about two minutes and writes a report you can share.

Acer, HP OMEN, Lenovo four-zone and most Alienware laptops are recognised at most, unless they offer the Windows Dynamic Lighting interface. Lighting through shared wireless receivers is not available yet.

All hardware verification so far was done on Windows on the maintainer's own devices. Linux device support has not been verified on hardware yet. Details, and what is not implemented, are in [docs/hardware-compatibility.md](docs/hardware-compatibility.md).

## Supported systems

| System | Status |
|---|---|
| Windows 11, Windows 10 (64-bit) | **Primary platform** |
| Linux x86-64 (Ubuntu, Linux Mint, Debian) | **Beta**: lighting control only. Ambient Awareness and audio effects are not available yet. See [docs/linux.md](docs/linux.md). |
| macOS 11 or later (Apple silicon and Intel) | **Beta**: the app builds and installs, but no peripheral has been tested on a Mac yet. |

## Appearance and shortcuts

Settings › Appearance turns interface animations on or off, sets how strong they are (Minimal, Standard or Enhanced) and can follow the Windows animation setting. This never changes the lighting of your devices. Studio › Global shortcuts sets key combinations for the next and previous profile, pausing the lighting and opening the app *(Windows)*; none is assigned at first.

## Start-up and tray

Peripheral Studio starts silently when you sign in (no window), restores your lighting, and waits in the tray. Closing the window keeps it running in the tray; **Exit Peripheral Studio** in the tray menu stops it. Both can be changed in Settings › Start-up and tray.

## Updates

Installed copies check GitHub Releases shortly after every start (including silent start-ups at sign-in) and every six hours. A new version downloads in the background and is verified against the project's signing key. Then **Update ready** appears with **Restart Now**, **Later** and **View Changes**. After you choose Later, the update installs when you next quit from the tray. Your settings, profiles and calibrations are backed up before every update and are never reset.

Settings › Updates shows the version, the channel (Stable or Latest Release), the update history, and a button to check now. On the Stable channel you are offered stable releases only; on Latest Release you are offered the newest version published, whether alpha, beta or stable. Nothing is ever downgraded automatically. More detail is in [docs/updates.md](docs/updates.md).

## Known limitations

- Linux is a beta. Ambient Awareness, audio-reactive effects and reactive key effects are not available there yet.
- Buttons can be assigned on 43 Razer mice (12 with confirmed commands, 31 experimental); none has been tested on a real mouse yet. Keyboard remapping and macros are not implemented. Sensitivity, polling rate and power settings work on some mice only.
- Most drawings of experimental devices are estimates, and so are their light positions.
- The Windows installer has no Authenticode signature yet (SmartScreen warning), and the macOS app is not notarised yet.
- macOS is a beta that has not been tested with any peripheral.
- Restoring an earlier version is not automatic: uninstall, then install the older version from the Releases page.
- Linux packages are for 64-bit x86 Debian-based systems only. macOS has not been tested on a real Mac.

## Troubleshooting

| Problem | What to do |
|---|---|
| A device is not listed | Use a supported connection (wired for the Naga Pro). Close other lighting software such as Synapse, the AULA app, Armoury Crate or OpenRGB; Peripheral Studio tells you when it detects one. |
| A device is listed but does not light up | Open **Settings › Hardware tests** and allow the device. Peripheral Studio sends nothing to a device until you allow it. |
| Linux: "Permission denied" | Install the udev rules ([docs/linux.md](docs/linux.md)), then unplug the device and plug it back in. |
| An update failed | Settings › Updates shows the reason and a **Retry** button. The current version keeps running unchanged. |

## Roadmap

- Linux: screen capture through the desktop portal (Wayland) and X11, PipeWire audio, and hardware verification.
- Keyboard remapping and macros; buttons, DPI and power settings for more devices.
- A community extension registry: device definitions, layouts, effects and presets. The [manifest format](docs/extensions/README.md) is already defined.
- Code-signed Windows installer.

## For developers

You need Rust (stable), Node.js 22 or newer and pnpm. Linux also needs the WebKitGTK development packages.

```sh
cd app
pnpm install
pnpm tauri dev          # run in development
```

Building the installers, the tests and the demo mode (`?demo`) are described in [docs/building.md](docs/building.md). Publishing a version is described in [docs/releasing.md](docs/releasing.md).

## Contributing

Bug reports, device captures and pull requests are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) first. Hardware changes have strict rules, because a wrong command can affect a real device.

Security problems: see [SECURITY.md](SECURITY.md).

## License

Apache License 2.0. See [LICENSE](LICENSE), [NOTICE](NOTICE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

AULA, Razer and ASUS are trademarks of their owners. Peripheral Studio is an independent project and is not affiliated with or endorsed by them.
