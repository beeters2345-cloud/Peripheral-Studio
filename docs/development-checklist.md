# Hardware support checklist

Kept in the repository so work survives between sessions. Update it with every change to device
support. Classes: see `docs/device-support.md`.

## Discovery and diagnostics
- [x] Discovery independent of driver availability (`ps-discovery/src/generic.rs`)
- [x] Failing driver shown read-only with its error; other devices unaffected
- [x] Discovery decision log + Settings → Diagnostics (rescan, retry, copy, export, redaction)
- [x] Log file in the settings folder
- [x] Warning when another copy of the app starts at sign-in
- [x] Scenario tests (`crates/ps-discovery/tests/scenarios.rs`)
- [x] Test laptop: old development launcher replaced by the installed app at sign-in (2026-12-19)
- [x] Per-device link numbers in Settings › Diagnostics (frames/s, write time, replaced frames, failures)
- [x] Render pace follows a device's measured write time (even animation steps on slow devices)

## Drivers
| Family | Devices | State | Physical test |
|---|---|---|---|
| AULA F75 (dedicated) | F75 | Verified | Yes |
| Razer Naga Pro (dedicated) | Naga Pro | Verified | Yes |
| ASUS TUF A14 backlight | FA401 | Verified | Yes |

Regression test of these three on the 0.4.0 build, 2026-12-24: passed by read-back and colours sent, without anyone watching (`docs/stage4-hardware-tests.md`).

| Family | Devices | State | Physical test |
|---|---|---|---|
| Razer shared protocol | 63+ mice, keyboards, keypads, mousepads, docks | Implemented, unverified | No |
| AULA live frame | F87, F87 Pro, F99, F99 Pro, F108, H108 | Implemented, unverified (live only) | No |
| AULA SONiX | F75 Max | Partial: lights respond on the device, but frames were slow and uneven (tested 2026-12-19); pacing fixed in 0.4.0-alpha, re-test pending | Lights only |
| Bloody direct colour | W60 Pro, W70 Max, W90 Max, W90 Pro, W95 Max, MP-50RS | Implemented, unverified | No |
| Shared direct-colour drivers | 160 models: Corsair 56, ASUS 32, Logitech 26, SteelSeries 20, HyperX 17, Roccat 6, EVGA 2, Cooler Master 1 | Implemented, simulated only, Latest Release only | No |
| Razer additions | 55 models, 36 of them Blade laptops | Implemented, simulated only, Latest Release only | No |
| HID LampArray | Any device with the standard lighting interface | Implemented, simulated only, Latest Release only | No |
| Laptop controllers | Lenovo Legion Spectrum (048D:C1xx-CFxx), MSI per-key (1038:113A), Dell G5 SE 5505, G15 5511, 5520, 5530 | Implemented, simulated only, Latest Release only | No |
| Receiver queries | Logitech Unifying, Lightspeed and Bolt; ASUS OMNI; Corsair Slipstream | Names paired devices, no lighting; simulated only | No |

## Buttons, settings and identity (2026-12-25, `docs/remapping-progress.md`)
| Part | State | Physical test |
|---|---|---|
| Razer button assignment, 12 models | Protocol verified, on after the owner assigns something | No |
| Razer button assignment, 31 models | Experimental, off until allowed per model | No |
| Stages, polling, sleep, low battery | Per model, see `research/devices/razer-remapping.md` | No |
| Naga Pro side plate `00/B9` | Confirmed by another owner on firmware 1.0 only | No |
| Serial number `00/82` across cable and receiver | Simulated only | No |
| One card per device, linking, merging, undo | Tested with simulated devices | No |

## Blocked
- Lighting over shared receivers: waits until one real receiver of the brand has answered the query
- Acer, HP OMEN, Lenovo four-zone, other MSI and other Alienware laptops without a LampArray interface: it is not established whether the command is stored, or only one source describes it. Each needs one owner's laptop
- Ten Razer grid sizes: the sources disagree (`research/readiness/definition-corrections.md` in the research folder)
- Bloody J90S, W60 Max (09DA:7966 / 09DA:704E): no public protocol or LED map
- Bloody single-colour generation (A70 class): documented only under a non-commercial licence
- EPOMAKER keyboards: no public protocol
- AULA F108 Pro, F98 Pro, S75 Pro: no live frame or LED map published
- AULA wireless (3554:FA09 receiver) control: not documented
- Wooting 80HE (31E3:1400): the official SDK (MPL-2.0) documents the protocol; not implemented yet
- HERO 68 HE (372E:103E): unknown vendor, nothing published

## Next physical tests (when the owner is not using the laptop)
0. Naga Pro buttons and connections: the steps in `docs/remapping-progress.md`.
1. F75 Max (only if one is available; keys only, never the screen): re-test animation smoothness with the 2026-12-19 pacing fix (Settings › Diagnostics shows frames/s and write time); every key position; then try shorter pauses between pages (the reference driver's 7/3/6 ms) one at a time, watching for dropped pages.
2. F75 and Naga Pro regression after installing the new build.
3. A4Tech devices: read the report descriptors (read-only) to identify 09DA:7966 and 09DA:704E.
