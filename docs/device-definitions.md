# Device definitions

Peripheral Studio describes every supported product in one JSON file in `crates/ps-devices/devices/`. The file is data, not code: it says how to recognise the product, what it can do, how it is drawn and where its LEDs are. The executable parts (protocol encoders, USB transport, safety checks) live in a few shared crates. Adding a product therefore usually means adding one file and, for Razer devices, no Rust at all.

Definitions are compiled into the app, parsed once on first use (about 25 ms for 113 files in a debug build) and validated by `cargo test -p ps-devices`. The public [compatibility list](hardware-compatibility.md) and the [research record](hardware-research.md) are generated from them.

## Fields

| Field | Meaning |
|---|---|
| `id` | Unique, lower-case, dashes. Must equal the file name. Used for permissions, profiles and calibration. |
| `vendor`, `model`, `family` | Display names. `family` groups related models. |
| `kind` | `keyboard`, `mouse` or `mousepad`. |
| `usb[]` | `vid`, `pid` (4 hex digits), `connection` (`wired`, `receiver`, `bluetooth`), optional `revision`, `generic` (true when other products share the ids), `product` (USB product string that tells shared ids apart). |
| `model_ids[]` | AULA only: the model id in bytes 4–5 of the keyboard's identity reply, to tell siblings on shared ids apart. |
| `protocol` | `{"family": "razer", ...}`, `{"family": "adapter", "adapter": "aula-f75"}` or `{"family": "none"}` (recognised and drawn only). |
| `status` | `verified`, `implemented_unverified`, `partial`, `detection_only`, `unsupported`. |
| `features{}` | Per feature (`lighting`, `zones`, `dpi`, `polling`, `battery`, `remap`, ...): `status` (`verified`, `unverified`, `not_implemented`, `unsupported`) and an optional `note`. |
| `size` | Drawing size in millimetres `[width, height]` (mice and mousepads). |
| `art` | The drawing: `outline` (SVG path in mm), `parts[]` (buttons, wheel, cable, screen, knob...), `accuracy` (`approximate`, `reference`, `checked`). |
| `zones[]` | Lighting zones: `id`, `label`, `led` (hardware LED index), `x`, `y`, `w`, `h` (mm), `shape` (`rect`, `ellipse`, `led`, `strip`, `ring`). |
| `keyboards[]` | Keyboard layouts per `variant` (`ANSI`, `ISO`, `JIS`): `rows[]` with `y`, optional `x`, `h` and `keys[]`; `extras[]` (knob, screen, indicator); `margin`, `radius`. |
| `limitations[]` | Plain-language limits shown to the owner and in the compatibility list. |
| `sources[]` | Where every fact comes from. Required. |
| `generated` | Set by the generator scripts; do not edit generated files by hand. |

### Keyboard rows

Each key is a string: `"Label"` (1 unit wide), `"Label:1.5"` (width in units), `"Label:1:2"` (width and height, for a numpad Enter) or `":0.25"` (an empty gap). Keys are numbered in order, which is the LED index unless the protocol says otherwise. The validator rejects overlapping keys.

### Razer protocol parameters

`transaction_id` (and `alt_transaction_id` for models whose firmware varies), `frame` (`extended`, `standard`, `standard_one_row`, `none`), `rows` × `cols` of the LED matrix, `max_dpi`, `polling[]` (only 125/500/1000, or up to 8000 with `hyperpolling`), `battery`, optional `frame_ms`, `reply_wait_us`, `tid_overrides` and `control` (USB interface and HID usage of the control collection).

Only documented commands exist in `crates/adapters/razer-chroma/src/protocol.rs`; a definition cannot add new ones. Live lighting is always volatile (`NOSTORE`), so animation never writes the mouse's memory.

## Validation

Every built-in definition must pass `ps_devices::validate`, including:

- unique ids and LED indices; every LED inside the matrix; zones inside the drawing;
- a layout for every controllable keyboard and a drawing for every mouse and mousepad;
- detection-only devices cannot list working features; `verified` needs at least one verified feature;
- polling rates must be encodable; a one-row frame must have one row;
- sources are required.

Definitions from outside the app (future community extensions) go through `ps_devices::parse_external`, which also refuses `verified`, dedicated adapters, and ids or USB ids that a built-in definition already owns. Passing validation grants no hardware access: the owner must allow each model in Settings → Hardware tests, as for built-in unverified models.

## Adding a product

1. Collect facts with sources (USB ids from the device, protocol facts from captures or documented projects). Do not copy code from GPL projects.
2. For Razer devices add the facts to `research/devices/razer-openrazer-facts.json` and `razer-geometry.json`, then run `python tools/devices/gen_razer.py`. For AULA keyboards edit `tools/devices/gen_aula.py`. Otherwise write the JSON by hand.
3. Run `UPDATE_DOCS=1 cargo test -p ps-devices` to validate and regenerate the docs.
4. Open `npm run dev` with `?gallery=<id>` to check the drawing against reference photos, and `?demo=db:<id>` to open the simulated device page.
5. Set the status honestly: `implemented_unverified` until someone has tested it on the device.
