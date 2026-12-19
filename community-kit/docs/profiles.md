# Lighting and desk profiles

Profiles are layer stacks the engine already renders (`crates/ps-rgb`). Schema: `community-kit/schemas/profile.schema.json`; checked by `check_profile` and `check_desk` in `crates/ps-extensions/src/content.rs`.

## Lighting profile (`lighting-profile`)

`{ "format": 1, "name": …, "description": …, "scene": { "brightness": 0..1, "layers": [ … ] } }`

Applying it from its package page creates a **new** profile for the chosen device, named after the package. It never replaces or edits existing profiles, and never touches calibration.

## Desk profile (`desk-profile`)

`{ "format": 1, "name": …, "width": 120, "height": 56, "brightness": 1, "layers": [ … ], "slots": [ { "kind": "keyboard", "x": …, "y": …, "w": …, "h": … } ] }`

Applying it creates a new desk (Home › Desk): each connected device takes the first free slot of its kind (`keyboard`, `mouse`, `mousepad`, `laptop` for laptop keyboards, `other`), devices without a slot keep a position beside them, and the shared layers run across all of them as one picture. Each device still renders at its own rate, with its own calibration.

## Rules

- 1 to 32 layers. No `mask` (masks select LEDs of one model) and no `paint` layers.
- Every built-in effect type may be used, plus `script` layers (a PSFX effect embedded with its parameter values: `{ "type": "script", "name": …, "source": …, "params": { … } }`).
- Declare permissions for what layers read: `reactive`, `ripple`, key-triggered `keyframes` and scripts using `press`/`hit_*` need `key-presses`; `audio` and scripts using `level` need `audio-capture`; `ambient` needs `screen-capture`.
