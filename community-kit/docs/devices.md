# Device compatibility packages

A device package teaches Peripheral Studio about a peripheral with data only: a **device definition** in the same format as the built-in ones (`crates/ps-devices/devices/*.json`, Rust `crates/ps-devices/src/schema.rs`, schema `community-kit/schemas/device.schema.json`).

## What a definition can do

- **Recognise and draw** the device (`"protocol": { "family": "none" }`): it appears with its real name and drawing instead of as an unknown peripheral, and users can still arrange it on the desk. Nothing is sent to it.
- **Drive it with a protocol Peripheral Studio already implements**, with documented parameters:
  - `razer`: Razer's 90-byte feature-report protocol (`crates/adapters/razer-chroma`), with the transaction id, frame type, rows and columns of the model;
  - `aula_live`: AULA keyboards on the F75's report-6 live frame (`crates/adapters/aula-f75`, `is_live_model`);
  - `aula_sonix`: AULA keyboards with the SONiX controller (`crates/adapters/aula-sonix`);
  - `bloody`: A4Tech Bloody direct colour (`crates/adapters/bloody`).
  Copy the parameters of a built-in definition of the same family and change only what your captures or trustworthy sources show.

## What it cannot do (checked by `ps_devices::parse_external`)

- claim `verified` support, or mark any feature `verified` (maintainers set verification after a physical test);
- attach to a dedicated adapter (`"family": "adapter"` is code);
- reuse the id of a built-in definition, or a built-in model's USB ids (unless both are marked `generic`, meaning the ids are shared by unrelated products and the model is told apart another way);
- send anything to a device before its owner allows that model in Settings.

## Required fields

`id` (lowercase, digits, `-`; unique), `vendor`, `model`, `family`, `kind` (`keyboard`, `mouse`, `mousepad`, `accessory`), `usb` (every VID:PID and its `connection`), `protocol`, `status` (`implemented_unverified`, `partial`, `detection_only`, `unsupported`), `features` with honest statuses and notes, `sources` (where every fact comes from), and the drawing: `keyboards` for keyboards, or `size`, `art` and `zones` for mice, mousepads and accessories (see `layouts.md`).

The manifest's `devices` must list every USB id of the definition: that is how Peripheral Studio finds the package when the device is plugged in.

## When a new protocol is needed

New commands are code. They go to the main repository as a new adapter crate, reviewed by maintainers: see the *Add support for my device* AI prompt (path B) and `CONTRIBUTING.md`.
