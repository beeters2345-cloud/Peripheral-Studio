<div align="center">

<img src="app/src-tauri/icons/128x128@2x.png" width="96" alt="Peripheral Studio logo">

# Peripheral Studio

**Open-source lighting and device control for gaming peripherals.**
One monochrome, Synapse-style app for keyboards, mice and laptop backlights from different brands.

[Download](https://github.com/beeters2345-cloud/Peripheral-Studio/releases/latest) ·
[Changelog](CHANGELOG.md) ·
[Supported devices](docs/hardware-compatibility.md) ·
[Build from source](docs/building.md) ·
[Contribute](CONTRIBUTING.md)

![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-white?style=flat-square&labelColor=111)
![Linux](https://img.shields.io/badge/Linux-beta-white?style=flat-square&labelColor=111)
![License](https://img.shields.io/badge/license-Apache--2.0-white?style=flat-square&labelColor=111)

</div>

---

<p align="center">
  <img src="docs/images/dashboard.jpg" width="49%" alt="Dashboard with the connected devices">
  <img src="docs/images/updates.jpg" width="49%" alt="Settings, Updates">
</p>
<p align="center"><sub>Screenshots from the app's built-in demo mode, which shows simulated devices.</sub></p>

## What it does

| | |
|---|---|
| **Lighting** | Hardware effects, per-key colours, brightness and speed. Live software effects such as static, breathing, spectrum, wave, reactive and more. |
| **Chroma Studio** | Layered effects you can paint across devices, and desk scenes that span your whole setup. |
| **Ambient Awareness** | Lighting that follows what is on your screen. On a single-colour backlight it follows how bright the screen is. *(Windows)* |
| **Audio reactive** | Audio meter and visualiser effects driven by what your PC is playing. *(Windows)* |
| **Calibration** | Colour calibration per device, and adaptive calibration per lighting zone for LEDs that misbehave at some colours. |
| **Automatic updates** | Updates download in the background, are verified with a signature, and install when you choose Restart now. |

Peripheral Studio has no account and stores everything on your computer. Its only internet access is the update check, which reads release information from GitHub.

## Supported devices

| Device | Status | Notes |
|---|---|---|
| AULA F75 (wired) | **Supported** | Hardware effects, per-key colours, live streaming. Verified on hardware. |
| Razer Naga Pro (wired) | **Supported** | Live lighting for the logo, scroll wheel and side panel. Verified on hardware. Wireless use is not verified. |
| ASUS TUF Gaming A14 keyboard (FA401W) | **Supported** | Single-zone white backlight with four levels. Verified on hardware. |

All hardware verification so far was done on Windows on the maintainer's own devices. Linux device support has not been verified on hardware yet. Details, and what is not implemented, are in [docs/hardware-compatibility.md](docs/hardware-compatibility.md).

## Supported systems

| System | Status |
|---|---|
| Windows 11, Windows 10 (64-bit) | **Primary platform** |
| Linux x86-64 (Linux Mint, Ubuntu, Debian, Fedora) | **Beta**: lighting control only. Ambient Awareness and audio effects are not available yet. See [docs/linux.md](docs/linux.md). |
| macOS 11 or later (Apple silicon and Intel) | **Beta**: the app builds and installs, but no peripheral has been tested on a Mac yet. |

## Install

Download **one file** for your system from the [latest release](https://github.com/beeters2345-cloud/Peripheral-Studio/releases/latest), open it and follow the installer:

| System | Download |
|---|---|
| **Windows 10 and 11** | [`PeripheralStudio.exe`](https://github.com/beeters2345-cloud/Peripheral-Studio/releases/latest/download/PeripheralStudio.exe) |
| Linux, beta | [`PeripheralStudio.run`](https://github.com/beeters2345-cloud/Peripheral-Studio/releases/latest/download/PeripheralStudio.run) |
| macOS, beta | [`PeripheralStudio.dmg`](https://github.com/beeters2345-cloud/Peripheral-Studio/releases/latest/download/PeripheralStudio.dmg) |

The installer looks like the app. It offers only the methods that work on your computer: on Windows, Standard (for your user, no administrator rights), Custom or Portable; on Linux, a DEB, RPM or AppImage, whichever fits your distribution; on macOS, the Applications folder. It can also update, repair, modify or uninstall an existing copy. Everything is explained in [docs/installing.md](docs/installing.md).

The Windows installer is not code-signed yet, so SmartScreen may show "Windows protected your PC": choose **More info**, then **Run anyway**. On macOS, approve it once in System Settings › Privacy & Security. Each release lists SHA-256 checksums, and updates are always verified with the project's update signing key.

Peripheral Studio starts silently when you sign in (no window), restores your lighting, and waits in the tray. Closing the window keeps it running in the tray; **Exit Peripheral Studio** in the tray menu stops it.

## Updates

Installed copies check GitHub Releases shortly after every start (including silent start-ups at sign-in) and every six hours. A new version downloads in the background and is verified against the project's signing key. Then **Update ready** appears with **Restart Now**, **Later** and **View Changes**. After you choose Later, the update installs when you next quit from the tray. Your settings, profiles and calibrations are backed up before every update and are never reset.

Settings › Updates shows the version, the channel (Stable or Beta), the update history, and a button to check now. More detail is in [docs/updates.md](docs/updates.md).

## Build from source

You need Rust (stable), Node.js 22 or newer and pnpm. Linux also needs the WebKitGTK development packages.

```sh
cd app
pnpm install
pnpm tauri dev          # run in development
pnpm tauri build        # build installers into target/release/bundle
```

Full instructions, tests and the demo mode (`?demo`) are in [docs/building.md](docs/building.md).

## Known limitations

- Linux is a beta. Ambient Awareness, audio-reactive effects and reactive key effects are not available there yet.
- Key remapping, macros, DPI and power settings are not implemented yet.
- The Windows installer has no Authenticode signature yet (SmartScreen warning), and the macOS app is not notarised yet.
- macOS is a beta that has not been tested with any peripheral.
- Restoring an earlier version is not automatic: reinstall it from the Releases page.

## Troubleshooting

| Problem | What to do |
|---|---|
| A device is not listed | Use a supported connection (wired for the Naga Pro). Close other lighting software such as Synapse, the AULA app, Armoury Crate or OpenRGB; Peripheral Studio tells you when it detects one. |
| A device is listed but does not light up | Open **Settings › Hardware tests** and allow the device. Peripheral Studio sends nothing to a device until you allow it. |
| Linux: "Permission denied" | Install the udev rules ([docs/linux.md](docs/linux.md)), then unplug the device and plug it back in. |
| An update failed | Settings › Updates shows the reason and a **Retry** button. The current version keeps running unchanged. |

## Roadmap

- Linux: screen capture through the desktop portal (Wayland) and X11, PipeWire audio, and hardware verification.
- Key remapping, macros, DPI and power settings for the supported devices.
- A community extension registry: device definitions, layouts, effects and presets. The [manifest format](docs/extensions/README.md) is already defined.
- Code-signed Windows installer.

## Contributing

Bug reports, device captures and pull requests are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) first. Hardware changes have strict rules, because a wrong command can affect a real device.

Security problems: see [SECURITY.md](SECURITY.md).

## License

Apache License 2.0. See [LICENSE](LICENSE), [NOTICE](NOTICE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

AULA, Razer and ASUS are trademarks of their owners. Peripheral Studio is an independent project and is not affiliated with or endorsed by them.
