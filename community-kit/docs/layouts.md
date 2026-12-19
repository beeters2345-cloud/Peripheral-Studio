# Device layouts

A layout package redraws a device Peripheral Studio already knows (a built-in definition or one from a community package). It never changes how the device is driven. Schema: `community-kit/schemas/layout.schema.json`; applied and validated by `ps_devices::apply_layout` (`crates/ps-devices/src/lib.rs`).

```json
{ "format": 1, "device": "aula-f87", "keyboards": [ { "variant": "ISO (UK)", "rows": [ { "y": 0, "keys": ["Esc", ":1", "F1", "F2"] } ] } ] }
```

## Keyboards

- Units are keys: 1u = 19.05 mm. Each row has a `y` (top of the row, in key units), an optional `x` offset and `h`, and `keys`: key ids, with a width after a colon (`Tab:1.5`, `Space:6.25`) and gaps written `:0.25`.
- Alternatively list `keys` explicitly with `x`, `y`, `w`, `h`, `led` and `shape`.
- `extras` are unlit parts (knobs, logos, screens).
- A layout's variants are offered first, and the first is the default drawing. A variant with the same name as a built-in one replaces it.
- LED slots: for driven devices, keep the protocol's slots (the order the definition uses). Duplicated or missing slots are refused.

## Mice and mousepads

- Units are millimetres. `size: [width, height]`, `art.outline` (an SVG path), `art.parts` (buttons and details), `art.accuracy` (`traced`, `measured`, `approximate`).
- `zones`: one rectangle per lighting zone (`id`, `label`, `led`, `x`, `y`, `w`, `h`). A layout cannot invent LED slots the device does not have.

## Accuracy

Write where each measurement comes from in the package README. Published dimensions and photos give an `approximate` drawing; a scan or official drawing gives `traced`.
