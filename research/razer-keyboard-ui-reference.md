# Razer keyboard Lighting page and Chroma Studio: UI reference (2026-12-12)

Why this file exists: the owner has no Razer keyboard, so the Synapse install on this PC (Naga Pro only) cannot show the keyboard pages. These notes come from Razer's own support articles and from third-party screenshots of real keyboards. The images themselves stay local in `research/screens/razer-ref/` (gitignored): they are Razer's copyrighted UI, used only as study material.

## Sources

| File (local) | What it shows | Source |
|---|---|---|
| `13870-2.png` | Chroma App → **STUDIO** tab, labelled A-L (Synapse 4 era) | Razer support answer 13870 "How to use Chroma Studio on Razer Chroma App" |
| `13862-3.png` | Synapse 4 LIGHTING tab (Blade Pro 17) | Razer support answer 13862 "How to configure RGB on a Razer device with Razer Synapse 4" |
| `s4-notebookcheck-s.png` | Synapse 4 LIGHTING tab, **BlackWidow V4 Low-profile TKL** (keyboard) | notebookcheck.net review |
| `s4-aurasync.png` | Synapse 4 LIGHTING tab, Razer Cobra (Quick Effects: Static) | aurasync.net guide |
| `s4-bwv4pro75.png` | Synapse 4 CUSTOMIZE tab, **BlackWidow V4 Pro 75%** (keyboard image, profile bar, sub-tabs) | danamic.org (RazerCon 2024) |
| `bwv4-40/41/42/43.png` | Synapse 3 pages of the **BlackWidow V4 75%**: Customize, Lighting (Wheel, Starlight), Chroma Studio with a 75 % board | overclockers.ua review |

## Synapse 4 device page chrome (keyboard)

- Row 1: app tabs (SYNAPSE, then one tab per device, e.g. "BLACKWIDOW V4 PRO 75%"), window controls right.
- Row 2: back / forward / refresh left, device name centred in caps ("RAZER BLACKWIDOW V4 PRO 75%"), apps grid / settings / account right.
- Row 3: profile icon + profile dropdown + on-board memory icon on the left; centred pill sub-tabs **CUSTOMIZE · LIGHTING · (OLED) · POWER** (keyboard-specific; the active pill is filled); battery % on the right for wireless boards.
- Our app already has this chrome (Stage 2); the accent is white instead of Razer green.

## Synapse 4 LIGHTING tab (keyboard)

Two-column grid of dark cards on the dotted background, each card with a `?` help icon top-right and a coloured uppercase title.

Left column:
1. **BRIGHTNESS** + on/off toggle. Slider 0-100 with the value in a filled bubble above the thumb, `0` and `100` under the ends.
2. **SWITCH OFF LIGHTING**: checkboxes "When display is turned Off" and "When idle for (minutes)", slider 1-15 with bubble (dimmed until the idle box is ticked). Laptops add Plugged In / On Battery segmented tabs.

Right column:
3. **EFFECTS**: segmented pill **Quick Effects | Advanced Effects**; under it the text "Quick effects are presets that can be saved to a device's profile and synced with other supported Razer Chroma-enabled devices."; a dropdown with the effect; next to it the Chroma ring icon and "Apply to other Chroma-enabled devices" (or "Only one Chroma-enabled device is connected"). Below that, controls that **depend on the effect**:
   - Static: `Color` swatch dropdown.
   - Wave: `Direction` two-icon pill (← → or ↻ ↺).
   - Wheel: `Direction` ↻ / ↺.
   - Starlight: `Color 1`, `Color 2` swatches, `Random Color` checkbox, `Duration` slider SHORT / MEDIUM / LONG.
   - Breathing: Color 1 / Color 2 / Random.
   - Reactive: Color + Duration.
   - Spectrum Cycling: nothing.
   Quick Effects list (keyboard): Ambient Awareness, Audio Meter, Breathing, Fire, Reactive, Ripple, Spectrum Cycling, Starlight, Static, Wave, Wheel (alphabetical). Advanced Effects: a dropdown of saved Chroma Studio effects plus a button to open Chroma Studio.

The Synapse 4 keyboard LIGHTING tab shows no keyboard image; the CUSTOMIZE tab does. Our Lighting page keeps a live keyboard preview above the cards because the owner asked for one; it uses the same card style.

## Chroma Studio (Chroma App → STUDIO, answer 13870 labels)

- **Top bar**: Chroma profile dropdown (G) and `…`; centre "CHROMA STUDIO" title; help.
- **Left panel**:
  - **EFFECT LAYERS** (A) header with *Add Group* (C) folder+ icon. Each row: eye (visibility), effect icon, name, `…` menu → Rename (Ctrl+E), Change Effect, Duplicate (Ctrl+D), Delete. Selected row highlighted, accent-coloured name. Drag to reorder; top of the list is drawn on top.
  - Footer icons under the list: new group (folder), duplicate, delete.
  - **ADD EFFECT** (B) grid, 3 columns of icon tiles: Ambient Awareness, Audio Meter, Breathing, Fire, Reactive, Ripple, Spectrum Cycling, Starlight, Static, Wave, Wheel.
- **Canvas** (centre, darker): Quick Selections dropdown (F) top-left; tool group (H) centred: select arrow, paint brush, fill/eraser bucket, move/pan; trash (clear selection) after a divider; undo/redo (J) top-right of the canvas. The device is drawn large; keys show the composited colours. Bottom bar (I): play/pause preview, mute keyboard input (test keys), keyboard icon, zoom − / + and a % dropdown, a recentre button.
- **Right panel** (K) **EFFECT PROPERTIES**: effect icon + name header with a reset arrow. Collapsible sections with `?`:
  - **COLOR**: one or two colour dropdown swatches plus `Random`, or a spectrum bar for rainbow effects.
  - **PROPERTIES**: effect-specific (Duration curve for Breathing, Speed 0-360 with numeric spinner for Wheel/Wave, Center Point picker, Direction ↻ ↺ pill, Width…).
  - **PLAYBACK**: Start (At Random Times / On Key Press / …), End (Never / …).
- **SAVE** (L) bottom-right.

Behaviour notes from Razer's text: "Effect Layers – the added effects will be listed in this section"; "Quick Selections – presets of pre-selected LEDs"; "Tools – tools for selection and editing"; "Preview and Zoom – adjusting preview speed and zoom percentage"; "Effect Properties – color, speed, and more".

## Mapping decisions for Peripheral Studio

- Keep the white accent everywhere Razer uses green (titles, active pills, sliders, selected layer, SAVE).
- The F75's own (firmware) effects are the Quick Effects: they are listed under their AULA names with a "Keyboard" (hardware) badge. Effects the firmware cannot draw (Wave with a direction, Wheel, Fire, Ripple, Audio Meter…) are offered as software effects with a "Software" badge; they run only while Peripheral Studio runs.
- Advanced Effects selects a Chroma Studio scene, which is always software rendered (live frames).
