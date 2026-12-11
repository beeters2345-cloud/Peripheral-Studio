# Progress log

Read this first when resuming. The full scope is in [project-brief.md](project-brief.md). Tool versions and locations are in [dev-environment.md](dev-environment.md).

## Stage 0: Environment setup, complete (2026-12-11)

- All tools are installed and verified. USBPcap is verified after the restart (captures need admin). See dev-environment.md.

## Stage 1: Inspection and research, in progress (started 2026-12-11)

Done:
- **F75 identified**: tri-mode AULA F75, wired `258A:010C`, firmware V11.0.0, matched to the official app's `Dev\kb\1` definition through the read-only `0x82` query. → [research/aula-f75.md](../research/aula-f75.md)
- Official app (AULA F75 v2.0, `OemDrv.exe`) inventoried: every page, effects list, KB.ini layout/LED index map, UI strings, startup USB traffic. The "F75 Max Gasket" app targets different hardware (Sonix `0C45:800A`) and is irrelevant.
- Read-only HID descriptor survey of both devices → `research/hid/2026-12-11_hid_survey.json` (tool: `tools/hid_survey.py`).
- Reference projects cloned and compared, licences recorded → [research/reference-projects.md](../research/reference-projects.md). Lumen75 has **no screen-reactive feature** (the brief assumed it did).
- Synapse 4.0.896: Naga Pro pages dumped through UIA (`research/ui/synapse/`, tool `tools/uia_dump.py`). Chroma app home page dumped. → [research/razer-naga-pro.md](../research/razer-naga-pro.md)
- Draft [feature-matrix.md](feature-matrix.md) and [architecture.md](architecture.md) (stack proposal: Rust core + Tauri 2, pending measurements).

