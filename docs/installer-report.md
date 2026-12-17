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

The Linux `.run` and macOS `.dmg` cannot be built on Windows. All three were built by GitHub Actions ([installer test run](https://github.com/beeters2345-cloud/Peripheral-Studio/actions/runs/50105102571), unsigned, version 0.1.0 from this branch) and downloaded to `dist-installers/ci/`:

| File | Size | SHA-256 |
|---|---|---|
| `windows/PeripheralStudio.exe` | 24.4 MB | `9b0b4240e29b59835ddac7edfd84b901e9158425d8c427b4e76263f4ec3de410` |
| `linux/PeripheralStudio.run` | 179.9 MB | `9c62d2a1be50990c8d8027776b581996f22897af2503fbf0bb930419db2c74a4` |
| `macos/PeripheralStudio.dmg` | 19.4 MB | `3e114796e1f7ba47ac04876c9146341475bb4eaf8de233f518dcdb235964fbbd` |

The `update-*` files next to them are the packages automatic updates use.

## Silent start-up and background behaviour

- **No window during a start-up launch.** `--background` (also `--startup`, `--minimized`, `--hidden`) starts the device service, the tray and the update checks, and no webview at all. The main window is created only when it is opened.
- **Lighting depends on no window.** It is restored by the back end as soon as the first device scan finds the devices, and again when a device appears later (hot-plug, waking from sleep, a slow receiver).
- **Updates never delay hardware.** The first update check runs 45 s after start, in the background, and also after a silent start-up.
- **A hidden window stops drawing.** Closing the window hides it. On Windows, the webview is set invisible (no frames are drawn) and its memory target is lowered. It is restored when the window opens again.

## Measured performance

Measured by `installer-e2e.yml` on a clean `windows-latest` GitHub runner, from the installed copy started with `--background` ([run 50105102571](https://github.com/beeters2345-cloud/Peripheral-Studio/actions/runs/50105102571); the previous run gave the same picture). No devices are attached to runners.

| Measurement | Result |
|---|---|
| Core started (from process start) | 9 ms |
| Tray ready | 38 ms |
| First device scan finished | 280 ms |
| Idle CPU in the background, 60 s average | 0.08 % of all cores |
| Memory in the background (working set / private) | 26.6 MB / 7.5 MB |
| WebView2 processes in the background | 0 |
| Windows a person could see during the background start | 0 |
| Opening the window the very first time on a fresh machine | 16.2 s, of which 16.1 s inside WebView2's first start (it creates its profile) |
| Opening it in a new background copy once WebView2 has run before | 0.50 s (0.47 s creating the window and web view) |
| Opening it again after closing to the tray | 56 ms |
| Memory with the window open (main process; WebView2 runs in its own processes) | 41.1 MB |
| Copies running after a second start | 1 (the second start hands over and exits) |

How to read the first-open figure: a brand-new virtual machine has never run WebView2, so its first start builds a profile from a cold disk. On a PC in normal use WebView2 is already warm (Edge, Teams, Widgets and others use it), which is the 0.5 s case. Peripheral Studio does not pre-create the web view in the background on purpose: that would cost about 15 MB more memory and several WebView2 processes all day, to save half a second when you open it.

Not measured:

- **On this computer:** starting the new build here would have handed over to your running copy, taken focus and touched your devices.
- **GPU:** runners have no GPU.
- **Time to restore lighting:** runners have no peripherals attached. The back end restores lighting as soon as the first device scan (280 ms) finds a device.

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
| Windows (windows-latest): silent Custom install into a folder with a space and an accent, registry entry and version, Start menu shortcut, per-user login entry with `--background`, repair, uninstall keeping settings, portable extraction without registry entries | **Passed** |
| Linux (Ubuntu 22.04): silent AppImage install into a new folder with a space and an accent, menu entry, login entry with `--background`, uninstall keeping settings | **Passed** |
| macOS (macos-latest): DMG mounted, silent install into Applications with the right version, uninstall | **Passed** |
| Background start (Windows): no visible window, no WebView2, one copy after a second start, close to tray hides instead of exiting, `--quit` exits | **Passed** (figures above) |
| CI on the branch (Rust tests on Windows and Linux, type check, lint, installer UI build) | **Passed** |

## Status

| Item | Implemented | Compiled | Automatically tested | Manually verified |
|---|---|---|---|---|
| Windows installer (all screens, methods, maintenance) | Yes | Yes (local and CI) | Unit tests; silent install, repair, uninstall and portable on CI | Screens in preview only. The installer was not run on this PC, because it would change your installation. |
| Linux `.run` installer | Yes | Yes (CI, Ubuntu 22.04) | Silent AppImage install and uninstall on CI. DEB and RPM installs are not run (CI has no password prompt). | No |
| macOS DMG installer | Yes | Yes (CI, universal) | Silent install and uninstall on CI | No |
| Silent background start, tray menu, close to tray | Yes | Yes | Launch-argument tests; background start, single instance, close to tray and `--quit` on CI | No: your running copy was not restarted |
| First-launch guide | Yes | Yes | Type check | Preview only |
| Updates: check at every start, refresh, states, per-system feeds, macOS | Yes | Yes (Windows) | Unit tests; update e2e adjusted for the new file names | No |
| Release workflows | Yes | YAML parses | Pending first run | No |

## Remaining limitations

- **Nothing has been tried on a real Linux desktop or Mac.** The Linux and macOS installers pass their silent tests on GitHub's machines, but the installer window itself, a real password prompt and real peripherals have not been tried on either.
- **The Linux `.run` is large (180 MB).** It carries the AppImage, the DEB, the RPM and its own window, which needs WebKitGTK inside an AppImage. Splitting it per distribution would make it smaller, but you would have to pick the right file to download.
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

## Problems the GitHub runs found, and their fixes

| Found | Fix |
|---|---|
| The login entry went into the machine-wide Run key whenever the app ran elevated, so it started for every user | Always the current user's Run key |
| The Linux AppImage install failed when its folder did not exist yet | The folder is created, and removed again if the install stops |
| GitHub retired the `macos-14` runners | `macos-latest` |
| Tauri's bundler tries to notarise whenever `APPLE_ID` exists, even empty, which failed unsigned builds | Notarisation values are passed under other names, and used only when all are configured |
| The startup test counted the toolkit's invisible message window as a window | The test counts only windows a person could see, and lists every window of the process |
