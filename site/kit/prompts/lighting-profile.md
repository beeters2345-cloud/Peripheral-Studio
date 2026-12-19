<!-- fields
PROFILE_NAME | Profile name | e.g. Late night study
PROFILE_DESCRIPTION | Description |
MOOD | Look and mood | calm, focused, party, gaming, …
EFFECTS | Effects and layers | e.g. dim blue wave, white key-press ripples
COLOURS | Colours |
BRIGHTNESS | Brightness | e.g. 40 %
DEVICES | Devices and arrangement | one device / keyboard + mouse + mousepad on a desk
SYNCHRONISATION | Synchronisation | one picture across devices, or each device on its own
-->
# Create a lighting profile for Peripheral Studio

You are creating a shareable lighting profile for Peripheral Studio. A **lighting profile** is a layer stack for one device that works on any device. A **desk profile** places several kinds of devices (keyboard, mouse, mousepad, laptop) on a shared desk so one animation runs across all of them as a single picture.

## The profile

- **Name:** {{PROFILE_NAME}}
- **Description:** {{PROFILE_DESCRIPTION}}
- **Look and mood:** {{MOOD}}
- **Effects and layers:** {{EFFECTS}}
- **Colours:** {{COLOURS}}
- **Brightness:** {{BRIGHTNESS}}
- **Devices and arrangement:** {{DEVICES}}
- **Synchronisation:** {{SYNCHRONISATION}}

{{include:_rules.md}}

## 1. Learn the format

1. Clone `https://github.com/beeters2345-cloud/Peripheral-Studio-Community` and read `docs/profiles.md` and `schemas/profile.schema.json`.
2. Layers are the engine's own (`crates/ps-rgb/src/lib.rs`: `Layer`, `Scene`; `crates/ps-rgb/src/effects.rs`: `Effect`). Built-in effect types: `static`, `breathing`, `spectrum`, `wave`, `gradient`, `reactive`, `ripple`, `starlight`, `fire`, `wheel`, `rain`, `snake`, `ambient`, `keyframes`, `audio`, and `script` (a community PSFX effect embedded in the profile). Blend modes: `normal`, `add`, `multiply`, `screen`, `lighten`.
3. The easiest way to write one: build the look in the app (Lighting › Chroma Studio for one device, Home › Desk for several), export it, and turn the layers into the profile file. The exported profile format is `crates/ps-profiles/src/lib.rs` (`Export`); the desk format is `app/src/lighting/api.ts` (`Desk`).

## 2. Rules for profiles that work everywhere

- No layer masks and no hand-painted LEDs (`paint`): they belong to one device model.
- Prefer spatial effects (wave, gradient, wheel, script effects using `x`/`y`) so the picture adapts to each layout.
- Layers that react to key presses need the `key-presses` permission, audio layers `audio-capture`, Ambient Awareness `screen-capture`. Declare them in the manifest.
- Installing a profile adds a new profile; it never replaces the user's own profiles or calibration.

## 3. Files

Lighting profile (`profile.json`):

```json
{ "format": 1, "name": "{{PROFILE_NAME}}", "description": "{{PROFILE_DESCRIPTION}}",
  "scene": { "brightness": 0.6, "layers": [
    { "id": "base", "name": "Base", "effect": { "type": "wave", "colors": ["#001a33", "#003366"], "speed": 0.2, "direction": "right", "width": 1.5 } },
    { "id": "keys", "name": "Keys", "blend": "screen", "effect": { "type": "ripple", "color": "#ffffff", "speed": 0.5, "width": 0.15 } } ] } }
```

Desk profile (`desk.json`): `width`/`height` in desk units (about centimetres), shared `layers`, and `slots` saying where each kind of device sits:

```json
{ "format": 1, "name": "…", "width": 120, "height": 56, "layers": [ … ],
  "slots": [ { "kind": "laptop", "x": 40, "y": 2, "w": 30, "h": 12 }, { "kind": "keyboard", "x": 30, "y": 20, "w": 40, "h": 15 },
             { "kind": "mouse", "x": 80, "y": 22, "w": 7, "h": 12 }, { "kind": "mousepad", "x": 25, "y": 38, "w": 70, "h": 16 } ] }
```

When installed, Peripheral Studio places each connected device in the first free slot of its kind; devices without a slot keep their own position.

Manifest `contents`: `{ "kind": "lighting-profile", "path": "profile.json" }` and/or `{ "kind": "desk-profile", "path": "desk.json" }`. See `packages/profiles/io.github.peripheral-studio.desk-rainbow/` and `packages/profiles/io.github.peripheral-studio.night-focus/`.

## 4. Test

`node tools/validate.mjs packages/profiles/<package-id>`; install with **Community › Create › Import local package**; apply it from its package page to each device and to the desk; check brightness, key presses and audio layers; confirm your own profiles are untouched.

{{include:_submit.md}}

## 5. Report

Describe the look, every layer, the permissions, the devices it was tried on (physically or in the preview only) and the validator output.
