# Development environment

Recorded 2026-12-11 on the primary dev machine (Windows 11 Home 10.0.26300, x64).
All entries below were verified by running them, not just by checking that they are installed.

## Core toolchain

| Tool | Version | Status | Notes |
|---|---|---|---|
| Git | 2.55.0 | already installed | |
| VS Build Tools 2022 | 17.14.45, MSVC 14.44.35207 | already installed | C++ x64 tools present |
| Windows SDK | 10.0.26100.0 (plus older) | already installed | provides `inspect.exe` |
| Rust (rustup) | rustc/cargo 1.100.1, `stable-x86_64-pc-windows-msvc` | already installed | clippy and rustfmt present |
| tauri-cli (`cargo tauri`) | 2.13.0 | **installed** | desktop shell (stack confirmed 2026-12-11) |
| cargo-deny | 0.22.3 | **installed** | dependency license and advisory checks |
| cargo-about | 0.9.3 | **installed** | third-party license attribution file |
| Node.js / npm | 24.19.0 / 11.17.0 | already installed | |
| pnpm | 12.29.0 | **installed** (`npm i -g`) | `%APPDATA%\npm` added to user PATH |
| WebView2 Runtime | 147.0.3912.60 | already installed | |
| .NET | SDK 7.0.410, runtimes 6/7/8/10 | already installed | not planned for use |
| GitHub CLI | 2.106.1 | **installed** | for reading public reference repos |

Verified: a scratch Rust crate using the `hidapi` crate compiled with MSVC and enumerated 26 HID interfaces.

## Desktop shortcut (starts the latest build)

`tools\install_shortcut.ps1` (no admin rights) creates **Peripheral Studio** on the desktop. Add `-StartMenu` for a Start menu entry too. The shortcut opens `bin\Peripheral Studio.exe`, a small launcher (`app\launcher`) with the app icon and no console window. Each time it is opened, the launcher:

