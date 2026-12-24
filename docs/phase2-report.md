# Phase 2 hardware support: implementation report

Date: 2026-12-22. No command was sent to any connected device, and nothing was pushed or published.

## Devices

### Physically verified (3)
AULA F75, Razer Naga Pro, ASUS TUF Gaming A14 (FA401) keyboard. They were verified with earlier versions. With this branch they passed the recorded-output tests only; the test on the real devices is still to do.

### Implemented but unverified (340 models)

| Brand | New in this work | From earlier versions |
|---|---:|---:|
| Razer | 55 (36 Blade laptops) | 112 |
| Corsair | 56 | |
| ASUS | 32 | |
| Logitech | 26 | |
| SteelSeries | 20 | |
| HyperX | 17 | |
| AULA | | 7 |
| A4Tech Bloody | | 6 |
| Roccat | 6 | |
| EVGA | 2 | |
| Cooler Master | 1 | |
| **Total** | **215** | **125** |

Also unverified: any device with the standard HID LampArray interface, and the questions to Logitech, ASUS and Corsair receivers.

The 215 new models work only in a Latest Release version and only after the owner turns on Sync. In a Stable version they are recognised only.

### Detection only
- 48 models with a definition: 19 have no lights a program can control, and 29 have no safe lighting path (26 Razer; AULA F108 Pro, F98 Pro and S75 Pro).
- 1,601 USB ids in the name catalogue. Most are named; ids that several products share are marked as shared, so no name is guessed.
- Devices behind a receiver, once the receiver has named them.

### Blocked
766 products in the research database are researched but not ready. The most common reasons:

| Reason | Examples |
|---|---|
| The lighting command may be stored in the device | EPOMAKER, Akko, MonsGeek and other ROYUAN keyboards |
| No list of which light is which | Many SteelSeries, HyperX and Roccat models |
| Known from one source only | Older Logitech and Razer models |
| The controller is in many laptops and does not name the model | ASUS ROG, Acer, HP OMEN, MSI, Lenovo Legion, Alienware |
| Sources disagree on the grid | 14 products, 10 of them in the app |

Acer, HP, MSI, Lenovo and Alienware therefore have no driver of their own yet. Models with a LampArray interface, such as some Acer Helios laptops, can work through the standard driver. The F75 Max is treated as unavailable; its earlier driver was not changed.

## Remaining hardware tests

1. **Yours, first:** the regression test on the F75, Naga Pro and TUF A14 (validation plan, part A).
2. **One owner per family:** Razer keyboard, Logitech, Corsair (old and new protocol), ASUS ROG, SteelSeries, HyperX, then Roccat and EVGA. The new "Test this device" guide does this in about two minutes.
3. **One receiver per brand,** before lighting over receivers can be allowed.
4. **One LampArray device,** for the standard driver.
5. **Ten Razer grids,** and one laptop for each brand without a driver.

## Performance

Measured on the test laptop in release builds. The older version is commit 45e27ef, built with the same settings.

| Measure | Before | After | Budget |
|---|---:|---:|---:|
| Program file | 21.83 MB | 22.94 MB | |
| Compressed (xz, close to what the installer adds) | 5.02 MB | 5.19 MB (+165 KB) | +500 KB |
| First recognition of five simulated devices | 19.6 ms with the whole database read | 1.9 to 2.8 ms | +5 ms |
| Memory of that test program | 5.8 MB with the whole database read | 1.3 to 1.4 MB | +1 MB |
| Later scans | | 0.16 to 0.18 ms | |
| One id lookup (debug build) | | about 6 µs | 50 µs |

The "whole database read" column reads today's 391 definitions the old way. No new background polling was added. Start-up time, memory and processor use of the complete app were not measured, because that needs the app to be opened.

## Tests

369 core tests, 6 interface tests and 8 community-kit tests pass; before this work there were 325 core tests. They cover the bytes of every driver, forbidden commands, detection in both release channels, switching between cable, receiver and Bluetooth, light maps, receivers, LampArray, stored settings and reports. The drivers' expected bytes come from the sources, but a simulated device only behaves as those sources say.

## Regressions

None found in the tests. Output bytes and effect colours of the devices supported before are identical to the recordings made before the work, apart from the six corrected Razer models.

Intended changes:
- Six Razer models have a corrected light grid. A saved per-light picture on those models may need repainting.
- A receiver is no longer listed while the same model is on its cable.

## Known limitations

- Nothing new has touched real hardware. Expect some families to need corrections.
- Lighting over Logitech, ASUS and Corsair shared receivers is off. Razer receivers cannot be asked.
- Two units of one model, one wired and one wireless, show as one device.
- Keyboards are drawn with the US layout in most new models.
- Some space bars and light bars are approximate; each definition lists its limits.
- Windows may hold a LampArray device through Dynamic Lighting. The app explains how to turn that off.
- The output loop has no test of its own.
- Reports are saved to a file. There is no place to submit them yet, and they do not include the reports sent to the device.
- Linux and macOS code compiles in CI only; it was not built here.

## Release readiness

| Channel | Ready? | Why |
|---|---|---|
| Stable | No | The three verified devices need their physical regression test |
| Latest Release | Nearly | The same test, and the three data questions in [licensing-audit.md](licensing-audit.md) |

Before either: raise the version, run CI on Windows and Linux, and test the installer. State and next steps: [phase2-progress.md](phase2-progress.md).
