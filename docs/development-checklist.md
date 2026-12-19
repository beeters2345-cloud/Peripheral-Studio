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
- [ ] Owner's laptop: replace the old development launcher in the Startup folder (needs the owner's OK)

## Drivers
| Family | Devices | State | Physical test |
|---|---|---|---|
| AULA F75 (dedicated) | F75 | Verified | Yes |
| Razer Naga Pro (dedicated) | Naga Pro | Verified | Yes |
| ASUS TUF A14 backlight | FA401 | Verified | Yes |
| Razer shared protocol | 63+ mice, keyboards, keypads, mousepads, docks | Implemented, unverified | No |
| AULA live frame | F87, F87 Pro, F99, F99 Pro, F108, H108 | Implemented, unverified (live only) | No |
| AULA SONiX | F75 Max | Implemented, unverified (live only) | No (owner has one) |
| Bloody direct colour | W60 Pro, W70 Max, W90 Max, W90 Pro, W95 Max, MP-50RS | Implemented, unverified | No |

## Blocked
- Bloody J90S, W60 Max (09DA:7966 / 09DA:704E seen on the owner's laptop; no public protocol or LED map)
- Bloody single-colour generation (A70 class): documented only under a non-commercial licence
- EPOMAKER keyboards: no public protocol
- AULA F108 Pro, F98 Pro, S75 Pro: no live frame or LED map published
- AULA wireless (3554:FA09 receiver) control: not documented
- Wooting (owner had an 80HE, 31E3:1400): official SDK documents the protocol; not implemented yet
- HERO 68 HE (372E:103E): unknown vendor, nothing published

## Next physical tests (when the owner is not using the laptop)
1. F75 Max: live frames (Settings → Hardware tests), every key position.
2. F75 and Naga Pro regression after installing the new build.
3. A4Tech devices: read the report descriptors (read-only) to identify 09DA:7966 and 09DA:704E.
