# Native installers, silent start-up and updates: development report

Branch `feature/installers` (based on `feature/hardware-expansion`). This report separates what was **implemented**, **compiled**, **automatically tested** and **manually verified**, and what is still **awaiting a hardware or operating-system check**.

## What was built

| Deliverable | Where |
|---|---|
| Installer app (one codebase for all three systems) | `app/installer/` (Rust, Tauri 2) and `app/src/installer/` (its screens, using the app's own tokens, toggles, buttons, progress bar and step list) |
| Payload format and packer | `crates/ps-payload/` (`ps-pack`): files with SHA-256 checksums, compressed, verified while extracting |
| Linux `.run` builder | `tools/installer/makerun.sh`, `run-header.sh` |
| Silent background start, tray, close to tray, first-launch guide | `app/src-tauri/src/shell.rs`, `main.rs`, `app/src/components/Onboarding.tsx`, `app/src/shell.ts` |
| Update changes (check at every start, refresh, states, per-system feeds, macOS) | `app/src-tauri/src/updates.rs`, `app/src/updates/` |
| Release automation | `.github/workflows/build-installers.yml` (new), `installer-e2e.yml` (new), `release.yml`, `publish-feed.yml`, `tools/release/release.mjs` |
| Documentation | `docs/installing.md` (new), `README.md`, `docs/releasing.md`, `docs/linux.md`, `docs/updates.md`, `CHANGELOG.md` |

## How the installer works

One window, the same on every system: **Welcome → (Customise: Installation type → Preferences) → Progress → Done**. When a copy is already installed, **Welcome** is replaced by a maintenance screen with Update / Repair / Modify / Reinstall / Uninstall.

- **The files to install travel inside the installer.**
  - Windows: embedded in the `.exe`.
  - Linux: inside the `.run` archive.
  - macOS: in the installer app's Resources.

  Installation works offline. Every file is checked against its SHA-256 while it is unpacked.
- **Windows Standard and Custom run the project's existing NSIS package silently, under the branded window.** It is the same package the automatic updater already installs, so installed copies, Windows' Apps list, the uninstaller and updates keep working exactly as in 0.1.0.
  - Before an update, the old program folder is copied aside, and put back if the package fails.
  - A running copy is asked to exit through its own single-instance channel (`--quit`). It is never killed.
  - The choices you make are written to `install-prefs.json` and applied by the installed program (`--apply-install-settings`). That way, the login entry is created by the same code the app's Settings use.
- **Windows Portable** extracts the program with `portable.txt` beside it. It writes no registry entries, shortcuts or login item.
- **Linux** installs the DEB or RPM through APT, DNF or Zypper, after one graphical password prompt (pkexec), so the package manager owns the files. The AppImage is installed for the user, with a menu entry, and the device-access rule is optional. Nothing else runs as root.
- **macOS** copies the universal app with `ditto` into Applications (or `~/Applications`). The old app is moved aside first and restored on failure. Gatekeeper is not bypassed.
- **Progress is never simulated.**
  - Percentages appear only for measured work: bytes unpacked, or bytes of a fresh installation written to disk against the measured installed size. They are held below 100 % until the package reports success.
  - Speed and time left are computed from samples, and shown only after one second of steady progress.
  - Everything else shows the real stage and operation, with the elapsed time.
- **Cancel** works until files start to change. After that, the window refuses to close and says why.
- **`--silent`** installs or uninstalls without a window. The CI tests use it.

## What was learned from RustyFiles

[RustyFiles](https://github.com/gelenmedya/rustyfiles) was read as a functional reference only (its source through the GitHub API; its installer was not downloaded or run). Its design, branding and framework were not copied.

| RustyFiles does | Adopted here |
|---|---|
| One-click Setup.exe that installs per user with no questions | **Install** on the welcome screen does the recommended installation at once. |
| Applies updates only on starts the user intended | Updates install on Restart now or on Exit from the tray, never during a silent start-up. |
| Its own small launcher, which avoids Defender false positives with self-updating apps | Not needed: Tauri's signed NSIS package is the updater format, and the installer runs it unchanged. |
| SignPath Foundation for free OSS code signing | Documented as the free way to remove the SmartScreen warning. The workflow accepts any `.pfx`. |
| Portable `data` folder beside the program | Already the case in Peripheral Studio. Kept, and now offered inside the installer. |
| Velopack (delta updates, its own update framework) | **Not adopted.** Peripheral Studio already has a working signed updater on Tauri, and replacing it would break 0.1.0 installations' ability to update. |

## Installation methods

| System | Methods | Administrator rights |
|---|---|---|
| Windows 10/11 x64 (ARM64 through emulation) | Standard (recommended), Custom, Portable | None |
| Linux x64 | DEB (Debian, Ubuntu, Mint), RPM (Fedora, openSUSE), AppImage (any). It recommends one, and greys out the others with the reason. | One password prompt for DEB, RPM or the AppImage device rule |
| macOS 11+ (universal) | Applications, or `~/Applications` | None |

## Generated installers

Local build (Windows only; this computer cannot build Linux or macOS packages):

| File | Size | Notes |
|---|---|---|
| `dist-installers/windows/PeripheralStudio.exe` | 24.3 MB | The branded installer, with the Windows package and portable files embedded (25.9 MB of files compressed to 13.2 MB) |
| `dist-installers/windows/update-windows-x64-setup.exe` | 6.7 MB | The NSIS package that updates install (unsigned locally; CI signs it) |
| `dist-installers/windows/SHA256SUMS.txt` | | Checksums of both |

Checked locally without installing anything: `PeripheralStudio.exe --silent --method portable` unpacked into a temporary folder whose name has a space and an accented letter. Every file passed its SHA-256 check, the program was byte-identical to the build, `data/install-prefs.json` held the portable choices, and nothing was written to the registry. The folder was then deleted. Neither the installer window nor the installed program was started on this PC.

The Linux `.run` and macOS `.dmg` are built only by `build-installers.yml` on GitHub's Linux and macOS runners. Nothing has been pushed yet, so those workflows have not run.

## Silent start-up and background behaviour

- **No window during a start-up launch.** `--background` (also `--startup`, `--minimized`, `--hidden`) starts the device service, the tray and the update checks, and no webview at all. The main window is created only when it is opened.
- **Lighting depends on no window.** It is restored by the back end as soon as the first device scan finds the devices, and again when a device appears later (hot-plug, waking from sleep, a slow receiver).
- **Updates never delay hardware.** The first update check runs 45 s after start, in the background, and also after a silent start-up.
- **A hidden window stops drawing.** Closing the window hides it. On Windows, the webview is set invisible (no frames are drawn) and its memory target is lowered. It is restored when the window opens again.

## Measured performance

The measurements are produced by `installer-e2e.yml` on a clean `windows-latest` runner:

- start-up marks from the process start;
- CPU averaged over 60 s in the background;
- memory;
- the number of WebView2 processes in the background;
- the time to open the window from the tray process;
- how many copies run after a second start.

**They have not been collected yet, because the workflow has not run (nothing has been pushed).** No numbers are given here until it runs.

Not measured on purpose:

- **On this computer:** starting the new build here would have handed over to your running copy, taken focus and touched your devices.
- **GPU:** GitHub runners have no GPU.
- **Lighting-restore time:** runners have no peripherals attached.

## Tests

| Test | Result |
|---|---|
| Local portable extraction with the built `PeripheralStudio.exe` | Passed (see above) |
| Rust tests, whole workspace (Windows) | **251 passed, 0 failed**, including new tests for the payload format, installer decisions (no downgrade, recommended Linux method, OS-release parsing, space), launch arguments, per-system feeds, the macOS install kind |
| Clippy on the new code | Clean |
| TypeScript type check | Clean |
| UI layout tests | 6 passed |
| `release.mjs` feed splitting and pre-release version ordering | Checked by hand with representative inputs |
| `.run` builder | Built in Git Bash, extracted, payload byte-identical |
| Installer screens | Viewed in the browser preview (development stand-in data, clearly marked, never part of a build): welcome, installation type, preferences, progress with details, done, maintenance, Linux welcome |
| Silent install, repair, uninstall and portable on Windows; AppImage install and uninstall on Linux; DMG install and uninstall on macOS | **Written** into `build-installers.yml`. **Not run yet** (needs a push). |
| Background start-up measurements | **Written** into `installer-e2e.yml`. **Not run yet**. |

## Status

| Item | Implemented | Compiled | Automatically tested | Manually verified |
|---|---|---|---|---|
| Windows installer (all screens, methods, maintenance) | Yes | Yes (local build) | Unit tests; silent CI test pending | Screens in preview only. The installer was not run on this PC, because it would change your installation. |
| Linux `.run` installer | Yes | Not on this PC (needs Linux) | Pending CI | No |
| macOS DMG installer | Yes | Not on this PC (needs macOS) | Pending CI | No |
| Silent background start, tray menu, close to tray | Yes | Yes | Launch-argument tests; CI measurement pending | No: your running copy was not restarted |
| First-launch guide | Yes | Yes | Type check | Preview only |
| Updates: check at every start, refresh, states, per-system feeds, macOS | Yes | Yes (Windows) | Unit tests; update e2e adjusted for the new file names | No |
| Release workflows | Yes | YAML parses | Pending first run | No |

## Remaining limitations

- **Linux and macOS have never been compiled.** Linux, macOS and their installers have not yet been compiled by this work; the first CI run will show any platform-specific errors.
- **The Windows installer is not code-signed.** SmartScreen warns until a certificate is added: free through the SignPath Foundation, or a paid certificate.
- **macOS builds are signed ad hoc and not notarised.** Users approve the app once in System Settings. Notarisation needs a paid Apple Developer membership.
- **Linux needs one manual step.** A downloaded `.run` must be allowed to run (Properties › Permissions, or `sh PeripheralStudio.run`). Browsers do not keep the executable bit, so this cannot be avoided.
- **Linux DEB/RPM installs need a polkit agent.** The silent installation test covers the AppImage method only, because CI has no polkit agent. The DEB and RPM are validated as packages (contents and udev rule).
- **No restore-previous-version button.** A downgrade means uninstalling and installing the older installer.
- **0.1.0 copies keep reading `stable.json` / `beta.json`.** Those files are still written (Windows and Linux entries), so 0.1.0 copies update normally.
- **The macOS bundle identifier ends in `.app`.** Tauri warns about `org.peripheralstudio.app` on macOS. It was kept, because changing it would move Windows users' webview data.

## Certificates and credentials

| Needed for | Status |
|---|---|
| Update signing key (minisign) | Already in place (GitHub secrets). Not regenerated. |
| Windows code signing | Optional and not set up: `WINDOWS_CERTIFICATE` and `WINDOWS_CERTIFICATE_PASSWORD`. |
| macOS signing and notarisation | Optional and not set up: `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`. |
