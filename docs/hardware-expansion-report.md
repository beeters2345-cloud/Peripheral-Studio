# Hardware expansion: report

Branch `feature/hardware-expansion`. Written 2026-12-17.

**No new device has been tested on hardware.** No Razer mouse other than the Naga Pro, no Razer mousepad, and no AULA keyboard other than the F75 was connected. Everything below about the new devices was checked with simulated devices, automated tests and reference material only.

## 1–7. Counts

Generated from the device database (`docs/hardware-compatibility.md` has the full tables).

| | Products |
|---|---|
| Researched and in the database | 113 |
| Genuine implementations (can be controlled) | 101 (3 verified + 53 implemented-unverified + 45 partial) |
| Physically verified | 3: AULA F75, Razer Naga Pro, ASUS TUF A14 keyboard (all earlier work) |
| Implemented, physically unverified | 53 (46 mice, 7 mousepads) |
| Partial support | 45 (44 mice, 1 mousepad) |
| Detection only | 12 (10 AULA keyboards, 2 very old Razer mice) |
| Unsupported | 0 in the database. Models with no reliable facts were left out, not added as placeholders. |

"Partial" means at least one advertised feature is missing or uncertain: the sources disagree on LED count or frame type, DPI is one byte only, or no lighting commands are documented (for example the Pro Click family, which has no RGB).

## 8–10. Implemented devices

**Razer mice, implemented and unverified (46):**
- Abyssus Elite (D.Va Edition), Abyssus Essential.
- Basilisk, Basilisk Essential, Basilisk Ultimate, Basilisk V2, Basilisk V3, Basilisk V3 Pro, Basilisk V3 Pro 35K, Basilisk V3 X HyperSpeed, Basilisk V4 Pro, Basilisk X HyperSpeed.
- Cobra, Cobra Pro.
- DeathAdder Elite, DeathAdder Essential (2017, 2021 and White Edition), DeathAdder V2 Mini, DeathAdder V2 Pro, DeathAdder V3, DeathAdder V3 HyperSpeed, DeathAdder V3 Pro (two USB revisions).
- Diamondback Chroma.
- Lancehead, Lancehead Tournament Edition, Lancehead Wireless.
- Mamba, Mamba Elite, Mamba Hyperflux, Mamba Tournament Edition.
- Naga Classic, Naga Hex V2, Naga Left-Handed Edition 2020, Naga Pro V3, Naga Trinity, Naga V2 HyperSpeed.
- Orochi V2.
- Viper, Viper 8KHz, Viper Mini, Viper Ultimate, Viper V2 Pro, Viper V3 HyperSpeed, Viper V3 Pro.

**Razer mice, partial (44):**
- Abyssus 1800, 2000, 2014 and V2.
- Atheris.
- Basilisk Mobile, Basilisk V3 35K, Basilisk V3 Pro 35K Phantom Green Edition.
- Cobra HyperSpeed.
- DeathAdder 1800, 2000, 2013 and 3500, DeathAdder Chroma, DeathAdder V2, DeathAdder V2 Lite, DeathAdder V2 X HyperSpeed, DeathAdder V4 Pro.
- HyperPolling Wireless Dongle.
- Imperator 2012.
- Mamba 2012, Mamba Wireless.
- Naga, Naga 2012, Naga 2014, Naga Chroma, Naga Epic, Naga Epic Chroma, Naga Hex, Naga Hex (Red), Naga V2 Pro, Naga X.
- Orochi, Orochi 2013, Orochi V2 2026.
- Ouroboros.
- Pro Click, Pro Click Mini, Pro Click V2, Pro Click V2 Vertical Edition.
- Taipan.
- Viper Mini Signature Edition, Viper V3 Pro SE, Viper V4 Pro.

**Razer mice, detection only:** DeathAdder 3.5G and Orochi 2011 (no transaction id is documented).

**Razer mousepads:**
- Implemented and unverified: Firefly, Firefly V2, Firefly V2 Pro, Goliathus, Goliathus Chroma 3XL, Goliathus Extended, Strider Chroma.
- Partial: Firefly Hyperflux.

**AULA keyboards:**
- Verified: F75, which keeps its own unchanged adapter.
- Detection only, sharing the F75's USB ids (told apart by the model id in the keyboard's identity reply when wired, or by your choice when on the receiver): F87, F87 Pro, F99, F99 Pro, F108, H108.
- Detection only, on a different controller (SONiX, told apart by the USB product string): F75 Max, F98 Pro, F108 Pro, S75 Pro.

Researched but not added to the database. Each is listed with its reason in `research/devices/aula-keyboards.json`:

