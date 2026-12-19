<!-- fields
MANUFACTURER | Manufacturer | e.g. Keychron
DEVICE_MODEL | Device model | e.g. Q1 Pro
DEVICE_ID | Peripheral Studio device id | e.g. aula-f87 (the device page shows it; blank if the device is new)
DEVICE_TYPE | Device type | keyboard, mouse, mousepad
PHYSICAL_DIMENSIONS | Physical dimensions | e.g. 327 × 145 mm
KEY_COUNT | Key count | e.g. 84
REGIONAL_LAYOUT | Regional layout | ANSI, ISO (UK), ISO (DE), JIS, …
LIGHTING_ZONES | Lighting zones | per-key, side strip, logo, underglow, …
REFERENCE_IMAGES | Reference images | links to official photos or spec sheets
LED_POSITIONING | LED positioning | what you know about LED order
-->
# Create an accurate device layout for Peripheral Studio

You are drawing a peripheral for Peripheral Studio, a free, open-source RGB app. Layouts are data: the app draws the device from them, users select keys and zones on the drawing, and effects use the real positions of the LEDs. A layout never changes how the device is driven.

## The device

- **Manufacturer:** {{MANUFACTURER}}
- **Model:** {{DEVICE_MODEL}}
- **Peripheral Studio device id:** {{DEVICE_ID}}
- **Type:** {{DEVICE_TYPE}}
- **Physical dimensions:** {{PHYSICAL_DIMENSIONS}}
- **Key count:** {{KEY_COUNT}}
- **Regional layout:** {{REGIONAL_LAYOUT}}
- **Lighting zones:** {{LIGHTING_ZONES}}
- **Reference images:** {{REFERENCE_IMAGES}}
- **LED positioning:** {{LED_POSITIONING}}

{{include:_rules.md}}

## 1. Learn the layout format

1. Clone `https://github.com/beeters2345-cloud/Peripheral-Studio-Community` and `https://github.com/beeters2345-cloud/Peripheral-Studio` (`git switch alpha`).
2. Read `docs/layouts.md` (community repository) and the schema `schemas/layout.schema.json`.
3. In the main repository read `crates/ps-devices/src/schema.rs` (`KeyboardLayout`, `Row`, `Zone`) and `crates/ps-devices/src/lib.rs` (`keyboard_keys`, `keyboard_layout`, `zone_layout`, `apply_layout`). Look at a built-in keyboard such as `crates/ps-devices/devices/aula-f87.json` and a mouse such as `crates/ps-devices/devices/razer-cobra-pro.json`.
4. The drawing components are `app/src/devices/KeyboardCanvas.tsx`, `app/src/devices/MouseCanvas.tsx` and `app/src/devices/ZoneCanvas.tsx`; they scale any layout to the space available.

## 2. Measure

- Keyboards use key units: 1u = 19.05 mm, the pitch of a standard key. Write each row with real widths (`Tab:1.5`, `Caps:1.75`, `LShift:2.25`, `Space:6.25`) and gaps (`:0.25` between the function-key groups, `:0.5` before a navigation cluster). Row `y` values are in key units from the top; a function row separated by a gap starts at `y: 0` and the number row at `y: 1.25` (check your device).
- ISO keyboards: the tall Enter, the short left Shift and the extra key beside it. JIS: the extra keys around Space and the short Backspace.
- Knobs, extra buttons, indicator LEDs and logos are `extras` (drawn, not lit) unless they have an LED.
- Mice and mousepads are drawn in millimetres: `size: [width, height]`, an SVG `outline` path, and each lighting zone as a rectangle where it physically is (logo, wheel, side strips, underglow, mousepad edges).
- `led` is the LED slot the protocol uses for that key or zone. For devices Peripheral Studio drives, keep the slots the device definition uses; ask in the pull request if you are unsure. For drawing-only devices it may be omitted.
- Set `art.accuracy` honestly: `traced` (from a scan or official drawing), `measured` (from the device with calipers), `approximate` (from published dimensions and photos).

## 3. Write the layout package

```
packages/layouts/<package-id>/
  extension.json   contents [{ "kind": "device-layout", "path": "layout.json" }]
  layout.json      { "format": 1, "device": "{{DEVICE_ID}}", "keyboards": [ { "variant": "{{REGIONAL_LAYOUT}}", "rows": [ … ] } ] }
                   or, for mice and mousepads: { "format": 1, "device": "…", "size": [w, h], "art": { … }, "zones": [ … ] }
  README.md        sources of every measurement, what is approximate
```

If the device is not in Peripheral Studio at all, it needs a device definition first: see the device compatibility prompt, or put a `device-definition` and the layout in the same package.

The example `packages/layouts/io.github.peripheral-studio.wooting-60he-iso/` adds an ISO drawing to a keyboard that another package defines, and declares that package as a dependency.

## 4. Check it

1. `node tools/validate.mjs packages/layouts/<package-id>`, then the app's own checks: `cargo run -q -p ps-extensions --example validate -- <path to the package>` from the main repository.
2. Install it with **Community › Create › Import local package** and open the device page: every key where it belongs, nothing overlapping, labels readable, zones on the right parts. Look at it next to other devices in Home › Desk at the right relative size.
3. If you have the device, light single keys and zones from the lighting editor and confirm the right physical LED lights.

{{include:_submit.md}}

## 5. Report

List the variant(s), the sources of each measurement, the accuracy level, what was checked on the real device and what was not, and screenshots of the device page.
