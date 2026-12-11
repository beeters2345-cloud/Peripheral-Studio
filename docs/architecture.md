# Technical architecture

Status: **stack confirmed by the owner on 2026-12-11** ("Yes, start Stage 2") and implemented in Stage 2: Rust core + Tauri 2 + TypeScript/React UI. Measurements are under "Measurements". Licence: **Apache-2.0 only** (decided 2026-12-11), so dependencies must be Apache-2.0-compatible (checked with cargo-deny).

## Proposed stack

| Layer | Choice | Why |
|---|---|---|
| Core / backend | **Rust** workspace (stable MSVC, already installed) | Direct HID via `hidapi`, Win32/WinRT via the `windows` crate, no GC pauses during streaming, portable to Linux later |
| Desktop shell | **Tauri 2** (WebView2 147 present) | Synapse 4 itself is a Chromium web UI, so HTML/CSS reproduces its typography, spacing and controls most faithfully. Lumen75 proves Tauri + Rust drives this exact keyboard, including audio and live streaming |
| UI | TypeScript + React (or Solid), hand-written design system | No component kits that impose a generic look. Synapse layout rebuilt from observation with a white accent |
| Background service | Same Rust core run headless (tray process first, optional Windows service later) | Lighting continues with the window closed. Profile auto-switching |
| Packaging | Tauri bundler (NSIS/MSI). `cargo-about` + `cargo-deny` for licences | Stage 7 |

Alternative kept open: a native Rust UI (egui/Slint, as in Keylux) if WebView2 memory or CPU use proves too high for a tray-resident app. Decide after the measurement below.

## Components (crates)

```
crates/
  ps-core        device model, capability schema, support classes, errors, IDs
  ps-hid         HID transport: enumeration, hot-plug (CM_Register_Notification / WM_DEVICECHANGE),
                 exclusive-access broker, per-device command queue, rate limiter, timeouts, retry
  ps-discovery   interface grouping (one physical device per container ID / serial),
                 identity probes (read-only), adapter matching
  adapters/
    aula-f75     wired 0x06 + dongle 0x13 transports, LED block, keymap, palette, per-key, macros,
                 live frames; layout + LED index map; safety allow-list of commands
    razer-naga-pro   (Stage 6)
    example      documented SDK example adapter
  ps-rgb         RGB engine (built Stage 3): layers, blend modes, masks, effects, per-LED frames
                 at 30 fps; the app sends only the latest frame at each device's verified rate
  ps-capture-screen  DXGI Desktop Duplication / Windows.Graphics.Capture, GPU downscale, region→LED mapping
  ps-capture-audio   WASAPI loopback, FFT bands, beat detection
  ps-profiles    local JSON profiles, import/export (built Stage 3); app-based auto switching later.
                 Backups are written by each adapter (aula-f75: device.rs)
  ps-macro       recording (low-level hooks) and software playback
  ps-service     orchestrates everything. IPC to the UI (Tauri commands/events)
app/             Tauri shell + UI
```

## Device adapter contract (draft)

Each adapter declares:
- **Identity**: VID/PID per connection, interface/collection selector, identity probe (read-only), firmware-version read, variant mapping (for example `0x82` → `Psd`).
- **Capabilities**: features with a support class per connection (HW / SW / Wired / Svc / N/A / TODO / Unverified), value ranges, effect list with per-effect parameters.
- **Layout**: keys or buttons, physical geometry (our own drawing), LED indices, zones.
- **Operations**: read and write per feature, live frame (with max rate), backup (read all persistent tables), restore, factory reset (explicit confirmation).
- **Safety**: an explicit allow-list of command bytes. Anything else is rejected at the transport layer.

The UI is generated from capabilities: every Synapse page exists for every device, and controls show a disabled state with the reason.

## Safety rules enforced in code

1. Unknown device or failed identity probe → read-only, no writes ever.
2. Command allow-list per adapter. Firmware-region reads, reset and flashing commands are not in the list (reset needs a separate confirmed path).
3. Backup before the first persistent write: read the LED block, keymaps, palette and macros (where readable) into `%APPDATA%\PeripheralStudio\backups\`.
4. Live frames and persistent writes are separate code paths. Live frames are never written to flash.
5. One owner per device. Detect `OemDrv.exe`, Synapse, OpenRGB and SignalRGB holding or driving the device, and warn or back off.
6. Rate limit and timeouts per device. Typing input always wins: the stream drops frames rather than queueing.
7. Sleep/wake/unplug: stop streams, re-probe on return, never resume writes to a different device.

## Measurements

Stage 2 debug build, 2026-12-11, both devices connected, 24 logical CPUs. Measured over 30 s with `Get-Process` on the app and its WebView2 child processes:

| State | Processes | CPU | Private memory | Working set |
|---|---|---|---|---|
| Window open, idle | 1 + 6 WebView2 | 0.47 % of one core | 260 MB (Rust core 6.5 MB) | 394 MB |
| Closed to tray | 1 + 6 WebView2 | 0.78 % of one core | 251 MB | 393 MB |

Discovery: one full scan takes about 0.1 s (0.28 s on the first pass, which includes the F75 identity read). Scans run only on Windows HID arrival/removal notifications, on a vendor-app start/stop (process check every 2 s) and every 30 s as a fallback.

WebView2 dominates memory. Acceptable for now. If tray memory matters later, the window's WebView can be destroyed on close and recreated on open, since the core runs without it.

## Open measurements

- Wired live-frame ceiling on the owner's F75 (reported about 20-21 fps) and the effect on typing latency (measure with a key-event timestamp test).
- DXGI Desktop Duplication vs. Windows Graphics Capture cost on the two monitors (2160×3840 portrait, 2560×1600).
- WASAPI loopback latency through `cpal`.