1. Fingerprints the source (Cargo files, `crates\`, `app\src`, `app\src-tauri`, frontend config). Build output, `node_modules` and `dist` are ignored.
2. If anything changed since the installed build, rebuilds the release app in the background. A small progress window shows meanwhile, and the log goes to `bin\launcher.log`. The frontend is built with `node node_modules\vite\bin\vite.js build`, so pnpm is not needed. Packages are installed only when `package.json` or the lockfile changed, with pnpm if available, otherwise through Node's corepack.
3. Copies the new `peripheral-studio.exe` to `bin\app\` and starts it.

If a build fails, it says so and starts the last working version. If the app is already running (in the tray), it brings that window forward and says how to update. `bin\` is not committed.

Re-run the install script only when the launcher itself changes. Script switches: `--build-only`, `--quiet` (no dialogs), `--force`, `--check` (exit 0 = up to date, 10 = stale).

Why not `cargo build` or the debug exe: a debug build opens a console and loads the dev server URL (`localhost:1420`). Only `cargo tauri build` embeds the interface.

Note for work done inside the packaged Claude desktop app: its `%APPDATA%`/`%LOCALAPPDATA%` writes are redirected to `%LOCALAPPDATA%\Packages\Claude_pzs8sxrjxfjjc\LocalCache\`. pnpm, and the F75 backups and profiles made from inside it, live there and are not seen by the app started from the desktop. The real app writes its own `%APPDATA%\PeripheralStudio\` on first use.

## Python research environment (Stage 1 analysis only, not shipped)

- Interpreter: Python 3.14.0 via `py -3.14`. Note: bare `python` on this machine resolves to 3.13 (Store alias), so always use the venv.
- Venv: `.venv/` in the repo root (gitignored). Recreate with:
  ```powershell
  py -3.14 -m venv .venv
  .\.venv\Scripts\python -m pip install -r tools\requirements-research.txt
  ```
- Packages: hidapi 0.16.0, pyusb 1.3.1, libusb-package 1.0.30.1, wmi 1.5.1, pywin32 312, pywinauto 0.6.9, uiautomation 2.0.29, comtypes 1.5.0, mss 10.2.0, numpy 2.5.5, pillow 13.0.0, psutil 7.2.2.

## USB / HID analysis

| Tool | Version | Location | Notes |
|---|---|---|---|
| Wireshark / tshark | 4.6.10 | `C:\Program Files\Wireshark` (added to user PATH) | analysis works. USB capture needs USBPcap (see below). Npcap not installed (network capture not needed) |
| USBPcap | 1.5.4.0 | `C:\Program Files\USBPcap`. `USBPcapCMD.exe` copied to `%APPDATA%\Wireshark\extcap` | installed with user approval. **Takes effect after a reboot.** See "USBPcap install record" below |
| USB Device Tree Viewer | 4.8.0 | winget portable, `UsbTreeView` alias | descriptors, interfaces, driver stack |
| Process Monitor | 4.21 | winget portable, `procmon` alias | asks to accept the EULA on first run |
| Process Explorer | 17.22 | `%LOCALAPPDATA%\Programs\Sysinternals` (on PATH) | winget hash was stale, so it was downloaded from download.sysinternals.com and its Microsoft Authenticode signature checked |
| Handle | 5.0 | same folder | finds which process holds a HID device handle (conflict checks). Asks to accept the EULA on first run |
| Python hidapi / pyusb | see above | `.venv` | read-only enumeration verified |

## Windows UI automation (studying the reference applications)

| Tool | Version | Notes |
|---|---|---|
| Inspect.exe | 7.2.0.0 | `C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\inspect.exe` |
| uiautomation (Python) | 2.0.29 | desktop UIA tree read verified |
| pywinauto (UIA backend) | 0.6.9 | top-level window listing verified |
| Accessibility Insights for Windows | — | not on winget. Inspect.exe + Python UIA cover the same ground, so it was skipped |

## Reference applications found installed (not yet inspected)

- Razer Synapse 4.0.896
- Razer Chroma 4.0.896 (plus Razer Chroma / Dynamic Lighting MSIX 1.0.3.0)
- Razer Cortex 11.12.0.14
- "AULA F75" 2.0 and "AULA F75 Max Gasket Mechanical Keyboard" 1.0.0.3 (two separate installs)

## HID devices seen during verification (enumeration only, nothing opened)

- `258A:010C` "BY Tech Gaming Keyboard", 6 HID interfaces: probably the AULA F75 (needs confirming in Stage 1)
- `1532:008F` Razer, 8 HID interfaces: probably the Naga Pro (needs confirming in Stage 1)

## USBPcap install record (2026-12-11)

- Installer `USBPcapSetup-1.5.4.0.exe` from the GitHub release. SHA256 `87a7edf9…cb622` matches the winget manifest. Authenticode signed by Tomasz Moń.
- Ran silently (`/S`, elevated). The main installer exited. Its INF step left a `runonce.exe` "Windows Setup" window open, stuck on "Windows is now setting up the following items" with no buttons and 0 CPU, plus an idle `rundll32.exe`. It is waiting, not working, and a restart clears it.
- Checked state before the reboot:
  - `C:\Windows\System32\drivers\USBPcap.sys` is present.
  - `signtool verify /kp` passes: the chain goes through Microsoft Windows Hardware Compatibility Publisher (attestation-signed), so kernel-mode code integrity accepts it.
  - Service `USBPcap`: KERNEL_DRIVER, DEMAND_START, ERROR_CONTROL SEVERE, currently STOPPED.
  - USB host-controller/hub class `{36FC9E60-C465-11CF-8056-444553540000}` `UpperFilters` = `USBPcap`.
  - Uninstall entry: "USBPcap 1.5.4.0", `C:\Program Files\USBPcap\Uninstall.exe`.
- The silent install did **not** copy `USBPcapCMD.exe` into Wireshark's extcap folder. It was copied to the per-user extcap folder instead (no admin needed).
- Environment: memory integrity (HVCI) is **on**. Secure Boot is reported off. Reports say USBPcap 1.5.4.0 is HVCI-compatible, but this has **not been verified here**. The reboot is the first time the driver will load.

### Fallback input if USB stops working after the reboot

The laptop's built-in keyboard (`ACPI\ATK3001`, PS/2) and its I2C HID devices (`ACPI\ASUF1208`, `ACPI\ITE5570`) do not go through the USB stack, so they keep working even if the USB hubs fail to start.

Recovery, in order:
1. Use the built-in keyboard and touchpad and run `"C:\Program Files\USBPcap\Uninstall.exe"`, then reboot.
2. If that fails: in an elevated prompt, remove `USBPcap` from the `UpperFilters` value of the USB class key above, then reboot.
3. If Windows will not boot normally: use Safe Mode or WinRE and do step 2 with `regedit`, loading the SYSTEM hive.

## Post-reboot verification (done 2026-12-11, after the restart at 12:27)

- USBPcap service: **RUNNING**. All USB host controllers and hubs report OK. The F75 and Naga Pro work normally. The runonce window is gone.
- `tshark -D` lists `\\.\USBPcap1` … `\\.\USBPcap4`. The "Unable to load Npcap" warning only affects network capture and can be ignored.
- **Capturing needs administrator rights** (USBPcap 1.5 restricts its control devices to admins). Non-elevated captures produce empty files. Use an elevated tshark, which triggers one UAC prompt per capture:
  ```powershell
  Start-Process 'C:\Program Files\Wireshark\tshark.exe' -ArgumentList '-i \\.\USBPcap3 -a duration:60 -q -w C:\path\out.pcapng' -Verb RunAs
  ```
- Device map at the time of writing: USBPcap3 = external hub with the F75 (address 5), Naga Pro (4) and the USB microphone (3). USBPcap1 = Bluetooth adapter. USBPcap4 = webcam. Addresses change on replug: list them with `USBPcapCMD.exe --extcap-interface \\.\USBPcap3 --extcap-config`.
- Privacy rule for captures: keep only control transfers (`usb.transfer_type==0x02`) for the device being studied. Interrupt transfers carry keystrokes and must be discarded.
- Verified live capture: an elevated 5 s capture recorded the injected descriptors of all five devices on the hub.

## Post-reboot checklist (original, kept for reference)

1. Confirm the USB keyboard (F75), the Razer mouse and other USB devices work.
2. `sc.exe query USBPcap` should show RUNNING, or at least the hubs should report no errors in Device Manager.
3. `tshark -D` should list `USBPcap1…N` interfaces. If not, check `%APPDATA%\Wireshark\extcap\USBPcapCMD.exe` and consider copying it to `C:\Program Files\Wireshark\extcap` (needs admin).
4. Check that the Windows Setup / runonce window is gone.
5. Then Stage 1 can begin: inspect the reference apps and the hardware, read-only.
