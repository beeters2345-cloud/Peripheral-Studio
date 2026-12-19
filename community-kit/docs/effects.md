# Community RGB effects (PSFX)

A community effect is a short program in **PSFX** (`psfx/1`), a sandboxed expression language. Peripheral Studio runs it for every LED of every device, so one effect works on any keyboard layout, on mice and mousepads with a few zones, across the shared desk, and on white-only keyboards (which show its brightness).

PSFX has no loops, no files, no network, no clock other than `t`, and no way to know which key was pressed. A program can only turn numbers into a colour.

- Engine (drives devices): `crates/ps-fx/src/lib.rs` in the main repository.
- Previews (app, website, validator): `community-kit/psfx.mjs`.
- Shared test cases both must agree on: `community-kit/psfx-conformance.json`.

## A complete effect

```text
// Aurora: a palette drifting across the scene, with slow noise for movement.
let flow = x * scale - t * speed * 0.1;
let n1 = noise(x * 3 * aspect, y * 2 + t * speed * 0.2);
let c = sample(colors, flow + n1 * 0.35);
color = c * (0.55 + 0.45 * n1) * brightness;
```

## Statements

| Statement | Meaning |
|---|---|
| `let name = expression;` | A named value; later statements can use it. At most 64. |
| `color = expression;` | Required. The LED's colour (a colour, or a number for grey). |
| `alpha = expression;` | Optional coverage, 0 (transparent, layers below show) to 1 (default). |

Statements end with `;`. Comments start with `//`.

## Values

- **Numbers**: `0.5`, `3`, `1e-3`.
- **Colours**: `#rrggbb`, `rgb(r, g, b)` with channels 0..1, `hsv(h, s, v)` with hue 0..1 (wraps), `gray(v)`.
- **Palettes**: only as parameters; read with `sample(palette, position)` (wraps and blends between colours).

Arithmetic `+ - * /` works on numbers and colours (a number applies to every channel). `%` (floored modulo), `^` (power, right-associative), comparisons `< > <= >= == !=`, logic `&& || !` and `condition ? a : b` work on numbers (true is 1, false is 0). Unary minus binds tighter than `^`: write `-(x ^ 2)`. Division by zero gives 0. Results are always clamped to 0..1 and never NaN.

## Inputs

| Input | Meaning |
|---|---|
| `x`, `y` | Position of the LED on the scene, 0..1 (left to right, top to bottom). On a desk this is the desk position, so effects cross devices. |
| `lx`, `ly` | Position on the device itself, 0..1, even on a desk. |
| `aspect` | Width ÷ height of the scene. Multiply horizontal distances by it for round shapes. |
| `t` | Seconds since the effect started. |
| `i`, `n` | Index of the LED on the device and the number of LEDs. Prefer positions. |
| `size_w`, `size_h` | Size of this LED's key or zone, fractions of the scene. |
| `press` | Seconds since this LED's key was pressed (1000 if not recently). Needs the `key-presses` permission. |
| `hit_x`, `hit_y`, `hit_age` | Position and age in seconds of the latest key press anywhere (age 1000 if none). Needs `key-presses`. |
| `level` | Loudness of what the computer plays, 0..1. Needs `audio-capture`. |
| `pi`, `tau` | Constants. |

## Functions

| Function | Result |
|---|---|
| `sin(a)`, `cos(a)`, `tan(a)`, `asin(a)`, `acos(a)`, `atan(a)`, `atan2(y, x)` | Trigonometry (radians). |
| `abs(a)`, `sign(a)`, `floor(a)`, `ceil(a)`, `fract(a)`, `round(a)` | Rounding and sign. |
| `sqrt(a)`, `pow(a, b)`, `exp(a)`, `log(a)` | Powers (sqrt of a negative and log of 0 give 0). |
| `min(a, b)`, `max(a, b)`, `clamp(a, lo, hi)` | Limits; `a` may be a colour. |
| `mix(a, b, k)` | Blend from `a` to `b`; numbers or colours. |
| `step(edge, a)`, `smoothstep(e0, e1, a)` | Thresholds. |
| `mod(a, b)` | Floored modulo, like `%`. |
| `hash(a, b)` | Stable random number 0..1 for two integers. |
| `noise(a, b)` | Smooth value noise 0..1. |
| `wave(a)` | `0.5 + 0.5·sin(2πa)`: one wave per unit. |
| `tri(a)` | Triangle wave 0..1..0 per unit. |
| `dist(x1, y1, x2, y2)` | Distance between points, corrected for `aspect`. |
| `hsv(h, s, v)`, `rgb(r, g, b)`, `gray(v)` | Make colours. |
| `luma(c)`, `red(c)`, `green(c)`, `blue(c)` | Read colours. |
| `sample(palette, position)` | Colour along a palette parameter. |

## Settings

`effect.json` declares the settings; Peripheral Studio builds the controls. Types: `number` (`min`, `max`, optional `step`, `default`), `color` (`default` `#rrggbb`), `palette` (1 to 16 colours), `toggle` (`true`/`false`, read as 1/0), `choice` (`options` with numeric `value`s). Schema: `community-kit/schemas/effect.schema.json`.

## Limits

8000 characters, 2000 operations, 48 levels of nesting, 64 lets, 24 parameters, 16 colours per palette. A typical effect costs well under a millisecond per frame for a full keyboard.

## Adapting to every device

- Use `x`/`y`, not `i`, for patterns: LED order differs between models.
- Use `aspect` or `dist()` so circles stay round on long keyboards and wide desks.
- Keep features larger than a key so a three-zone mouse still shows them.
- A white-only laptop keyboard displays `luma(color)`: make brightness carry the animation.
- Effects never get raw hardware access: the app sends the frames, at each device's own rate.

## Checking an effect

`node tools/validate.mjs <package>` in the community repository compiles the script with every default. `cargo run -q -p ps-extensions --example validate -- <package>` runs the app's own checks.
