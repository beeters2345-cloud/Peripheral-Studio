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

## Stage 3 correction: references, protocol, automatic apply, Synapse and Chroma Studio UI (2026-12-12)

Stage 3 is **not complete**: no lighting command has been verified on the keyboard yet. Everything below was built and tested without sending anything to a device.

References and research:
- Razer UI references now come from Synapse 4 and Chroma Studio screenshots and support articles for keyboards (BlackWidow V4 75%, Synapse 4 LIGHTING tab, Chroma Studio guide), not from the Naga Pro. Notes in `research/razer-keyboard-ui-reference.md`; the images stay local (`research/screens/`, ignored).
- OemDrv.exe decompiled with Ghidra 12.2 (local only, `research/re/` ignored). Findings in `research/aula-f75.md` → "Stage 3 correction": the block's effect slots follow the app's list position (Self-define at 94/95, not 98), no direction setting exists, no volatile effect command exists, the side bar is not written by the official app for the F75, music mode streams frames continuously.

Root cause of black or wrong lighting:
- Live output skipped repeated frames. The firmware shows live frames only while they keep arriving, so a still scene fell back to the stored per-key table (mostly black). Frames now repeat at the official app's cadence (≥ 47 ms).
- The Self-define slot offset was wrong in the block model (not used for writes).
- Failures never send black: the keyboard keeps its last state and the write is retried.

Automatic apply (no Save button):
- One backend entry point, `lighting_set(device, target, power)`. Quick Effects are written after a 350 ms debounce with the official sequence, only the tables that differ. Advanced Effects stream. The preview is rendered by the same controller.
- Profiles save themselves 800 ms after the last change. On first run a "Default" profile is created from what the keyboard shows (read-only), so opening the app changes nothing.
- The active profile is applied when the keyboard connects or reconnects.
- New: brightness toggle (lights on/off), SWITCH OFF LIGHTING (display off, idle 1–15 min) handled while the app runs, play/pause for Studio animation, Chroma Studio preview while the profile still uses a Quick Effect.

UI:
- LIGHTING page in the Synapse 4 layout: keyboard on top with a sync bar, BRIGHTNESS and SWITCH OFF LIGHTING cards on the left, EFFECTS card with Quick Effects | Advanced Effects on the right. Controls depend on the effect (colour, Random Color, keyboard palette, speed; per-key brush/eraser/select for Custom). White accent kept.
- CHROMA STUDIO page in Razer's three-panel layout: effect layers with groups, eye toggles, drag reordering, "…" menu (rename, change effect, duplicate, delete), ADD EFFECT icon grid; canvas with quick selections, select / brush / fill / eraser / pan tools, clear, undo/redo, zoom and pan, play/pause, keyboard input; right panel with COLOR (picker, gradient editor, palettes), PROPERTIES, PLAYBACK, LAYER (opacity, blend, keys). Software effects are badged as such; Quick Effects are badged "On keyboard".
- New F75 drawing: case, cable, plate, keycaps with legends, knob, per-key tint and underglow.
- `vite dev` with `?demo` mocks the core with a simulated F75 for UI review (development only, not in the release build).

Tests run (no hardware):
- `cargo test --workspace` and `cargo clippy --workspace --all-targets`: pass, clean. New tests: Self-define/Off slot mapping, repeated live frames, hidden groups.
- `tsc` and `vite build`: clean; the demo code is not in the bundle.
- UI checked in the browser pane against the reference screenshots: Lighting page card grid, Studio panels, adding an effect, rectangle selection, undo, grouping.

Still to do:
- Hardware tests (`docs/stage3-hardware-tests.md`), with the owner's permission, recorded in `docs/stage3-verification.md`.
- Not implemented and documented as such: side light bar (not written by the official app for the F75), music/audio-reactive effects, lighting over the receiver or Bluetooth. (Ambient Awareness was added on 2026-12-12, see below.)

## Colour calibration and Ambient Awareness (2026-12-12), built, not tested on the keyboard

