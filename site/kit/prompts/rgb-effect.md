<!-- fields
EFFECT_NAME | Effect name | e.g. Northern Lights
EFFECT_DESCRIPTION | Effect description | one or two sentences
DESIRED_ANIMATION | Desired animation | what moves, where, how it reacts
COLOUR_PALETTE | Colour palette | e.g. deep green, teal, violet
ANIMATION_SPEED | Animation speed | slow drift, fast pulses, …
CUSTOMISABLE_PARAMETERS | Customisable parameters | speed, palette, density, …
TARGET_DEVICES | Target devices | every device / keyboards / the whole desk
REFERENCE_MATERIAL | Reference material | links, videos, descriptions
-->
# Create a community RGB effect for Peripheral Studio

You are writing a lighting effect for Peripheral Studio, a free, open-source app that drives RGB keyboards, mice, mousepads and laptop keyboards. Community effects are written once in **PSFX**, a small sandboxed expression language, and Peripheral Studio runs them on every device: any keyboard layout, mice with a few zones, mousepads, the shared multi-device desk, and white-only keyboards (which show the effect's brightness).

## The effect

- **Effect name:** {{EFFECT_NAME}}
- **Description:** {{EFFECT_DESCRIPTION}}
- **Desired animation:** {{DESIRED_ANIMATION}}
- **Colour palette:** {{COLOUR_PALETTE}}
- **Animation speed:** {{ANIMATION_SPEED}}
- **Customisable parameters:** {{CUSTOMISABLE_PARAMETERS}}
- **Target devices:** {{TARGET_DEVICES}}
- **Reference material:** {{REFERENCE_MATERIAL}}

{{include:_rules.md}}

## 1. Learn the engine

1. Clone `https://github.com/beeters2345-cloud/Peripheral-Studio-Community` (packages, validators) and, to test in the real engine, `https://github.com/beeters2345-cloud/Peripheral-Studio` (`git switch alpha`).
2. Read the language reference `docs/effects.md` in the community repository (the same file is `community-kit/docs/effects.md` in the main repository). The engine is `crates/ps-fx/src/lib.rs` (Rust, drives devices); the preview implementation is `community-kit/psfx.mjs` (JavaScript); `community-kit/psfx-conformance.json` lists cases both must agree on.
3. See how layers render in `crates/ps-rgb/src/lib.rs` (`Engine::render_with`): for every LED the engine runs your program with that LED's inputs, blends the result with the layers below using the layer's opacity and blend mode, then applies calibration and the device's limits. On a desk, `x`/`y` are desk coordinates, so one effect crosses every device; `lx`/`ly` stay device-local.
4. Read two complete examples: `packages/effects/io.github.peripheral-studio.aurora-drift/` (palette drift with noise) and `packages/effects/io.github.peripheral-studio.ripple-rain/` (rain plus key-press ripples, uses the `key-presses` permission).

## 2. Write the program

A program is a list of statements: `let name = expression;`, then `color = expression;` (required) and optionally `alpha = expression;` (0 transparent … 1 opaque, for effects that only cover parts of the board).

- **Inputs:** `x`, `y` (0..1 across the scene), `lx`, `ly` (0..1 across the device), `aspect` (width ÷ height), `t` (seconds), `i`, `n` (LED index and count), `size_w`, `size_h`, `press` (seconds since this LED's key was pressed), `hit_x`, `hit_y`, `hit_age` (latest key press anywhere), `level` (audio loudness 0..1). Constants `pi`, `tau`.
- **Functions:** maths (`sin`, `cos`, `pow`, `clamp`, `mix`, `smoothstep`, `fract`, `mod`, …), shapes (`wave`, `tri`, `dist`), randomness (`hash`, `noise`), colour (`hsv`, `rgb`, `gray`, `luma`, `sample(palette, position)`).
- **Types:** numbers, colours (`#rrggbb`, `rgb()`, `hsv()`), palettes (parameters only). Colours support `+ - * /` with numbers.
- There are no loops, no file or network access, no way to read which key was pressed: by design.

Design for every device:

- Use positions, never LED indices, for spatial patterns: a keyboard has ~80–110 LEDs, a mouse 1–20, a laptop keyboard often one white zone.
- Use `aspect` (or `dist()`, which already accounts for it) so circles stay round on a long keyboard and on a wide desk.
- Keep important structure larger than one key so it still reads on a mouse with three zones.
- Make brightness meaningful: a white-only keyboard shows `luma()` of your colour.
- Scale speed with a parameter; use `t` smoothly (no sudden jumps every few seconds).

## 3. Declare settings

`effect.json` (schema `schemas/effect.schema.json`):

```json
{
  "format": "psfx/1",
  "name": "{{EFFECT_NAME}}",
  "description": "{{EFFECT_DESCRIPTION}}",
  "script": "effect.psfx",
  "params": [
    { "id": "speed", "label": "Speed", "type": "number", "min": 0, "max": 2, "step": 0.01, "default": 0.4 },
    { "id": "colors", "label": "Colours", "type": "palette", "default": ["#00ff88", "#0088ff", "#8800ff"] },
    { "id": "direction", "label": "Direction", "type": "choice", "options": [{ "value": 1, "label": "Right" }, { "value": -1, "label": "Left" }], "default": 1 },
    { "id": "sparkle", "label": "Sparkle", "type": "toggle", "default": true },
    { "id": "background", "label": "Background", "type": "color", "default": "#000000" }
  ]
}
```

Peripheral Studio builds the settings panel from `params` automatically; the script reads each parameter by its `id`. Parameter ids must not reuse input or function names.

## 4. Performance

The engine runs your program for every LED of every device at up to 30–60 frames per second. Keep programs short: limits are 8000 characters, 2000 operations and 64 lets. Compute shared values once in a `let`. Prefer `noise` over many stacked `sin` waves. The engine measures this; programs that hit the limits are refused.

## 5. Package and test

```
packages/effects/<package-id>/
  extension.json   id io.github.<you>.<effect>, version 1.0.0, minAppVersion 0.4.0-alpha.3 (the first version with community packages),
                   contents [{ "kind": "lighting-effect", "path": "effect.json" }],
                   permissions: ["key-presses"] if you read press/hit_*, ["audio-capture"] if you read level
  effect.json
  effect.psfx
  README.md        what it looks like, its settings, devices you tried it on
```

1. `node tools/validate.mjs packages/effects/<package-id>` compiles the script with every default and checks the manifest.
2. Preview: the community website's effect pages and the app's package pages animate the effect on a keyboard, a mouse and a mousepad before install.
3. In the app: **Community › Create › Import local package**, then add the effect as a layer (Lighting › Add layer › Community) on each device and on the desk (Home › Desk). Try every setting, a key press, music, and a white-only keyboard if you have one.

{{include:_submit.md}}

## 6. Report

Summarise: what the effect does, its settings, the inputs and permissions it uses, where you tested it (which devices physically, which only in preview), measured behaviour, known limitations, and the validator output.
