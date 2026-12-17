# Installer, releases and updates: test report (version 0.2.0)

This report separates what was **built**, **tested automatically** (GitHub's machines), **tested on a real PC** (Windows 11, the maintainer's laptop with an ASUS TUF A14, a Razer Naga Pro and an AULA F75), and what is **not verified**.

## What a release contains

| Download | System | Status |
|---|---|---|
| `PeripheralStudio-Setup.exe` | Windows 10 and 11, 64-bit | Recommended |
| `PeripheralStudio.deb` | Ubuntu 22.04+, Linux Mint 21+, Debian 12+; 64-bit x86 | Beta |
| `PeripheralStudio.dmg` | macOS 11+, Apple silicon and Intel (one universal app) | Beta |

The signed update packages (`update-<version>-…`) and their metadata are on the separate `update-feed` release, which installed copies read. See [releasing.md](releasing.md).

## The Windows installer

`PeripheralStudio-Setup.exe` is Peripheral Studio's own installer (Rust and Tauri, with screens built from the app's own design tokens and components). It contains every file it installs, each checked against its SHA-256 while it is unpacked. No NSIS or MSI wizard runs behind it.

- **Stages:** Welcome → Location → Options (desktop shortcut, Start menu, start with Windows, start in the background) → Installing (measured percentage and sizes while files are written, the current step, elapsed time, a log under Details) → Finish (*Launch Peripheral Studio*).
- **Installed copy:** Update or Repair, Change options, Uninstall. It never installs an older version over a newer one.
- **Per user, no administrator rights.** A folder that needs them is refused with an explanation, and nothing is changed.
- **Windows registration:** Settings › Apps entry with version, publisher, icon, size and the uninstaller. The uninstaller is the same program, copied into the installation; when started from there it runs from a temporary copy so it can remove the folder.
- **Updates:** the updater downloads the same file, verifies its signature, and starts it with `/UPDATE`. A small window shows the update, then the app starts again. Settings, profiles and calibration are never touched.
- **Upgrading 0.1.0:** copies installed by the 0.1.0 NSIS installer are taken over in place: same folder, shortcuts kept, the NSIS registration replaced.

## Tests

### On GitHub's machines (every pull request that touches the installer, and every release)

| Test | Result |
|---|---|
| Windows: install into a folder with a space and an accent; files, registration, Start menu and desktop shortcuts, start-up entry with `--background` | Passed |
| Windows: repair, the updater's silent hand-off (`/S /UPDATE`), Change options removing shortcuts and start-up entry, uninstall from inside the folder, settings kept | Passed |
| Windows: install the published 0.1.0, add settings and a profile, then run the new installer exactly as 0.1.0's updater does (`/P /UPDATE /R`); new version registered, settings, profile and shortcuts kept, app started again, then uninstalled | Passed |
| Windows: update end to end with a test feed: a tampered package is refused; a signed one downloads, installs, restarts and confirms the update with settings kept and a backup made | Passed |
| Windows: silent background start (no window, no WebView2, one copy after a second start, close to tray, `--quit`) | Passed |
| Linux (Ubuntu 22.04): DEB installed with APT (program, libraries, menu entry, device rule) and removed | Passed |
| macOS: universal app (arm64 and x86_64), DMG mounted, copied into Applications, version and signature checked, removed | Passed |
| Rust tests (Windows and Linux), type check, UI layout tests | Passed |

### On a real Windows 11 PC

| Test | Result |
|---|---|
| Installed 0.1.0 with its NSIS installer, then opened the new installer: it offered *Update to 0.2.0*; the update kept the folder and shortcuts, replaced the registration and removed the old NSIS key | Passed |
| Uninstall through the interface: program, shortcuts, start-up entry and registration removed, folder gone, temporary copy cleaned up, settings kept | Passed |
| Fresh install through every screen; real progress (88 %, 27.4 of 30.9 MB, current step, elapsed) | Passed |
| *Launch Peripheral Studio* on the finish screen starts the installed app | Passed |
| Silent install into `C:\Windows\…`: refused with a clear message, exit code 1, nothing written | Passed |
| Silent uninstall and reinstall | Passed |
| **Real update from the live feed:** v0.1.0 (installed with its NSIS installer) found 0.2.0 by itself 45 s after starting, downloaded 21.2 MB, verified the signature and showed *Update ready*. *Restart Now* ran the new installer's update window (about 4 s), and 0.2.0 started again, recorded "installed 0.1.0 → 0.2.0" and showed the one-time *updated* notice. `settings.json` was byte-identical before and after, and a pre-update backup was made. | Passed |
| ASUS TUF A14 Ambient Awareness on real hardware: full-screen white → level 3 of 3, half white → 2, black → 0, each within about 0.7 s, read back from the keyboard | Passed |
| Naga Pro and AULA F75 detected and streaming (the Naga acknowledges every frame); profile create, switch, persist and delete | Passed |
| Settings, desk scenes and start-up preferences identical after quitting and restarting; closing the window hides to the tray | Passed |
| Every tab at four window sizes: no sideways scrolling, nothing past the edge, no cut text (one sub-tab row fixed for narrow windows) | Passed |

Measured on that PC (24 cores, the shared Ambient desk scene running at 30 fps on three devices): tray ready 70 ms after start, lighting restored on 3 devices after 0.7 s; in the background 0.6 % CPU, 59 MB, no WebView2; window open 0.3 % CPU, 0.06 % GPU, 438 MB including WebView2; closed to the tray again 0.6 % CPU, 0.9 % GPU, 116 MB.

## Not verified

- No Linux desktop and no Mac has been used: the DEB and DMG were installed only on GitHub's machines, without a screen session or peripherals.
- Starting at a real Windows sign-in was not tried (it would need a sign-out). The exact start-up command was run and behaves as at sign-in.
- The tray menu's items were not clicked (that needs the mouse).
- Unplugging and reconnecting devices was not tried (it needs someone at the computer, or administrator rights to disable a device).
- An update from 0.1.0 leaves 0.1.0's empty `udev` folder in the installation folder; uninstalling removes it.

## Known limitations

- The Windows installer is not code-signed, so SmartScreen warns until a certificate is added (free for open-source projects through the SignPath Foundation).
- The macOS app is signed ad hoc and not notarised (needs a paid Apple Developer membership): users approve it once in System Settings.
- The DEB is for 64-bit x86 only.
- No button restores an older version: uninstall, then install the older release.
