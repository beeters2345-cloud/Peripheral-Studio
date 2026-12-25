# Feature matrix (Stage 1 draft, 2026-12-11)

How each feature of the reference apps maps into our Synapse-style UI, and its support class for the owner's devices.

Support classes (brief §7): **HW** native hardware · **SW** software emulation (needs the app/service running) · **Wired** wired connection only · **Svc** needs the background service · **N/A** physically unsupported · **TODO** not yet implemented · **Unverified** protocol known from other projects, not yet confirmed on this hardware.

Nothing below is implemented yet, so every row is also TODO. The class column describes the intended behaviour.

## Synapse page structure to reproduce (observed in Synapse 4.0.896)

- Top app tabs: app home · Settings · one tab per device.
- Header: back/forward/refresh, centred page title, utility icons (app explorer, settings, account).
- Home sub-tabs (pills): Dashboard · (Gamer Room) · Devices & Modules · Global Shortcuts.
- Device page header: profile dropdown + profile actions, onboard-memory indicator, pill tabs, battery % + charging state, help.
- Content: centred cards with a coloured section title (green in Synapse → **white** for us), help "?" per card, sliders with a value bubble, toggles, segmented pills (Quick/Advanced, Standard/Hypershift).
- Chroma app: Dashboard · Devices & Modules · Chroma Apps. Quick effects, Advanced effects (Chroma Studio), Screen Sync, Visualizer, Mood analyzer.

## AULA F75 → device tabs

| Our tab (Synapse name) | Feature | Source in AULA app | Class |
|---|---|---|---|
| **Customize** | Key remap: keyboard keys, modifiers, keypad | Key assignment › Keyboard | HW (keymap layer write `0x03`): Unverified |
| | Mouse actions (L/R/M, fwd/back, scroll, double-click) | › Mouse | HW: Unverified |
| | Multimedia (play, volume, mail, calculator…) | › Multimedia | HW (consumer codes) |
| | Windows commands (lock, show desktop, task manager…) | › Commands | HW for codes the firmware has. Others SW |
| | Key combinations / shortcuts | › Key combination | HW: Unverified |
| | Macro on a key (play N, while held, toggle) | › Macro | HW (wired `0x05` decompiled only): Unverified. SW fallback |
| | Launch application, profile switch, lighting control | not in AULA app | SW + Svc |
| | Disable key / restore default | › Disable, Reset Key | HW |
| | Layers: Default / FN1 / FN2 / Tap | layer selector | HW (4 layers in firmware): Unverified for FN2/Tap |
| | Hypershift-style secondary layer | Synapse concept | map onto FN layer (HW) |
| | Knob: media vs lighting mode | lighting block byte 26 | HW: Unverified |
| | Essential-key lockout protection + recovery | — | SW (our safeguard) |
| **Lighting** | 14 hardware effects + per-key + Off (the AULA app's list) | Light effect list | HW: implemented, **awaiting hardware test** |
| | Brightness 0-9, speed 0-4, colour / multicolour | sliders, swatches | HW: implemented, awaiting test. No direction setting exists in firmware |
| | Per-effect palette colours | colour wheel, custom colours | HW (`0x0A`): implemented from capture, awaiting test |
| | Per-key static colours (Self-define) | drag-select painting | HW wired `0x06`: implemented from capture, awaiting test |
| | Side light bar mode | lighting block byte 18 | HW: Unverified |
| | Advanced effects → RGB Studio | Synapse "Advanced Effects" | SW (live stream `0x08`, ≤21 fps wired): implemented, awaiting test |
| | Switch off lighting when display off / idle | Synapse feature | SW + Svc |
| **Performance** | Debounce (stages) | Settings › Debounce | HW: Unverified (offset unknown) |
| | Adjustable actuation / rapid trigger | Synapse (analog keyboards) | **N/A** (mechanical switches) |
| | Polling rate | Synapse | N/A unless found in protocol (shown disabled) |
| | Win-key lock | lighting block byte 15 | HW: Unverified |
| | OS mode (Windows/Android/Mac) | Fn+Q/W/E, byte 27 | HW: Unverified |
| | Tap function + sensitivity | Settings › Tap | Unverified (protocol unknown) |
| **Power** | Sleep timer 60-1200 s / never | Settings › Sleep, byte 24 | HW, applies **wireless only** |
| | Battery level | dongle `0x4A`, Bluetooth battery | **Wireless only** (cable reports none): Unverified |
| **Music** (inside RGB Studio) | Audio-reactive presets, gain, smoothness | Music page | SW (WASAPI loopback) + live stream |
| **Macros** (app-level, Synapse "Macros" module) | Record/edit, delays, mouse moves, loops | Macro edit panel | SW editor. HW storage Unverified |
| **Profiles** | Add/delete/import/export/copy/rename | profile bar | SW (local JSON). Onboard slots: Unverified |
| **Device info / settings** | Model, firmware version, factory reset | Settings › Device info, Reset | Firmware read via `0x82` verified. Reset `0x11` (gated behind confirmation) |
| — | Firmware update, cloud sharing, accounts | AULA app | **Excluded** (no flashing, no accounts) |

## Razer Naga Pro → device tabs (Stage 6)

| Tab | Features | Class |
|---|---|---|
| Customize | Button remap, Hypershift, side-plate layouts (2/6/12) and auto-detect | Implemented, protocol verified; plate detection unconfirmed on firmware 2.02; no test on the real mouse yet |
| Performance | 5 DPI stages 100-20000, polling 125/500/1000 | Implemented (HW), protocol verified; no test on the real mouse yet |
| Lighting | 3 zones (logo, scroll, thumb grid), brightness, effects, off when display off/idle | HW + SW. LampArray path possible |
| Power | Sleep 1-15 min, low-power threshold 5-100 %, battery and charging | HW (OpenRazer) |
| Calibration | Surface profiles, lift-off distance 1-10, asymmetric cut-off | Unverified: needs captures |
| Onboard profiles, macros | | Unverified |

## Cross-device (RGB Studio / Chroma)

| Feature | Class |
|---|---|
| Layered effects, selection tools, gradients, palettes, undo/redo, import/export | SW |
| Static / Breathing / Spectrum / Wave / Reactive / Ripple / Starlight / Fire / Wheel / custom | SW render → live stream. Some also map to native HW effects |
| Audio visualisation | SW (WASAPI loopback) |
| Screen-reactive (ambient) | SW (DXGI Desktop Duplication or WGC, measured in Stage 5) |
| Sync across devices | SW + Svc |
