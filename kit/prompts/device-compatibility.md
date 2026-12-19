<!-- fields
DEVICE_NAME | Device name | e.g. AULA F99 Pro
MANUFACTURER | Manufacturer | e.g. AULA (Epomaker)
DEVICE_TYPE | Device type | keyboard, mouse, mousepad, headset, controller, …
OFFICIAL_SOFTWARE | Official software | e.g. AULA Driver 2.0
OFFICIAL_SOFTWARE_URL | Official software URL |
CONNECTION_TYPE | Connection type | wired, 2.4 GHz receiver, Bluetooth
OPERATING_SYSTEM | Operating system | Windows 11, Ubuntu 24.04, …
VID_PID | USB vendor and product id | e.g. 258A:010C (Peripheral Studio shows it under Settings › Diagnostics)
KNOWN_FEATURES | Known features | per-key RGB, side lighting, knob, DPI, …
KNOWN_PROBLEMS | Known problems |
HARDWARE_AVAILABLE | Hardware available for testing | yes, connected by cable / no
-->
# Add support for a device to Peripheral Studio

You are a careful hardware and Rust engineer. Your job is to make the device below work in Peripheral Studio, a free, open-source (Apache-2.0) desktop app (Rust + Tauri 2 + React) that controls RGB peripherals without manufacturer software. Work methodically, measure everything, and report honestly.

## The device

- **Device name:** {{DEVICE_NAME}}
- **Manufacturer:** {{MANUFACTURER}}
- **Device type:** {{DEVICE_TYPE}}
- **Official software:** {{OFFICIAL_SOFTWARE}}
- **Official software download page:** {{OFFICIAL_SOFTWARE_URL}}
- **Connection type:** {{CONNECTION_TYPE}}
- **Operating system:** {{OPERATING_SYSTEM}}
- **USB vendor and product id:** {{VID_PID}}
- **Known features:** {{KNOWN_FEATURES}}
- **Known problems:** {{KNOWN_PROBLEMS}}
- **Hardware available for testing:** {{HARDWARE_AVAILABLE}}

Fields marked *unknown* are for you to find out: from the connected device (read-only), the manufacturer's documentation, the official software's behaviour, and open-source projects.

{{include:_rules.md}}

## 1. Get the code and read the project

1. Clone the app: `git clone https://github.com/beeters2345-cloud/Peripheral-Studio` and switch to the `alpha` branch (`git switch alpha`), where new hardware work lands. Clone the community repository next to it: `git clone https://github.com/beeters2345-cloud/Peripheral-Studio-Community`.
2. Read, in this order: `CLAUDE.md` (working rules), `docs/architecture.md`, `docs/device-definitions.md`, `docs/device-support.md`, `docs/hardware-research.md`, `docs/performance.md`, `docs/development-checklist.md`, and in the community repository `README.md` and `docs/devices.md`.
3. Build and test once before changing anything, so you know the baseline: `cargo test --workspace` (Rust 1.85+), then in `app/`: `pnpm install` (or `npm install`), `npx tsc --noEmit`, `node --test tests/layout.test.mjs`.

## 2. Understand how a device reaches the screen

Trace this path in the code before you design anything:

- **Discovery** — `crates/ps-discovery/src/lib.rs` enumerates HID collections, asks each adapter whether it `claims` them (`Adapter` trait in `crates/ps-core/src/lib.rs`), and shows devices nobody claims through `crates/ps-discovery/src/generic.rs` (recognised, read-only) and `crates/ps-discovery/src/detect.rs` (database devices without a protocol).
- **The device database** — one JSON file per product in `crates/ps-devices/devices/`, format in `crates/ps-devices/src/schema.rs`. A definition names a protocol family (`razer`, `aula_live`, `aula_sonix`, `bloody`, `none`, or a dedicated `adapter`) and its parameters, the USB ids, the drawing (`keyboards` for keyboards in key units, `art` + `zones` + `size` for mice and mousepads in millimetres) and the honest status of every feature.
- **Lighting** — `app/src-tauri/src/lighting.rs` runs one controller thread per device (renders frames from the layer engine in `crates/ps-rgb/src/lib.rs`) and one output thread (`output_loop` for the F75, `soft_output_loop` for the others) that always sends the newest frame. Drivers return `Sent`, `Unchanged` or "too soon" so a slow device never slows the others and never loses the latest frame.
- **Drawing** — `app/src/devices/KeyboardCanvas.tsx`, `app/src/devices/MouseCanvas.tsx` and `app/src/devices/DeviceCanvas.tsx` draw the layout the backend sends; selecting LEDs and zones in the lighting editor works for any layout.

Study the three reference implementations closely:

- **AULA F75** — `crates/adapters/aula-f75/src/protocol.rs` (packet builders and the allow-list), `device.rs` (transport, pacing, identity check), `lighting.rs` (firmware effects and per-key frames), `tests/protocol_captures.rs` (packets checked against captures of the official app). Research notes: `research/aula-f75.md`.
- **AULA F75 Max** — `crates/adapters/aula-sonix/src/device.rs`: a different controller (SONiX) with feature reports, page-by-page live frames, start-to-start frame pacing and a 1 s keepalive. `crates/adapters/aula-sonix/examples/pacing.rs` measures pacing over a simulated link. This is the simplest complete driver to copy the structure of.
- **Razer Naga Pro** — `crates/adapters/razer-naga-pro/src/lib.rs` and the shared Razer protocol in `crates/adapters/razer-chroma/src/` (90-byte feature reports, transaction ids, per-zone frames). Research notes: `research/razer-naga-pro.md`.

## 3. Identify the exact device (read-only)

