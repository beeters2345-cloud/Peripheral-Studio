<!-- fields
DEVICE_NAME | Device name | e.g. AULA F75 Max
DEVICE_ID | Peripheral Studio device id | from the device page or Settings › Diagnostics
VID_PID | USB vendor and product id |
APP_VERSION | Peripheral Studio version | Settings › Updates
PROBLEM | The problem | e.g. animations are slow and jerky
WHEN | When it happens | always / with Ambient / after sleep / on the receiver
EXPECTED | What should happen |
DIAGNOSTICS | Diagnostics report | Settings › Diagnostics › Copy report (remove anything personal)
HARDWARE_AVAILABLE | Hardware available for testing | yes / no
-->
# Improve an existing device in Peripheral Studio

You are fixing a problem with a device Peripheral Studio already supports. Find the cause, fix it properly, prove the fix with measurements, and make sure nothing else regresses.

## The problem

- **Device:** {{DEVICE_NAME}} (`{{DEVICE_ID}}`, USB {{VID_PID}})
- **Peripheral Studio version:** {{APP_VERSION}}
- **Problem:** {{PROBLEM}}
- **When it happens:** {{WHEN}}
- **Expected:** {{EXPECTED}}
- **Hardware available for testing:** {{HARDWARE_AVAILABLE}}
- **Diagnostics report:**

```
{{DIAGNOSTICS}}
```

{{include:_rules.md}}

## 1. Reproduce and measure first

1. Clone `https://github.com/beeters2345-cloud/Peripheral-Studio`, `git switch alpha`, run `cargo test --workspace` and in `app/` `npx tsc --noEmit` and `node --test tests/layout.test.mjs` for a baseline.
2. Read `CLAUDE.md`, `docs/performance.md` (how to measure), `docs/development-checklist.md` (known status per device) and `docs/device-support.md`.
3. Measure before changing anything. Settings › Diagnostics › the device's *Lighting link* line shows frames per second, the protocol's allowed rate, write time, superseded and failed frames. Start the app with `RUST_LOG=peripheral_studio=debug` for timing lines every 5 s (render period, render work, write time, send gap). For pacing problems, `cargo run --release -p aula-sonix --example pacing` shows how to measure over a simulated link.

## 2. Find the cause

Where to look, by symptom:

| Symptom | Start here |
|---|---|
| Slow, jerky or uneven RGB | the driver's frame pacing (`crates/adapters/*/src/device.rs`), `soft_output_loop` / `output_loop` and `Link` in `app/src-tauri/src/lighting.rs` |
| Wrong colours | colour order and scaling in the driver; calibration in `crates/ps-rgb/src/calibration.rs` |
| Missing or misplaced LEDs, wrong zones | the device definition in `crates/ps-devices/devices/`, LED order in the driver, `crates/ps-devices/src/lib.rs` (`keyboard_keys`) |
| Not detected, detected twice, wrong model | `crates/ps-discovery/src/lib.rs`, `detect.rs`, `generic.rs`, the adapter's `claims` |
| Wireless problems | receiver handling in the adapter, `connection` entries in the definition |
| High CPU or memory | thread timing in `app/src-tauri/src/lighting.rs`, Ambient capture in `crates/ps-capture/src/sampler.rs`, render cost in `crates/ps-rgb/src/lib.rs` |
| Controls do nothing | the command in `app/src-tauri/src/main.rs`, the page in `app/src/pages/` |

Read the device's research notes (`research/`) and its tests. Write a failing test that reproduces the cause when it can be expressed in code.

## 3. Fix it

- Fix the cause, not the symptom. Keep the allow-list of exact commands; never add speculative writes.
- Keep the newest-frame behaviour: a slow device must never slow down other devices or show stale frames.
- Keep the design and every other device's behaviour unchanged.

## 4. Prove it

1. Measure again with the same method and report before and after numbers, saying whether they come from the physical device or a simulation.
2. Run `cargo test --workspace` and the interface checks. Confirm the F75, F75 Max, Naga Pro (independent side panel, wheel and logo calibration) and ASUS keyboard are unaffected (by test, and on hardware if available).
3. Record the change in `CHANGELOG.md` under `## [Unreleased]` and the device status in `docs/development-checklist.md`.

## 5. Submit

Open a pull request against `alpha` in `https://github.com/beeters2345-cloud/Peripheral-Studio` (ask first). If the fix is only a drawing or a device-definition change for a community package, send it to that package in `https://github.com/beeters2345-cloud/Peripheral-Studio-Community` instead. Include the measurements, the test output and what could not be tested.
