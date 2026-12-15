# Comprehensive update: development report (2026-12-15)

Work happened in a separate git worktree, `C:\Projects\PeripheralStudio-update` (branch `update/comprehensive`). The main checkout, its uncommitted changes, `bin\` and the running Peripheral Studio were not touched. Nothing was pushed, launched or sent to a device.

- **Safe checkpoint:** tag `checkpoint/pre-comprehensive-update`. It holds the state before this work, including every uncommitted change in the main checkout at that time.
- **Updated build:** `C:\Projects\PeripheralStudio-update\target\release\peripheral-studio.exe`, also copied to `C:\Projects\PeripheralStudio-update\build\peripheral-studio.exe`. It has not been launched.

## How each item was verified

| Item | Automated verification | Needs your physical confirmation |
|---|---|---|
| Adaptive compensation maths (interpolation, red/magenta wrap, saturation, never brighter) | 9 Rust unit tests (`ps-rgb/src/adaptive.rs`) | Whether the limits you set fix the side panel |
| Adaptive profiles saved per device | Rust test (`ps-profiles`) | – |
| Adaptive card and wizard | Driven end to end in the `?demo` build (mocked hardware) | The test colours reaching the side panel; the panel's real failure points |
| Caps Lock state tracking | Rust unit test (`keyinput`) | Whether the F75's own indicator is hidden while streaming, and whether the software indicator shows on the right LED |
| Chroma Studio layout | 6 Node tests (`app/tests/layout.test.mjs`) plus the browser probe on every page, at 1000×460, 700×520, 1280×720 and 1280×800, with menus opened and closed repeatedly | – |
| Spatial screen mapping | 8 Rust tests (full display by default, Keep ratio, Fill, Custom with offset/scale/zoom, flips, per-display settings, desk placement, key sizes) plus the editor in the demo build | That the keyboard now shows the whole display |
| UI animations and the animation setting | Checked in the demo (computed durations, all four settings) | Feel on your machine |
| Startup screen, preview pause when hidden | Type-checked and built; startup screen checked in the demo | Behaviour in the real window |

**Totals:** all 155 Rust tests in the workspace pass, all 6 layout tests pass, and TypeScript has no errors. The release build compiled. A passing build or test does not mean the hardware behaves; that column is yours.

## 1. Adaptive Hardware Calibration (Razer Naga Pro)

**Where:** Naga Pro → Lighting, the card under Color calibration.

**Pipeline** (`app/src-tauri/src/lighting.rs`, the controller loop):
1. The effect is rendered.
2. Existing calibration is applied.
3. The brightness setting is applied (in the engine).
4. Adaptive compensation is applied (only to the zones the profile names).
5. The frame is transmitted.

This covers every streamed effect: static, spectrum, breathing, reactive, Chroma Studio, desk scenes and Ambient Awareness, because they are all rendered scenes.

**Interpolation** (`crates/ps-rgb/src/adaptive.rs`):
- The profile is compiled into a 360-hue × 21-saturation lookup table, rebuilt only when the profile changes.
- **Hue:** linear between neighbouring points around the hue circle, wrapping through red (360°) and magenta.
- **Saturation:** neutral colours (saturation below 15 %) use the white and grey points. Pastel and vivid colours use separate rings, blended by saturation, so a pale green is not treated like pure green.
- **How a colour is limited:** channel levels first, then a uniform scale. The uniform scale keeps hue and saturation. A colour is never made brighter than requested.
- **Safety margin:** lowers every limit by up to 30 %.

**The card:**
- On/off switch and side panel profile selection.
- Profile actions: new, rename, duplicate, reset, delete.
- Affected zones.
- The live curve, as the core computes it.
- Original / Calibration / Adaptive comparison. It resets to normal when you leave the page.
- Per-colour brightness limit, RGB channel levels and reset, plus custom points and the safety margin.
- Edits save automatically, debounced to a few writes per second.

**Storage:** `profiles/calibration/razer-naga-pro.adaptive.json`. A corrupt file is reported, never overwritten. The mouse cannot report which side panel is fitted, so selection is manual.

**The wizard:**
1. **Zone:** choose the zone. Only that zone is tested; the others keep their lighting.
2. **Colour test:** brightness, RGB channels, safety margin, live preview with HEX and RGB values, Mark as working and Mark as faulty. The colour is shown without compensation, so you find the real limit.
3. **Spectrum test:**
   - Cycling with a speed control, pause and resume.
   - Requested brightness and saturation controls.
   - Readouts: requested colour, compensated brightness, and the value actually sent to the mouse (read back from the output).
   - Comparison switch and an interactive timeline showing the calibration points.
4. **Fault report:**
   - **Mark colour as faulty** captures the intended colour and the value sent to the mouse.
   - You can widen the range on the timeline, lower the brightness until it looks right, then apply and test again.

A colour counts as working only when you press the button. Nothing claims the LED was checked.

## 2. AULA F75 Caps Lock indicator

**Investigation:**
- The F75 exposes the standard HID keyboard LED report (usage page 0x08). Its Caps Lock light is the firmware's.
- A search of the official AULA app's decompiled code found no Caps Lock read at all, so the official app never drives it either.
- The live 0x08 frames Peripheral Studio streams (Chroma Studio effects, Ambient Awareness) set every key's colour. This is the most likely reason the indicator was not visible: the firmware's indicator may be painted over by the stream.
- **Not confirmed:** whether the F75 has a separate indicator LED, and whether its firmware's indicator works during native effects. Both need your test.

**Fallback implemented** (no new keyboard command, nothing invented):
- While lighting is streamed, Peripheral Studio draws the indicator on the Caps Lock key's own LED, taken from the verified layout (the official KB.ini map). It sits above every effect and is part of frames already being sent.
- When Caps Lock is off, the key returns to the effect on the next frame (about 47 ms).
- During the keyboard's own effects nothing is streamed, and the firmware behaviour is left alone.

**Caps Lock state** (`keyinput.rs`):
- It comes from the raw-input thread that already exists: a Caps Lock key press from any keyboard, ignoring auto-repeat.
- It is re-synced with Windows' state at start-up and every 2 seconds. This is a cheap `GetKeyState` call, not USB polling; it catches changes made elsewhere, such as the on-screen keyboard.
- A reconnected keyboard gets the right state on its first frame.

**Settings:** Lighting → Caps Lock indicator: on/off, colour and brightness, with the live Windows state. The card says honestly whether the indicator is active (streaming) or standing by (the keyboard's own effect).

## 3. Chroma Studio layout and stability

**Reproduced** at 1000×460 in the demo. Focusing a control near the bottom of the studio scrolled the whole interface up, and nothing could scroll it back.

**Root causes:**
1. **Scrolling "fixed" containers.** `.content.full`, `.app` and `.cs-view` used `overflow: hidden`. That still lets the browser scroll them when focus moves or something calls `scrollIntoView`, and with no scrollbar the user cannot scroll back. They now use `overflow: clip`, which cannot be scrolled.
2. **Panels that could not shrink.** The studio grid row was content-sized, so on short windows the left panel was taller than the studio; that is what gave the hidden container something to scroll to. Now:
   - The grid row is `minmax(0, 1fr)`.
   - Each panel scrolls itself.
   - The layers list and the effect list shrink, but keep usable minimum heights.
3. **The page area growing to its content.** Once `main` was clipped rather than scrolled, it grew to its content as a flex item, which moved the same bug up to the window itself. Now `.content` has `min-height: 0` and the chrome rows never shrink. This also fixed the sub-navigation being squeezed to 1 px.
4. **Hidden checkbox and toggle inputs had no positioned ancestor.** Their containing block was the window, so they stuck out below panels, made the page itself scrollable, and focusing one scrolled the interface. Checkboxes, toggles, the panels and the app are now positioned.
5. **The sub-navigation scrolled vertically.** It scrolls sideways on narrow windows (`overflow-x: auto`), which forces vertical scrolling too. Menus inside it were clipped, and the mouse wheel could scroll the profile bar out of view. It never scrolls vertically now.
6. **Menus were drawn inside clipping containers.** All menus (profiles, calibration presets, layer menu, colour dropdown) now open through one `Popover` component. It renders into the page body at a fixed position, flips above when there is more room, stays inside the window, and closes on outside click or Escape.

Nothing is hidden and nothing is forced to scroll to the top: every control stays reachable through its own panel's scroll.

**Regression tests:**
- `app/tests/layout.test.mjs` (Node, no dependencies; `node --test app/tests/layout.test.mjs` or `pnpm test`) pins every rule above.
- `src/dev/layoutProbe.ts` runs as `await layoutProbe()` in the `?demo` build. It focuses every control on a page and checks that nothing which must stay put scrolls or leaves the window, that the sub-navigation cannot scroll vertically, and that menus stay inside the window.

## 4. Spatial Screen Mapping

**Root cause of "only half the display":**
- On a desk scene (Home → Chroma Studio), Ambient Awareness sampled each key at its position on the whole desk. A keyboard that covers half the desk therefore showed only its half of the screen.
- The rest was checked and found correct: capture uses the full output texture, the 8×8 supersampled downscale covers the whole frame, physical and logical pixels agree (DXGI works in physical pixels), monitor selection is right, and the F75 layout is normalised correctly.

**Fix:**
- Each device now maps the whole selected display across its own lighting area by default.
- Spanning one display across the whole desk is an option ("Span the display across the whole desk").

**Also fixed:** a key at the edge of a custom region also sampled colour from outside the region. Sampling is now clipped to the mapped area (the test `custom_region_offset_scale_and_zoom` caught it).

**Mapping modes:**
- **Full screen** (default): the whole display, compressed to the keyboard's shape.
- **Keep ratio:** the display at its own proportions. Keys beyond its edges stay off, and the editor says how many.
- **Fill:** every key is used and the proportions are kept, so the display's overhang is cropped.
- **Custom:** a region you choose.
- Older "Custom screen region" layers become Custom automatically.

**Editor** (Ambient Awareness layer → Sampling → Open mapping editor):
- A live low-resolution picture of the display: a 32×18 mosaic of the frames already being analysed, requested twice a second only while the editor is open.
- The sampled area: drag to move it, drag a corner to resize it.
- Every key's sampling point, placed using the key's real position and size through the core's own mapping function.
- The keyboard with the colours those points give. Click a key to see the area it samples.
- Display selection, horizontal and vertical position, independent horizontal and vertical scale, aspect lock, zoom, horizontal and vertical flip, and reset.

Settings are saved per display inside the layer, so they are kept per device profile.

## 5. Interface animation and polish

- **Motion system** (`styles/motion.css`): opacity and transform only, no animated blur and no large animated shadows. Nothing loops except progress indicators while work is actually running.
  - Timings: press 90 ms, hover 140 ms, pop-ups 160 ms, pages 200 ms, modals 220 ms.
  - Covered: buttons, toggles, checkboxes, slider thumbs, menus and pop-ups (they grow from their anchor), modals, page and tab changes (each page enters with a short fade and lift), wizard steps, tooltips (short delay), status messages, empty states, device tiles.
  - Transitions start from their current state, so rapid clicks reverse cleanly. Input is never delayed.
- **Setting:** Settings → General → Interface → Animations: Match Windows (default, follows the Windows reduced-motion preference), Full, Reduced (fades only) or Off. The lighting preview and the device frame rates are unaffected.
- **Startup screen:** shows the real initialisation steps (connecting to the core, detecting devices, loading settings) with their own timings, a count of finished steps, elapsed time and Retry on failure. It appears only if start-up takes over 250 ms; nothing is delayed artificially. It also replaces the misleading "No supported devices connected" that briefly showed before the first device scan finished.
- **Reusable feedback components:** `Activity.tsx` provides an activity feed and a progress bar (determinate only when the total is known). The adaptive and mapping work follows the existing card, pill, segmented and wizard styles. No gradients, glass or glow were added.

## 6. Performance

- **Preview frames** are no longer requested while the window is hidden or minimised; the lighting itself keeps running. The connection and ambient status refreshes also skip while hidden.
- **Adaptive compensation** is a table lookup per LED, rebuilt only when the profile changes. Profiles with no limits skip it entirely.
- **Settings writes are debounced:** the Caps Lock indicator (200 ms) and the adaptive card (350 ms).
- **Mapping editor:** the display picture reuses frames that are being analysed anyway, and is requested only while the editor is open and visible.
- **Frame queues:** the output already keeps only the latest frame, so frames never pile up; the Naga output already skips frames it has sent. The F75 needs live frames repeated (its firmware drops live mode otherwise, see the adapter docs), so identical F75 frames are deliberately still sent.
- No performance improvement is claimed: nothing was measured on your hardware in this session.

## Files

**New:**
- `crates/ps-rgb/src/adaptive.rs`
- `app/src/components/Activity.tsx`, `app/src/components/Popover.tsx`, `app/src/components/Startup.tsx`
- `app/src/dev/layoutProbe.ts`
- `app/src/lighting/AdaptiveCard.tsx`, `app/src/lighting/AdaptiveCurve.tsx`, `app/src/lighting/AdaptiveWizard.tsx`, `app/src/lighting/adaptive.ts`, `app/src/lighting/CapsCard.tsx`, `app/src/lighting/ScreenMappingEditor.tsx`
- `app/src/motion.ts`, `app/src/styles/motion.css`
- `app/tests/layout.test.mjs`

**Modified:**
- Rust:
  - `crates/ps-rgb/src/ambient.rs`, `crates/ps-rgb/src/effects.rs`, `crates/ps-rgb/src/lib.rs`
  - `crates/ps-profiles/src/lib.rs`
  - `app/src-tauri/src/lighting.rs`, `app/src-tauri/src/keyinput.rs`, `app/src-tauri/src/main.rs`
- Frontend:
  - `app/src/App.tsx`, `app/src/main.tsx`, `app/package.json`, `app/src/styles/app.css`, `app/src/dev/demo.ts`
  - `app/src/components/ColorPicker.tsx`
  - `app/src/desk/DeskPage.tsx`
  - `app/src/lighting/`: `AmbientEditor.tsx`, `CalibrationCard.tsx`, `ConnectionCard.tsx`, `EffectEditor.tsx`, `ProfileBar.tsx`, `api.ts`, `state.tsx`
  - `app/src/pages/`: `LightingPage.tsx`, `Settings.tsx`, `SoftLightingPage.tsx`, `StudioPage.tsx`

The F75 protocol, effects, profiles and Chroma integration were not rewritten. The Caps Lock indicator only adds one colour to frames that were already being streamed.

## Known hardware limitations

- The Naga Pro cannot report which side panel is fitted, so the adaptive profile is chosen by hand.
- Adaptive compensation can only lower brightness and channel levels. If the panel's fault turns a colour red at every level, no setting can fix that colour.
- The F75 Caps Lock fallback works only while Peripheral Studio streams lighting. During the keyboard's own effects, the firmware decides.

## Remaining issues and open questions

- The Caps Lock behaviour depends on how the F75 firmware handles its indicator. See tests 4–7 below.
- The mapping editor's key colours are an approximation (a plain average of the mosaic). The real lighting also gives vivid colours more weight.
- `clippy` was not run on the full workspace in this session, to keep CPU use low.

## Tests that need you (in order, after you allow launching the new build)

1. Start the new build from the build folder while the old one is closed. Only one instance can own the devices.
2. Naga Pro → Lighting → Adaptive hardware calibration → Set up.
   - Pick the side panel and run the colour test. Confirm the side panel shows the test colours and the wheel and logo keep theirs.
   - Mark the levels that work.
   - In the spectrum test, check whether any colour still turns red.
3. Switch between Original, Calibration and Adaptive and confirm the difference on the side panel.
4. F75 with a keyboard effect running: press Caps Lock. Does the firmware's indicator show?
5. F75 with a Chroma Studio effect: press Caps Lock. The Caps Lock key should turn the indicator colour and go back to the effect when Caps Lock is off.
6. Same with Ambient Awareness.
7. Unplug and replug the F75 with Caps Lock on: the indicator should come back.
8. Ambient Awareness with Spatial mapping: confirm the keyboard shows the whole display. Try Keep ratio, Fill and a Custom region.
9. Chroma Studio: resize the window small and use every panel. Nothing should move out of reach.
