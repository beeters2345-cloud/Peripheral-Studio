# Phase 2 hardware support: progress

The permanent record of the hardware work. Read this first when continuing. First published as an alpha of 0.4.0.

**Everything new was tested with simulated devices only.** The physically verified devices are still the AULA F75, the Razer Naga Pro and the ASUS TUF A14. Their regression test on this build passed on 2026-12-24 without anyone watching the lights.

## Stages

| Stage | State | What is there | What is missing |
|---|---|---|---|
| 0 Safety net | Done, one gap | Recorded output bytes of every driver and effect (`crates/ps-drivers/tests/golden.rs`), stored profiles and calibration (`crates/ps-profiles/tests/stored_files.rs`), settings of earlier versions (`app/src-tauri/src/lighting.rs`) | Closed in Phase 2.5: the output loops now have their own tests |
| 1 Transport and drivers | Done | `ps-hid` (`HidIo`, mock, permanent screen ban), `ps-drivers` (one interface; report allow-list and forbidden list) | |
| 2 Catalogue and identification | Done | Definitions read on demand, 899 names (1,601 before the licence review), one entry per model over cable, receiver and Bluetooth, support levels | |
| 3 Razer | Done | Six grids corrected, 55 models added | Ten grids wait for hardware |
| 4 Editors from data | Done | Drawing, zones, desk size, demo and Hardware tests come from the definition | |
| 5 New families | Done where the evidence allows | 160 models, 8 brands | Wooting, Mountain Everest 60, Sony pads and the Powerplay mat are recognised only |
| 6 Receivers | Identification done | Read-only questions for Logitech, ASUS and Corsair (`ps-drivers/src/receivers.rs`) | Lighting over receivers, after one real answer per brand. Razer receivers: question not implemented |
| 7 Laptops | Partly | 36 Razer Blades, any LampArray device (`ps-drivers/src/lamparray.rs`), laptop name from the firmware tables | Phase 2.5 added Lenovo Spectrum, MSI per-key and four Dell G models. Acer, HP OMEN, Lenovo four-zone, other Alienware and ASUS ROG keyboards without LampArray are still missing |
| 8 Community reports | Done in the app | Guided test, report file, format and schema (`ps-extensions/src/compat.rs`) | No place to submit reports yet; recorded reports are not part of the file |

## Phase 2.5: licences, reliability, audit (2026-12-23 and 24)

| Step | State | What is there | What is missing |
|---|---|---|---|
| Licences | Done | Names, wireless ids and light numbers replaced with permitted sources or own rules ([licensing-decisions.md](licensing-decisions.md)) | A person's confirmation of the light-number rules |
| Identical devices | Done | Serial numbers and connection counts separate two of a model; "I have two" when nothing else can | |
| Output tests | Done | `app/src-tauri/src/host.rs` (replaceable hardware access), `lighting_tests.rs` | |
| Layouts | Done | ISO, ABNT2 and JIS derived from the ANSI drawing (`ps-devices/src/regional.rs`); every drawing says how it is known | Measured drawings |
| Laptops | Done where the evidence allows | `ps-drivers/src/laptop.rs` | Owner tests; the controllers whose writes may be stored |
| Application audit | Done | Calibration tab repaired, community download only on demand, stale texts corrected | |
| Community reports | Prepared | Report checker (`community-kit/tools/check-report.mjs`), proposed workflow ([community-validation.md](community-validation.md)) | The owner's decision to open it |
| Performance | Done, see [performance.md](performance.md) | Measurement build (`simulation` feature) | |

## Decisions

- **Experimental gate:** `ps_devices::experimental()` is on only in versions with a pre-release suffix. A Stable version recognises the new models and offers no control.
- **Permission per device:** turning on Sync is the consent. Before that nothing is sent, not even an identity check.
- **One entry per device:** a mouse on its cable hides its receiver. Two of one model are separated by serial number or by the number of connections of the same kind. When neither can tell, one is shown and the owner can choose "I have two".
- **Receivers** are asked once per connection, never while the maker's program runs.
- **LampArray** reports must have the standard sizes. Anything else is left alone.
- **A test report never changes a support level.** That needs a review and a code change.
- **Text kept uncompressed in the program:** compressing each definition made the installer larger.
- **AULA screens:** usage page FF68 cannot be opened by any code path (`ps_hid::forbidden`).

## Tools

| Task | Command |
|---|---|
| Regenerate the shared-driver models | `python tools/devices/extract_direct_facts.py <db>`, then `python tools/devices/gen_direct.py` |
| Regenerate the added Razer models | `python gen_razer_additions.py` in `tools/devices` |
| Catalogue and wireless ids | `python tools/devices/export_catalog.py <db>`, `python tools/devices/export_wireless.py <db>` |
| Device documents and gallery | `cargo test -p ps-devices` with `UPDATE_DOCS=1` |
| Recognition cost | `cargo run --release -p ps-discovery --example scan_cost` |
| Measure the whole app without hardware | see `docs/performance.md`, "The whole application" |
| Accept a changed recording | run the test with `PS_BLESS=1`, after explaining the change here |

## Next actions

1. Owner: confirm the light-number rules, see [licensing-decisions.md](licensing-decisions.md).
2. Owner: run the regression test of the validation plan on the F75, Naga Pro and TUF A14 with a build of this branch.
3. Find one owner for each family. Logitech and Corsair open the most models.
4. After a receiver answers for real: allow lighting over it for that brand.
5. Owner: decide whether to open the report workflow in [community-validation.md](community-validation.md).

Results, numbers and limits: [phase2-report.md](phase2-report.md) and [phase2.5-report.md](phase2.5-report.md).
