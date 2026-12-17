# Installing Peripheral Studio

Download **one file** for your system from the [latest release](https://github.com/beeters2345-cloud/Peripheral-Studio/releases/latest), open it, and follow the installer. It doesn't need a browser, a terminal, Node.js, Python or any other tool.

| Your system | Download | Status |
|---|---|---|
| Windows 10 and 11 (x64; ARM64 through Windows' x64 emulation) | `PeripheralStudio.exe` | Stable |
| Linux x64 (Linux Mint, Ubuntu, Debian, Fedora, openSUSE) | `PeripheralStudio.run` | Beta |
| macOS 11 Big Sur or later (Apple silicon and Intel) | `PeripheralStudio.dmg` | Beta |

The files whose names start with `update-` are what installed copies download for automatic updates. You don't need them.

## What the installer does

1. **Welcome.** Shows the version, your system and processor, whether this is a stable or beta platform, and the size on disk. **Install** does the recommended installation at once. **Customise installation** shows every choice.
2. **Installation type.** Shows only the methods that work on this computer. Any that don't work are greyed out, with the reason.
3. **Preferences.** You choose the folder (with the required and available space), shortcuts, start-up, and updates.
4. **Progress.** Each stage is listed as it really happens. A percentage, sizes, speed and time left appear only when they can be measured; otherwise you see the current operation and the elapsed time. **Show details** opens the full log. **Cancel** works until files start to change. If anything fails, the previous installation is put back.
5. **Done.** Shows the version and location. Click **Open Peripheral Studio**, or **Finish** to start it silently in the background.

If Peripheral Studio is already installed, the installer offers **Update**, **Repair**, **Modify**, **Reinstall** and **Uninstall** instead. It never installs an older version over a newer one. Your settings, profiles, effects, calibration and Chroma Studio projects are kept by every option. The only exception is **Uninstall** when you tick *Also remove my settings*.

### Recommended defaults

| Setting | Default |
|---|---|
| Launch Peripheral Studio when I sign in | On |
| Start silently in the background | On |
| Minimise to the tray when closed | On |
| Automatically restore my previous lighting profile | On |
| Automatically check for updates | On |
| Automatically download updates | On |
| Notify me when an update is ready | On |
| Show release notes after updating | On |
| Receive prerelease versions | Off |

## Windows

- **Standard** (recommended): installs for your user only, in `%LOCALAPPDATA%\Peripheral Studio`, without administrator rights. It adds Start menu and desktop shortcuts, starts at sign-in in the background, updates itself, and appears in **Settings › Apps**, where it can also be uninstalled.
- **Custom**: the same installation, with the folder and every option chosen by you.
- **Portable**: extracts the program into a folder you choose (for example a USB drive). Settings stay in its `data` folder. Nothing is registered with Windows, there's no start-up entry, and the copy never changes itself: it tells you when a new version is out. To update it, run the new `PeripheralStudio.exe`, choose Portable and pick the same folder.

Under the window, Standard and Custom run the same Windows package that automatic updates install, so installing and updating always go through the same path. If the Microsoft Edge WebView2 runtime is missing (some Windows 10 PCs), the installer starts that package's own setup, which installs the runtime first.

The installer isn't Authenticode-signed yet, so SmartScreen may say *Windows protected your PC*. Choose **More info › Run anyway**. Check the download against `SHA256SUMS.txt` if you want to be sure.

For scripts and administrators: `PeripheralStudio.exe --silent [--method standard|custom|portable] [--dir <folder>] [--no-desktop-shortcut] [--no-menu-shortcut] [--no-startup] [--no-auto-update] [--uninstall [--remove-data]] [--log <file>]`. It exits with 0 on success.

## Linux (beta)

`PeripheralStudio.run` contains every Linux package. It reads `/etc/os-release` and the package tools present, and recommends the right one:

- **DEB package** for Debian, Ubuntu and Linux Mint (installed with APT).
- **RPM package** for Fedora and openSUSE (installed with DNF or Zypper).
- **AppImage** for any distribution: installed for your user in `~/.local/share/PeripheralStudio`, with an application menu entry. It updates itself.

Packages install through your package manager, so it owns their files and can remove them later. The installer asks for your password once, through the desktop's normal password prompt (pkexec). The app itself never runs as root. The device-access rule (`70-peripheral-studio.rules`) covers only Peripheral Studio's supported devices. It comes with the DEB and RPM; for the AppImage it is a separate, optional step.

**Starting it the first time.** A downloaded file isn't allowed to run until you say so. Right-click it, choose **Properties › Permissions**, tick **Allow executing file as program**, then double-click it (choose **Run** if your file manager asks). Or, in a terminal: `sh PeripheralStudio.run`.

Ambient Awareness and audio-reactive effects aren't available on Linux yet. More detail is in [linux.md](linux.md).

## macOS (beta)

Open `PeripheralStudio.dmg` and double-click **Install Peripheral Studio**. It copies one app that runs natively on both Apple silicon and Intel into **Applications**, or into your own `~/Applications` when your account can't write to Applications. If you want, it also registers the app as a login item.

The app isn't notarised by Apple yet. The first time, macOS says it can't check it for malicious software. Open **System Settings › Privacy & Security** and choose **Open Anyway**; the installer never works around this check. No peripheral has been tested on a Mac yet, and Ambient Awareness and audio-reactive effects are Windows-only for now.

## Starting at sign-in

With *Launch when I sign in* and *Start silently* on, Peripheral Studio starts with your session using each system's own per-user mechanism:

| System | Mechanism |
|---|---|
| Windows | The `Run` key of your user (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`), no service and no administrator rights. It can be switched off in Task Manager › Startup apps. |
| Linux | An XDG autostart entry (`~/.config/autostart/Peripheral Studio.desktop`) |
| macOS | A per-user LaunchAgent (`~/Library/LaunchAgents/Peripheral Studio.plist`) |

A start-up launch shows no window, splash screen, taskbar button or notification, and doesn't take focus. The program starts its device service, restores your lighting and waits in the tray or menu bar. The interface is created only when you open it. Opening Peripheral Studio again (from a shortcut, the Start menu or the tray) brings up the window of the copy that is already running.

## Uninstalling

- **Windows:** Settings › Apps › Peripheral Studio, or run `PeripheralStudio.exe` and choose Uninstall.
- **Linux:** run `PeripheralStudio.run` and choose Uninstall. DEB and RPM copies can also be removed with your package manager.
- **macOS:** run the installer from the DMG and choose Uninstall, or move the app to the Bin.

Your settings are kept unless you tick *Also remove my settings*. They're stored separately from the program:

| System | Settings |
|---|---|
| Windows | `%APPDATA%\PeripheralStudio` |
| Linux, macOS | `~/.config/PeripheralStudio` |
| Portable | the `data` folder beside the program |
