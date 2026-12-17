# Installing Peripheral Studio

Download **one file** for your system from the [latest release](https://github.com/beeters2345-cloud/Peripheral-Studio/releases/latest):

| System | Download | Status |
|---|---|---|
| Windows 10 and 11, 64-bit | `PeripheralStudio-Setup.exe` | **Recommended** |
| Ubuntu 22.04+, Linux Mint 21+, Debian 12+; 64-bit x86 | `PeripheralStudio.deb` | Beta |
| macOS 11 or later, Apple silicon and Intel | `PeripheralStudio.dmg` | Beta |

Nothing else is needed: no browser, terminal, Node.js, Python or other tool.

## Windows

Open `PeripheralStudio-Setup.exe`. The installer is part of Peripheral Studio, in the same design:

<p align="center">
  <img src="images/installer/1-welcome.png" width="32%" alt="Installer: welcome">
  <img src="images/installer/3-options.png" width="32%" alt="Installer: options">
  <img src="images/installer/4-progress.png" width="32%" alt="Installer: installing, with real progress">
</p>

1. **Welcome.** The version, your system, and the space it needs. **Install** continues.
2. **Location.** The folder, with the space required and available. The default is `%LOCALAPPDATA%\Peripheral Studio`: it installs for your user only, without administrator rights.
3. **Options.** Desktop shortcut, Start menu shortcut, start Peripheral Studio with Windows, and whether that start is silent (in the tray, without a window).
4. **Installing.** Each step as it really happens, with the percentage and sizes while files are written, the elapsed time, and a log under **Details**. **Cancel** works until files start to change. If anything fails, the message says what went wrong, and an earlier installation is left working.
5. **Done.** The installed version and folder. *Launch Peripheral Studio* is ticked; **Finish** closes the installer.

Run it again when Peripheral Studio is installed and it offers **Update** (or **Repair**), **Change options** and **Uninstall**. It never installs an older version over a newer one. Your settings, profiles, effects, calibration and Chroma Studio projects are never touched by an update or a repair.

The installer isn't code-signed yet, so SmartScreen may say *Windows protected your PC*. Choose **More info › Run anyway**.

If the Microsoft Edge WebView2 runtime is missing (some Windows 10 PCs), the installer asks, then downloads Microsoft's installer from microsoft.com, checks that Microsoft signed it, and installs it.

**Automatic updates** use the same installer: Peripheral Studio downloads it, verifies its signature, and starts it to update the installed copy. The installer then starts Peripheral Studio again.

For scripts and administrators:

```
PeripheralStudio-Setup.exe --silent [--dir <folder>] [--no-desktop-shortcut] [--no-menu-shortcut] [--no-startup] [--log <file>]
PeripheralStudio-Setup.exe --silent --modify [--no-desktop-shortcut] [--no-menu-shortcut] [--no-startup]
"%LOCALAPPDATA%\Peripheral Studio\uninstall.exe" --silent [--remove-data]
```

They exit with 0 on success.

## Linux (beta)

Open `PeripheralStudio.deb` with your software installer (Software Manager, Software, GDebi), or in a terminal:

```sh
sudo apt install ./PeripheralStudio.deb
```

The package is for 64-bit x86 (amd64) only. It installs the device-access rule (`70-peripheral-studio.rules`), which gives the person at the computer access to the supported devices only, so the app never needs to run as root. Updates are offered in the app and install through your password prompt. Remove it with your software manager or `sudo apt remove peripheral-studio`.

Ambient Awareness and audio-reactive effects aren't available on Linux yet. More detail is in [linux.md](linux.md).

## macOS (beta)

Open `PeripheralStudio.dmg` and drag **Peripheral Studio** onto **Applications**. It is one app that runs natively on Apple silicon and Intel.

The app isn't notarised by Apple yet. The first time, macOS says it can't check it for malicious software: open **System Settings › Privacy & Security** and choose **Open Anyway**. No peripheral has been tested on a Mac yet, and Ambient Awareness and audio-reactive effects are Windows-only for now. To uninstall, move the app to the Bin.

## Starting at sign-in

With *Start with Windows* (or Settings › Start-up and tray › *Launch at sign-in*) on, Peripheral Studio starts with your session using each system's own per-user mechanism:

| System | Mechanism |
|---|---|
| Windows | The `Run` key of your user (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`); no service and no administrator rights. It can be switched off in Task Manager › Startup apps. |
| Linux | An XDG autostart entry (`~/.config/autostart/Peripheral Studio.desktop`) |
| macOS | A per-user LaunchAgent (`~/Library/LaunchAgents/Peripheral Studio.plist`) |

A silent start shows no window, splash screen, taskbar button or notification, and doesn't take focus. Peripheral Studio starts its device service, restores your lighting and waits in the tray or menu bar. Opening it again (from a shortcut, the Start menu or the tray) brings up the window of the copy that is already running.

## Uninstalling

- **Windows:** Settings › Apps › Peripheral Studio › Uninstall, or run `PeripheralStudio-Setup.exe` and choose Uninstall.
- **Linux:** your software manager, or `sudo apt remove peripheral-studio`.
- **macOS:** move the app to the Bin.

Your settings are kept unless you tick *Also remove my settings* in the Windows uninstaller. They're stored separately from the program:

| System | Settings |
|---|---|
| Windows | `%APPDATA%\PeripheralStudio` |
| Linux, macOS | `~/.config/PeripheralStudio` |