- **The model exists, but its USB ids or model id are unknown:**
  - F65 (shares the F75's USB ids, and its model id is unknown, so it cannot be told apart).
  - F65 Pro, F68, F75 Pro, F75 HE, L99.
  - The HERO and WIN HE series, MINI 60HE, AG60, AG75, NEOS 75 and F98X.
- **Ids from a single unverified source only:** S99 Pro, F2088, F2067 and F3261. Adding these could wrongly claim another product. 4348:7FFF in particular is a generic chip-maker id.
- **No reliable source that the product exists:** F2068 and WIN84.

A model name alone was not enough to add a device.

## 11. Lighting zones per device

Every controllable Razer device is addressed per LED, in the order OpenRGB and OpenRazer document. The database lists each zone's LED index, its position and its shape. The full list is in `docs/hardware-research.md`, and `crates/adapters/razer-chroma/src/tests.rs` checks that every Razer definition's frames cover its zones. LEDs that the hardware links together are drawn as one zone. LED **positions and running direction are estimated** for every new model; you can check them with Identify lighting zones.

## 12. Hardware features implemented

- **Lighting:** software effects streamed as volatile frames. Nothing is stored on the device, frames are rate-limited, duplicate frames are skipped, and the device is switched to software mode once. The same pipeline already drives the Naga Pro, so every existing effect, Chroma Studio, Ambient Awareness, Audio meter, colour calibration and per-zone adaptive calibration now also work for these models.
- **DPI:** separate X and Y values, limited to the sensor's range. Sent only when you press Apply.
- **Polling rate:** only rates the model offers, including HyperPolling up to 8000 Hz. Sent only when you press Apply.
- **Battery and charging state:** read only.
- **Model choice:** shown when several products share the same USB ids.
- **Not implemented:** DPI stages, button remapping, macros, onboard profiles, idle timeout, lift-off distance and side-panel detection. The protocol facts for these are documented, but they were not built in this round.

## 13–15. Drawings

- **Keyboards:**
  - F75: unchanged.
  - F75 Max: its own layout, measured from the AULA manual (accuracy "reference"). Esc is 1.05 units wide, the function row has its own gaps, and the drawing includes the 0.85-inch screen, the knob and the Caps Lock light.
  - F87, F87 Pro, F99 and F99 Pro: their own TKL and 96 % layouts, marked approximate. The numpad + and Enter keys are two rows tall.
  - Only ANSI is drawn. No ISO or JIS AULA layout was documented.
- **Mice:**
  - Each model has its own outline: right-handed, ambidextrous or left-handed, at its length and width, with buttons, wheel and DPI buttons.
  - Models with researched dimensions use them; the others say "generic outline".
  - The Naga family shows its side panel. The Naga Pro keeps its existing drawing with side panels.
  - Only a top view is drawn.
- **Mousepads:** each perimeter LED is drawn in hardware order, clockwise from the top left. That order is estimated.
- **Checked:** by eye in the development gallery (`?gallery`) at two or three widths each. They were compared with official product photos for proportions only, not measured pixel for pixel.

## 16. Screenshots

These are simulated devices on the development build.

- `docs/screenshots/devices/cobra-pro-lighting.jpg`
- `docs/screenshots/devices/cobra-pro-performance.jpg`
- `docs/screenshots/devices/cobra-pro-led-order.jpg`
- `docs/screenshots/devices/firefly-v2-lighting.jpg`
- `docs/screenshots/devices/firefly-v2-led-order.jpg`
- `docs/screenshots/devices/aula-f75-max-overview.jpg`
- `docs/screenshots/devices/aula-f75-max-drawing.jpg`

## 17–18. Research sources and licences

- **Where the sources are recorded:** in `docs/hardware-research.md` (generated), for every device.
- **Main sources:**
  - OpenRazer and OpenRGB (GPL-2.0).
  - libratbag and Polychromatic.
  - AULA manuals and product pages.
  - Small community AULA projects.
- **Licence audit:**
  - From GPL projects, only facts were taken: USB ids, command numbers, LED counts and order. No code was copied, so Peripheral Studio stays Apache-2.0.
  - No new third-party dependency was added.
  - No vendor binaries are included, and no proprietary or leaked code was used.

## 19. Automated tests

| Suite | Result |
|---|---|
| Rust workspace (`cargo test --workspace`) | 239 pass, 0 fail |
| `ps-devices` (database) | 15 pass: valid definitions, shared-id rules, layouts, F75 vs F75 Max, community-definition checks, generated docs are current |
| `razer-chroma` (protocol and simulated mouse) | 23 pass: frame encoding, Cobra Pro's 11 LEDs, duplicate and rate limits, retries, unplugging, DPI and polling limits, every definition's frames |
| `ps-discovery` detection | 3 pass: product-string matching, the Apple dongle id never matched, no double claims |
| `aula-f75` | 13 pass, including the new model-id mapping test |
| TypeScript type check | Clean |
| UI layout tests (`node --test`) | 6 pass |

## 20. Physical hardware tests

None for the new devices. Nothing was sent to any device during this work.

The F75, Naga Pro and ASUS adapters send exactly what they did before. Their only code changes are:
- They now name their database entry, and the drawing field is left empty for them.
- The F75 reuses its existing read-only identity read to recognise sibling models.

## 21. Performance

- **Database load:**
  - The first load parses all 113 definitions in 25 ms in a debug build, and only when a device is first described.
  - All drawings are laid out in 2.1 ms.
- **Size:**
  - The program grows from 18.1 MB (the published v0.1.0) to 19.1 MB (this branch). That is about 380 KB of definitions plus the new protocol and interface code.
  - The 450 KB development gallery file is not included in release builds (checked in the built interface).
- **Hardware traffic:** frames are only sent when they change, at the device's own frame-time limit (33 ms wired, 46 ms wireless by default).
- **Not measured:** app start-up time, memory and CPU before and after. That would have meant starting the app on your computer while you were using it.

## 22. Remaining limitations

- No physical tests of any new model.
- LED positions and order are estimated.
- The F75 Max and the other SONiX AULA models are detection only.
- No remapping, macros or DPI stages.
- Bluetooth is refused for the new Razer models.
- On Linux, nothing about the new models has been tested.

## 23. Files

- **New crates:**
  - `crates/ps-devices`: the database, schema, validation and doc generation.
  - `crates/adapters/razer-chroma`: the shared Razer protocol, allow-list and simulated mouse.
- **New frontend files:** `ZoneCanvas.tsx`, `PerformanceCard.tsx` and `dev/Gallery.tsx`.
- **Generators:** `tools/devices/gen_razer.py` and `gen_aula.py`.
- **Research:** `research/devices/`.
- **New docs:** `docs/device-definitions.md`, `docs/hardware-research.md` and this report.
- **Generated:** `docs/hardware-compatibility.md` and `packaging/linux/70-peripheral-studio.rules`.
- **Changed:**
  - Discovery: `ps-discovery`, with the new `detect.rs`.
  - `ps-core`: the mousepad kind, drawings and model choice.
  - The lighting service: Razer database models, the DPI and polling commands, and model choice.
  - Device pages, Settings → Hardware tests and the dashboard labels.

## 24. Build

Same as before (`docs/dev-environment.md`). The separate build of this branch is in `build-hardware\peripheral-studio.exe` (not committed). It has not been launched.

## 25. Compatibility documentation

`docs/hardware-compatibility.md`, generated from the database by `UPDATE_DOCS=1 cargo test -p ps-devices`.

## Priority device status

### Razer Naga Pro

- **Unchanged:** the verified adapter, three LEDs (wheel, logo, side panel), side panels and the per-zone adaptive calibration.
- **New:** the adaptive calibration card now also works on other zoned devices, but never shares the Naga's settings with them.
- **Still missing:** DPI, polling, battery display and remapping. These are not built for the Naga Pro's own adapter yet; the new Performance page covers only the new database models.
- **Verified:** lighting (earlier). Not verified: side-panel calibration (awaiting your check).

### Razer Cobra Pro

- **Ids:** 1532:00AF wired and 1532:00B0 HyperSpeed. Bluetooth is refused.
- **Lighting:** 11 LEDs addressed one by one: logo, scroll wheel and 9 underglow LEDs, using extended frames with transaction id 0x1F.
- **Controls:** DPI 100–30 000 with separate X and Y, polling at 125, 500 or 1000 Hz, battery and charging state.
- **Status:** implemented, **not verified**. The underglow LED positions and direction are estimated.
- **Missing:** remapping, macros and DPI stages.

### Razer Firefly V2

- **Ids:** 1532:0C04, wired.
- **Lighting:** 19 perimeter LEDs addressed one by one (transaction id 0x3F, extended frames), drawn clockwise from the top left. The order is estimated, and the database says so.
- **Status:** every lighting effect is available. Implemented, **not verified**. There is no DPI or battery, because the pad has none.

### AULA F75

- **Unchanged:** the verified adapter, the per-key lighting and its existing drawing.
- **New:** when the identity check finds a different model id (a sibling on the same USB ids), the keyboard is shown read-only as that model instead of being refused. On the receiver you can choose the model.

### AULA F75 Max

- **Ids:** 0C45:800A, wired. It is recognised only by the USB product string "F75Max", because three other AULA models share that id. Its dongle (05AC:024F, an Apple id) is deliberately not matched.
- **Drawing:** its own ANSI layout with the screen, knob and Caps Lock light, measured from the manual.
- **Status:** **detection only.** Its SONiX protocol is not documented well enough to send anything safely, so it has no lighting, screen or knob control.