Design, support levels and benchmark: [calibration-and-ambient.md](calibration-and-ambient.md). Hardware steps: stage3-hardware-tests.md sections E and F (pending, need the owner's permission).

Built:
- `ps_rgb::calibration`: white balance, 9 hue anchors and a 5-point tone curve.
  - Compiled to a `Corrector` applied after brightness and before hardware encoding, for this keyboard model only.
  - Stored in `%APPDATA%\PeripheralStudio\profiles\calibration\aula-f75.json`. No presets exist until the owner saves one.
- COLOR CALIBRATION card on the LIGHTING page, between BRIGHTNESS and SWITCH OFF LIGHTING. It has:
  - the toggle;
  - a preset list with create, rename, duplicate and delete;
  - Calibrate display and Reset calibration;
  - comparison swatches;
  - a support label: Chroma Studio and per-key are fully calibrated, Quick Effects with a chosen colour partly, Random Color and colour-less effects not.
- 7-step wizard.
  - Test colours are streamed through an override scene and the working calibration is a preview. Cancel, Esc or hiding to the tray restore everything.
  - The reference colour goes full screen on another display (a `reference` window), or shows in the wizard on the app's own display.
  - Monitor, Windows colour and GPU settings are never touched.
- `ps-capture`: DXGI Desktop Duplication with GPU downsampling to 128 px wide, HDR to SDR mapping, change detection, adaptive rate, pause while the display is off.
- `ps_rgb::ambient`: 32×18 grid analysis, black bars, five sampling modes, adaptive smoothing.
- Ambient Awareness Chroma Studio layer with DISPLAY, SAMPLING, APPEARANCE, MOTION and PERFORMANCE settings and a live status line. Frames are streamed with `0x08` only, at most about 21/s to the keyboard.

Checks (no hardware):
- `cargo test --workspace` passes, including the new tests: calibration 9, ambient 9, capture 4, profiles 1, engine 1.
- `cargo clippy --workspace --all-targets`: clean.
- `tsc` and `vite build`: clean.
- Card, all seven wizard steps, saving a preset and the Studio Ambient panel checked in the `?demo` browser UI.
- Capture benchmark run on this laptop (numbers in the design doc).

Known limitations:
- "Read from keyboard" returns corrected colours while a calibration is active.
- Mapping for rotated (portrait) source displays is not verified.
- HDR capture path is untested (no HDR display connected).

## Desktop shortcut and launcher (2026-12-11)

- `tools\install_shortcut.ps1` installs `bin\Peripheral Studio.exe` (the launcher, `app\launcher`) and creates the desktop shortcut with the app icon. Details in docs/dev-environment.md.
- The launcher rebuilds the release app when the source changed, with no console window, and starts the newest build. It needs no pnpm and no session PATH.
- Verified without opening the app:
  - Both exes are GUI-subsystem (no console).
  - The shortcut points at the launcher and uses its embedded icon.
  - `--check` reports stale after a source edit and fresh again when the edit is undone.
  - The release build has the `custom-protocol` feature, so the interface is embedded, not the dev server.
  - A forced rebuild with PATH reduced to `System32` (as after a restart) succeeded in 126 s.
- Not yet seen: double-clicking the shortcut on the desktop (progress window, app window).

## Stage 4, part 1: Ambient black handling and colour controls (2026-12-12)

Status: implemented and software tested. It still needs a check on the real keyboard.

**Cause of "black areas light up white":**
- Minimum brightness was applied to every colour, including pure black, which turned it into grey or white.
- Colourful or bright neighbours pulled the lightness of dark keys upwards.
- After a capture failure the last frame was kept with no end.
- Loose black-bar detection could crop a dark scene down to its bright centre.

**Fixes:**
- Lightness comes from each key's own screen area.
- Black is a gate: a black threshold, with Preserve Pure Black on by default.
- Capture loss holds the last frame for 1 s, then fades to black.
- Bars must look the same for 12 frames before they count, must be symmetric and pure black, and are dropped at once when picture appears in them.

**New controls:**
- Saturation 0–300 %, vibrance, contrast, gamma, intensity, black and white thresholds, highlight and shadow protection, and minimum brightness, all in OKLab (`crates/ps-rgb/src/colorproc.rs`).
- In the UI, each control has a slider, an exact value, a reset button and a tooltip, under an expandable Advanced section.

**Also added:** White Area Detection for single-zone white keyboards (`mono_level`, `render_mono`), not yet wired to a device.

**Tests:** regression test `pure_black_stays_rgb_0_0_0_through_the_whole_pipeline` (Ambient → compositing → brightness → calibration), plus mixed black/white and black/colour regions, dark-scene bars, capture loss, saturation and vibrance, and white-area shares.

## Stage 4, part 2: ASUS TUF A14 and Naga Pro lighting, unified Studio, responsive layout (2026-12-12)

Status: implemented and software tested with simulated devices. **No hardware command has been sent to either device.** Both stay silent until the owner allows the hardware test in Settings → Hardware tests. Checklists and status labels are in `docs/stage4-hardware-tests.md`.

**ASUS TUF A14 keyboard** (`crates/adapters/asus-tuf-a14`, research in `research/asus-tuf-a14.md`):
- Listed only on an FA401W, through a registry model check.
- Uses ATKACPI DSTS/DEVS on device `0x00050021` only.
- Four real levels; the quantiser has hysteresis.
- At most 4 writes a second, and only when the level changes.
- Fn-key changes are adopted; the found level is restored on exit.
- Battery rules: brightness cap and a shorter idle time.

**Razer Naga Pro** (`crates/adapters/razer-naga-pro`):
- The allow-list protocol only permits volatile 3-zone frames at Synapse's 46 ms cadence, plus reads.
- Brightness is applied in software.
- The side plate is chosen by the owner; Bluetooth is unsupported.

**Lighting service** (`app/src-tauri/src/lighting.rs`):
- Access gates per adapter.
- A separate output loop for devices without firmware effects.
- Monochrome rendering: the preview shows exactly the level sent.
- Calibration is kept per device model.
- A shared clock for desk scenes.
- Key presses are routed by keyboard: F75 keys to the F75, laptop keys to the ASUS.

**Effects:**
- New Custom brightness (keyframes) effect: curve, duration, speed, minimum and maximum, randomness, loop, ping-pong or once, start on key press, and presets.
- Ambient on monochrome keyboards: White Area Detection (default) or Screen Luminance, with controls for white level, tint tolerance, sensitivity, response curve, gamma, minimum and maximum.

**User interface:**
- Lighting page for the mouse and the laptop keyboard, in the same Synapse layout. Unsupported effects are marked.
- Brightness response card (the ASUS calibration).
- Side plate card.
- Settings → Hardware tests.
- Home → Chroma Studio is a desk canvas:
  - drag and resize devices;
  - shared or per-device layers;
  - synchronised or independent timing;
  - saved desk configurations (`profiles/desks/*.json`);
  - Apply writes each device's Advanced Effects.

**Responsive layout:**
- Breakpoints at 1180, 980, 820 and 600 px wide and 620 px high. Chroma Studio stacks its panels on narrow windows, and its canvas fits the view's height.
- The minimum window size is now 480×360, so the app fits 1024×768 at 200 %.
- No transform scaling.
- An automated sweep of 8 pages found no horizontal overflow, clipped controls or squeezed buttons at these sizes:
  - CSS sizes 512×384, 600×900, 683×512, 853×480, 911×512, 960×540, 1024×768, 1093×614, 1280×480, 1280×720, 1366×768, 1920×1080 and 2560×1440;
  - these cover 1024×768–3840×2160 at 100–200 % scaling.

**Tests:**
- Rust: `cargo test --workspace` passes. Naga 13, ASUS 13, ps-rgb 61, F75 26, app 6, profiles 5, capture 4, others.
- `cargo clippy --workspace --all-targets` is clean.
- `tsc` passes and `vite build` succeeds.

## Stage 4 repair: Naga Pro and ASUS TUF A14 working on hardware (2026-12-12)

Checkpoint before the work: git tag `checkpoint/pre-naga-asus-repair` (commit 9ba19eb, created without touching the branch) and `backups/pre-naga-asus-repair/` (previous exe and app data). Nothing committed since.

- **Naga Pro:** the control interface was never found (Windows drops the descriptor item the adapter looked for), so nothing was sent. Selection now follows OpenRGB (interface 0, mouse collection). Frames are rendered at the mouse's pace and each sent once; 23 ms over the cable (measured and observed smooth), 46 ms (Synapse) over the receiver.
- **ASUS:** G-Helper running had deferred the device as a conflict; it is now a notice. Level writes are read back, at most every 100 ms (measured). Breathing uses the keyboard's own Breathe mode (Linux/G-Helper `0x0010005A`, command B3 only, never B4). New Audio Meter effect (WASAPI loopback loudness, nothing recorded).
- **Layout:** FA401WV keyboard rebuilt from a top-down photo measurement (82 lit keys plus the unlit round power button), one zone in Chroma Studio.
- **Activation and diagnostics:** Sync on now also grants the device's permission (one switch). Connection card with Detected, Authorised, Connected, Synchronised, Responding / Communication failure, counting commands the device acknowledged. Debug timing logs (`RUST_LOG=peripheral_studio=debug`).
- Physical results: see `docs/stage4-hardware-tests.md`.

## Comprehensive update (2026-12-15), worktree `C:\Projects\PeripheralStudio-update`, branch `update/comprehensive`

- Adaptive Hardware Calibration for the Naga Pro side panel, an F75 Caps Lock indicator fallback, Chroma Studio layout root-cause fixes, Spatial Screen Mapping modes and editor, an interface motion system with a setting, a startup progress screen, and hiding-aware preview.
- Full report, verification table and the physical tests still needed: [comprehensive-update-report.md](comprehensive-update-report.md).
- Checkpoint before the work: tag `checkpoint/pre-comprehensive-update`. Not merged into the main checkout, not pushed, not launched; no hardware tests yet.