Side effects to know about:
- Opening the Chroma app made it download and install its own module update (Razer's updater). The installed versions still read 4.0.896.
- The AULA app was closed from the tray after browsing (nothing saved). Synapse and Chroma were left open.
- Vendor UI screenshots are in `research/screens/` (gitignored, local only).

- **F75 backup** (read-only, 2026-12-11 13:00) at `%APPDATA%\PeripheralStudio\backups\f75-20261211-130055\`. A full backup including layers 2-3 was taken at 14:29 (`f75-20261211-142927`).
- **Official AULA app captured end to end** (owner's instruction 2026-12-11: use the official app as the primary protocol reference, minimal manual involvement):
  - The app was driven by scripted UI clicks with timestamped markers, while a privacy-filtered USBPcap pipeline kept control transfers only.
  - Captured: every effect id, brightness/speed/colour/Colourful, palette, per-key (Self-define), Tap, Sleep, Debounce, all key-assignment types (keyboard, mouse, multimedia, commands, key combination, macro with all three repeat modes), the macro buffer and live music-mode frames.
  - The effect-id dispute is settled (trenbolone's 1:1 numbering). Write formats are verified for `0x03/0x04/0x05/0x06/0x08/0x0A`. → research/aula-f75.md "Official app capture"
  - Tools: `tools/capture_start.ps1`, `tools/usb_control_filter.py`, `tools/ui_act.py`, `tools/capture_view.py`, `tools/aula_decode.py`, `tools/f75_restore.py`.
- **Keyboard restored** after the capture with `tools/f75_restore.py`, which uses the official app's own frames. A fresh read matched the original backup byte for byte in all five blocks.
- The manual effect probe was stopped at the owner's request. Its notes (`research/hid/f75_effect_ids.json`) agree with the app-derived table.

Side effects of the capture session:
- The app's first key-assignment Save overwrote the stored Fn layer from its own profile. That layer was restored from the backup. FN2/Tap layers (never backed up) are now empty.
- A test macro "pstest" (A, B) remains in the keyboard's macro buffer. No key references it.
- The app's own profile (`profile.dct`) now holds the test assignments. It does not affect the keyboard until the app saves again.
- The F75 re-enumerated once on its own (14:13:36) while no write was in flight. Cause unknown. Watch for repeats.

- **Synapse and Chroma captured** with the same method (UI Automation by element name, plus scripted clicks): DPI stages, polling rate, brightness, sleep, low battery, all Chroma quick effects and Advanced Effects, and one button remap. Every setting was put back through Synapse, and "LIGHTING APP IN USE: Chroma Studio" was confirmed afterwards. → research/razer-naga-pro.md "Synapse / Chroma capture"
  - Finding: all Razer lighting on this mouse is software-rendered frames (`0F/03`, 46 ms). The button-binding command `02/0C` is new (not in OpenRazer).

Remaining in Stage 1:
1. Optional deeper Razer captures for Stage 6: calibration, macros, Hypershift, 6/12-button plates.
2. ~~Project licence~~ **Decided 2026-12-11: Apache-2.0 only** (`LICENSE`, `NOTICE`, `THIRD_PARTY_NOTICES.md`; reuse rules in research/reference-projects.md). Stack confirmed 2026-12-11: Rust + Tauri 2 + React.
3. ~~Stage 2~~ started 2026-12-11 (stack confirmed).

## Stage 2: Desktop interface, design system and device discovery, complete (2026-12-11)

Built (Rust workspace in `crates/`, desktop app in `app/`):
- `ps-core`: device model, `Support` classes (brief §7), capability schema, `Identity` states, the `Adapter` trait.
- `ps-hid`: HID enumeration through hidapi. Each collection is mapped to its physical USB device through the Windows device tree (`CM_Get_Parent`), so one device shows once. Feature-report channel.
- `ps-discovery`: groups collections per physical device, offers them to adapters, caches descriptions. Hot-plug through `CM_Register_Notification` (HID interface class), vendor-app detection (`OemDrv.exe`, `RazerAppEngine.exe`, OpenRGB, SignalRGB).
- `adapters/aula-f75`: claims wired, receiver and Bluetooth ids. Its command allow-list holds only `0x82` (the official app's read-only id query). The query is deferred while the AULA app runs. Capabilities per connection.
- `adapters/razer-naga-pro`: recognised by USB ids only, sends nothing (Stage 6).
- `app/`: Tauri 2 shell (frameless window, tray with Open/Quit, close-to-tray, single instance) plus the React UI:
  - Synapse-style three-row chrome: app tabs per device, navigation row with back/forward/refresh and a centred title, white pill sub-tabs.
  - Dotted content background. Dashboard device tiles, a device-details list, Global Shortcuts (not implemented, says so).
  - Device pages generated from capabilities, with a profile bar (disabled until Stage 3).
  - Settings (General, About).
  - Original F75 drawing built from layout data with LED indices (moved to Rust in Stage 3: `crates/adapters/aula-f75/src/layout.rs`), plus an original Naga Pro outline. Original app icon.
  - Every unavailable feature is shown dimmed with its support class and the reason. No control is drawn that does nothing.

Verified on the real hardware (2026-12-11):
- F75: 8 HID collections → 1 device, firmware V11.0.0, identity **Confirmed** by the `0x82` read.
- Naga Pro (`1532:008F`): 9 collections → 1 device. "Razer Synapse is running" warning shown.
- Starting the official AULA app switched the F75 to "Check pending (read-only)" within 2 s. Quitting it restored "Verified" about 5 s later.
- Navigation, back/forward, settings, close-to-tray, and a relaunch reopening the hidden window (one process) all work.
- Idle cost: see the measurements in architecture.md.
- `cargo test --workspace` and `cargo clippy` are clean.

Not verified yet:
- **Physical unplug/replug** (hot-plug path). It needs the owner to replug a device.
- Receiver and Bluetooth connections of the F75 (not connected during the test).

Run the app:
- Dev: `cd app; pnpm install; cargo tauri dev`.
- Debug build: `cd app; cargo tauri build --debug --no-bundle`, then `target\debug\peripheral-studio.exe`.

Next: Stage 3, the F75 integration (reads, then writes with backup-first, via the verified frames in research/aula-f75.md). The device SDK documentation and example adapter (brief §6) are also still to do.

## Stage 3: AULA F75 RGB lighting, built, awaiting hardware tests (2026-12-11)

Built entirely offline: no command was sent to any device during Stage 3, and the app was not launched. Everything that sends to the keyboard follows frames captured from the official AULA app (research/aula-f75.md). It stays **off by default** until the tests in `docs/stage3-hardware-tests.md` pass.

New and changed code:
- `ps-core`: `Rgb` (serialised as `#rrggbb`), `KeyPos`/`Layout`; `DeviceInfo.layout`.
- `adapters/aula-f75`:
  - `layout.rs`: the key geometry and LED slot map (80 lit keys + knob), now the single source for the UI.
  - `protocol.rs`: encoders/decoders for the lighting block (`0x04`/`0x84`), palettes (`0x0A`/`0x8A`), per-key table (`0x06`/`0x86`), live frames (`0x08`); the effect table with each effect's settings.
  - `device.rs`: `F75::open_verified` (identity + signature check), a process-wide bus lock, read/write allow-lists, backup before the first write (compatible with `tools/f75_backup.py`/`f75_restore.py`), read-modify-write of lighting bytes only (offsets 9, 10, 58–125) with read-back verification, live mode enter/leave, frame streaming with a 47 ms minimum gap, 2 s keepalive and duplicate skipping.
  - `lighting.rs`: `HardwareLighting` (effect / per-key / off) to and from the keyboard tables, validation, and approximate previews of firmware effects.
  - `sim.rs`: a simulated F75 for tests.
- `ps-rgb` (new): device-independent engine. Layers with visibility, opacity, blend (normal/add/multiply/screen/lighten) and key masks; effects static, breathing, spectrum, wave (6 directions), gradient, reactive, ripple, starlight, fire, wheel, rain, snake, paint.
- `ps-profiles` (new): local JSON profiles (hardware settings + Studio scene + which is used), active profile, duplicate/rename/delete, import/export with device check.
- App backend (`app/src-tauri`): lighting service. It provides a 30 fps preview per device (`rgb-frame` events) and live output on its own thread (latest frame only, never queued). Saves are refused while live output runs. Quitting restores the keyboard's effect. Key presses from the F75 come through Raw Input (cannot block typing) for reactive layers. There is a hardware-output switch per adapter, saved in `%APPDATA%\PeripheralStudio\settings.json`.
- UI:
  - Profile bar (select, save, save as, rename, duplicate, delete, import, export).
  - LIGHTING page: effect, brightness, speed, single colour or Colourful, 7-colour palette editor, per-key painting with select/paint/erase, rectangle and group selection. Direction is shown disabled with the reason.
  - STUDIO page: layer stack, per-layer effect editor, opacity, blend, mask from selection, paint layers, test-key tool, undo/redo, master brightness, live output.
  - Colour picker (SV square, hue, hex, RGB, presets, 10 saved custom colours).
  - The keyboard canvas is drawn from the backend layout.

Tests run (all pass, no hardware):
- `cargo test --workspace`: aula-f75 12 unit + 14 capture/simulator tests, ps-rgb 9, ps-profiles 3, app 2 (key mapping), plus the existing tests.
- Captured frames: re-encoding the official app's per-key, palette and live writes gives identical bytes, and decoding the owner's backup gives the expected orange Neon stream.
- `cargo clippy --workspace --all-targets`: clean. `pnpm build` (tsc + vite): clean.
- Headless render of the LIGHTING and STUDIO pages with a mock F75: both render 80 keys and the profile bar. A device without a layout keeps the Stage 2 placeholder.

Not verified (needs the keyboard): everything in `docs/stage3-hardware-tests.md`. That covers persistent saves, live streaming in per-key mode, typing during streaming, restoring after live output, and the key map positions. The UI has not been looked at on screen yet (the owner was in class).

Known limitations:
- The firmware has no direction setting for any effect. Directions exist in Studio only.
- Firmware effect previews are approximations (the keyboard draws them itself). Static, per-key and off are exact.
- Studio effects run only while the app runs (also in the tray). Live output is wired only, at most 21 frames per second.
- Side light bar, receiver and Bluetooth lighting are not implemented.
- Profiles do not switch automatically per application yet. Selecting a profile loads it into the editor; it is sent with Save to keyboard or Live output.
