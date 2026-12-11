# Technical architecture (Stage 1 proposal, not final)

Status: **proposal**. The stack decision is pending measurements (see "Open measurements"). Licence: **Apache-2.0 only** (decided 2026-12-11), so dependencies must be Apache-2.0-compatible (checked with cargo-deny).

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
  ps-render      RGB engine: layers, blend modes, effects, per-LED frame at 30-60 fps internal,
                 per-device downsampling to the verified transmit rate
  ps-capture-screen  DXGI Desktop Duplication / Windows.Graphics.Capture, GPU downscale, region→LED mapping
  ps-capture-audio   WASAPI loopback, FFT bands, beat detection
  ps-profiles    local JSON profiles, backups, import/export, app-based auto switching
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

## Open measurements (decide before Stage 2 locks in)

- WebView2 idle RAM and CPU for a tray-resident Tauri app on this machine, vs. an egui equivalent.
- Wired live-frame ceiling on the owner's F75 (reported about 20-21 fps) and the effect on typing latency (measure with a key-event timestamp test).
- DXGI Desktop Duplication vs. Windows Graphics Capture cost on the two monitors (2160×3840 portrait, 2560×1600).
- WASAPI loopback latency through `cpal`.