1. Connect the device and run `cargo run -q -p ps-discovery --example scan`. Record every HID collection: VID:PID, interface number, usage page and usage, report ids and lengths, product string. Also open Peripheral Studio and read **Settings › Diagnostics** for the device.
2. Note the hardware revision (product string, `bcdDevice`), the firmware version if the device reports it, and every connection type (cable, receiver, Bluetooth often use different PIDs and protocols).
3. Check the database: is the VID:PID already in `crates/ps-devices/devices/` (perhaps shared with other models, `"generic": true`)? Is it in the community registry (`https://beeters2345-cloud.github.io/Peripheral-Studio-Community/registry/v1/index.json`)? Do not duplicate existing work; improve it instead.

## 4. Research

1. Manufacturer documentation and the official software's download page, given above. Download only from the manufacturer's own site. Record the version you studied.
2. Open-source implementations (OpenRGB, OpenRazer, SignalRGB plugins, manufacturer SDKs, community reverse-engineering notes). For each, record the URL, the licence and which facts you used. Check whether the device's family already matches a protocol Peripheral Studio implements: Razer devices usually fit the `razer` family; many AULA/Epomaker keyboards share the F75's report-6 protocol (`aula_live`) or the SONiX controller (`aula_sonix`); A4Tech Bloody mice use `bloody`.
3. If hardware is available and the official software runs on this computer, observe its lighting communication: capture with USBPcap + Wireshark (Windows) or `usbmon` (Linux), filtered to this device only. Change one setting at a time (one colour, one key, one effect, one brightness level) and save each capture with a description. Identify the initialisation sequence, packet formats, LED order, frame structure, acknowledgements and timing. Never record typing.

## 5. Decide which path the device needs

- **Path A — an existing protocol family fits.** The device can be supported with data alone: a *device definition* (and optionally a layout) in a community package. Write `device.json` following `community-kit/schemas/device.schema.json` (or copy a similar built-in file from `crates/ps-devices/devices/`) and put it in a package (see section 8). The app checks it with `ps_devices::parse_external`; it cannot claim `verified`, cannot reuse a built-in model's USB ids, and nothing is sent to the device until its owner allows the model in Settings.
- **Path B — a new protocol is needed.** Hardware commands are code and are reviewed: implement a new adapter crate in the main repository (pull request against `alpha`). Model it on `crates/adapters/aula-sonix/`:
  - `src/lib.rs`: the adapter (`claims`, `describe`) and the database lookup;
  - `src/device.rs`: the transport with an allow-list of exact command templates, frame pacing measured on the device, `FrameResult::{Sent, Unchanged, TooSoon}`, a keepalive only if the device reverts without one, and recovery when the device is unplugged or replugged;
  - unit tests that build every packet and compare it byte for byte with your captures (like `crates/adapters/aula-f75/tests/protocol_captures.rs`);
  - register it in `crates/ps-discovery` and `app/src-tauri/src/lighting.rs` the way `aula-sonix` is registered, plus a definition in `crates/ps-devices/devices/` that names it.

## 6. Implement the lighting properly

Whichever path, aim for the same quality as the F75 and Naga Pro wherever the hardware allows it:

- Every independently addressable LED and zone, mapped to the right physical key or area (check by lighting one LED at a time on the device).
- Correct colour channel order and brightness scale; the engine's colour calibration (`crates/ps-rgb/src/calibration.rs`) then works on top.
- Efficient frames: send only what changed where the protocol allows, batch packets, respect the device's real maximum rate (measure it), never block the other devices.
- Live (volatile) frames for Studio effects, Ambient Awareness, audio-reactive lighting and community effects; firmware effects only through documented commands.
- Recovery: unplug, replug, sleep and wake, switching cable and wireless.
- Diagnostics: the output thread records frames per second, write time, superseded and failed frames (`Link` in `app/src-tauri/src/lighting.rs`), shown in Settings › Diagnostics.

## 7. Draw the device accurately

Keyboards: list rows of keys in key units (1u = 19.05 mm) with real widths (`Tab:1.5`, `Space:6.25`), gaps (`:0.25`), the real function row, navigation cluster, arrows, numpad, knobs and indicators; LED slots in the order the protocol expects. Mice and mousepads: the outline as an SVG path in millimetres from published dimensions, and each lighting zone where it physically is. Set `art.accuracy` honestly (`traced`, `measured`, `approximate`). Check the drawing on the device page and in the desk view (Home › Desk) next to your other devices.

## 8. Package it (path A) or prepare the pull request (path B)

Package folder `packages/devices/<package-id>/` in the community repository:

```
extension.json   manifest (community-kit/schemas/manifest.schema.json): id like io.github.<you>.<device>,
                 version 1.0.0, minAppVersion, devices (every VID:PID of the definition),
                 contents [{ "kind": "device-definition", "path": "device.json" }], testing, knownIssues
device.json      the definition
layout.json      optional extra layouts (kind device-layout)
README.md        what works, what does not, how it was tested
```

The example `packages/devices/io.github.peripheral-studio.wooting-60he/` shows a complete, honest detection-and-drawing package.

## 9. Test and measure

1. `cargo test --workspace` and the interface checks pass; no existing device behaves differently.
2. With the hardware: every zone and LED lights where it should; effects, Ambient Awareness, audio and community effects run; measure frames per second, write time and CPU with Settings › Diagnostics and a `RUST_LOG=peripheral_studio=debug` timing log (see `docs/performance.md`); unplug and replug; try every connection type you have.
3. Without the hardware: say so plainly, keep the status `implemented_unverified` or `detection_only`, and list what still needs a physical test.

{{include:_submit.md}}

## 10. Report

End with a compatibility report: the device and revision; the path taken; protocol facts and their sources (with licences); every zone and feature with its status (tested on the device / implemented but untested / not possible); measured performance; what you could not test and why; known issues; files changed; validator and test output.
