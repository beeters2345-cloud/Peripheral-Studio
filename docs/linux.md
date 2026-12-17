# Linux (beta)

Linux support is a **beta**. The app is the same as on Windows, with the same interface, profiles and update system, but some features are not available yet. Nothing in this document has been verified on hardware under Linux.

## Install

| Distribution | Package |
|---|---|
| Any supported distribution | Run `PeripheralStudio.run` (allow it to run first: right-click › Properties › Permissions, or `sh PeripheralStudio.run`). It recommends the DEB, RPM or AppImage for your system and installs it. See [installing.md](installing.md). |

The DEB and RPM packages depend on WebKitGTK 4.1 and libayatana-appindicator (for the tray icon). They also install the udev rules described below.

## Device access (udev)

Peripheral Studio never needs to run as root. Access to the supported devices comes from `/usr/lib/udev/rules.d/70-peripheral-studio.rules`. It tags only the listed devices (AULA F75 and its receiver, Razer Naga Pro and its receiver) with `uaccess`, so only the user at the computer gets access, and only to those devices.

**AppImage users:** the installer offers *Allow access to supported peripherals*, which installs the rule with one password prompt. To install it by hand instead:

```sh
sudo install -m 644 70-peripheral-studio.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger
```

The file ships inside the AppImage (`./PeripheralStudio.AppImage --appimage-extract`, then `find squashfs-root -name 70-peripheral-studio.rules`) and is in this repository at `packaging/linux/`. Unplug the device and plug it back in afterwards.

**ASUS TUF A14 keyboard backlight:** no rule is needed. The level is set through systemd-logind (`SetBrightness` on `asus::kbd_backlight`), which the logged-in user may already use. The kernel's `asus-wmi` module must be loaded (it is on standard kernels). The keyboard's own breathing animation needs write access to `kbd_rgb_mode`, which is root-only. The app says so and leaves the mode alone instead of failing silently.

## Feature status

| Feature | Linux |
|---|---|
| Device detection and hot-plug | Implemented: hidraw, grouped per USB device |
| Lighting effects and Chroma Studio streaming | Implemented: same code as Windows |
| ASUS keyboard backlight levels | Implemented through logind |
| Settings, profiles, calibration | Implemented (`~/.config/PeripheralStudio`) |
| Automatic updates | AppImage updates itself. DEB/RPM install through your password prompt (pkexec). |
| Launch at startup, tray icon | Implemented (XDG autostart; tray needs libayatana-appindicator) |
| Ambient Awareness (screen capture) | **Not yet.** Planned: xdg-desktop-portal ScreenCast with PipeWire (Wayland) and X11 capture |
| Audio-reactive effects | **Not yet.** Planned: PipeWire/PulseAudio monitor capture |
| Reactive key effects | **Not yet.** Needs a keyboard event source without root access |

Unavailable features are shown with an explanation instead of failing.

## Why not OpenRGB or OpenRazer?

Both are GPL-licensed. Peripheral Studio is Apache-2.0, so their code is not used. Both use the same kernel interfaces (hidraw, sysfs) that Peripheral Studio uses directly. If you run OpenRazer's daemon, it may hold the Naga Pro. Stop it while using Peripheral Studio.
