# Phase 2.5: licences, reliability and pre-release audit

Date: 2026-12-24. No command was sent to a connected device; nothing was pushed or published. All new support was tested with **simulated devices only**.

## Status of devices

| Class | Which |
|---|---|
| Physically verified | AULA F75, Razer Naga Pro, ASUS TUF A14, all with earlier versions. The new build has not been tried on them |
| Implemented, unverified | 340 models (215 of them experimental, Latest Release only), any LampArray device, and three laptop controllers: Lenovo Legion Spectrum, MSI per-key (1038:113A), Dell G5 SE 5505 and G15 5511, 5520, 5530 (Latest Release only) |
| Detection only | 48 models with a definition, 899 names, devices named by a receiver |
| Blocked | Acer, HP OMEN, Lenovo four-zone, other MSI and Alienware laptops without LampArray; lighting over shared receivers; ten Razer grids; AULA screens (permanently) |

## Licences

See [licensing-decisions.md](licensing-decisions.md). Names, wireless ids and light numbers no longer come from sources without redistribution rights. One point is left for a person: the light-number rules were written by an author who had seen the earlier maps.

## Defects fixed

| Area | Defect |
|---|---|
| Identical devices | Two of one model on different connections showed as one |
| Output | One silent Razer or Bloody device slowed all of its brand |
| Output | F75: its own effect could be lost after an interrupted start, and was not restored when Sync was turned off |
| Output | F75: its handle was kept after unplugging |
| Output | A changed model kept using the old model's lights |
| Shutdown | Fixed 0.8 s wait, now until every device is handed back (at most 2.5 s) |
| Settings | Not saved in one step; a damaged file was overwritten |
| Calibration | The Calibration tab had no controls |
| Privacy | The community list was downloaded at every window opening, while Settings named the update check as the only internet use |
| Corsair K100 | Backslash key not lit |
| Texts | Stale "later stage" and "planned" notes |

Still marked "not yet implemented" in the app, on purpose: other languages, global shortcuts, integrations.

## Checks

| Check | Result |
|---|---|
| Rust tests | 398 passed, 0 failed (369 at the end of Phase 2) |
| Interface and community-kit tests | 6 and 14 passed |
| Types, version, community kit, example packages | Passed |
| Clippy | No errors; style hints only |
| Dependency licences and sources (`cargo deny`) | Passed |
| 60 s ambient soak, four simulated devices | Memory 67.0 to 68.8 MB, no failure |
| Pages opened with simulated devices | No console errors |
| Clean Windows release build | Passed |
| Testing installer | Built from 9f70da8 as 0.4.0-alpha.3.1, 22.2 MB, unsigned. Files extracted and checksums matched. Not installed or run |
| Linux and macOS | Not built |

Recorded output bytes for the three verified devices are unchanged.

## Performance

No meaningful regression against the end of Phase 2: same start-up (devices known after about 35 ms, window after about 0.86 s), same app memory (11 MB plus about 295 MB for the web view), and no measurable idle CPU in the app process without the USB scan. Five lit devices cost 5 % of one processor thread, 8.5 % with ambient. Program file 23.1 MB (22.9 MB before). Limits: [performance.md](performance.md).

## Known limitations

- ISO, ABNT2 and JIS drawings are derived, not measured.
- MSI and Dell controllers have no known command to hand the lighting back; the app says so.
- If the app is killed while lighting the F75, it cannot know the keyboard's earlier effect at the next start.
- All AULA keyboards still share one output lock.
- Built-in laptop keyboards are labelled "Wired".
- Two identical devices without serial numbers may need "I have two".

## The testing build

`build/phase2.5-testing/PeripheralStudio-Setup-0.4.0-alpha.3.1-testing.exe` (not in Git), SHA-256 `a1e596de926db627c7084f30a3d63bcf7a5efd46f9984af2baab29a13164eaaa`.

- It replaces the installed copy and keeps its settings. **Devices that have Sync turned on are lit as soon as it starts.**
- For local use only: like every local build, its programs contain the build computer's folder names. Release builds come from GitHub Actions.

## Before a release

1. Regression test on the three owned devices (validation plan, part A).
2. A person confirms the light-number rules.
3. One owner per device family tests an experimental model.
4. The owner decides on the report workflow in [community-validation.md](community-validation.md).
