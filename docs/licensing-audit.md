# Licensing and provenance audit

Date: 2026-12-22, updated 2026-12-24. Scope: the hardware support added in 0.4.0. This is a first technical audit, not legal advice. Items marked **Review** need a person's decision before the next publication.

## Result

- Dependencies: nothing blocks a release. `cargo deny check licenses bans sources` passes.
- Code: no third-party code was copied into the new drivers, receiver queries or lighting interface.
- Manufacturer files: none is in the repository or the application.
- Data: the three open questions are decided in [licensing-decisions.md](licensing-decisions.md). The affected data was replaced; one point is left for a person to confirm.

## For human review

| What | Why |
|---|---|
| The light-number rules in `tools/devices/light_numbers.py` | Written for this project, but by an author who had read the earlier maps. See [licensing-decisions.md](licensing-decisions.md) |

## What the application contains

### Rust dependencies

303 external packages for Windows, all from crates.io. None is copyleft except five unmodified MPL-2.0 packages.

| Licence | Packages | Duty |
|---|---:|---|
| MIT, Apache-2.0, or a choice that includes one of them | about 270 | Keep licence text and notices |
| Unicode-3.0 | 18 | Keep notice |
| BSD-3-Clause, ISC, Zlib | about 10 | Keep notice |
| MPL-2.0: `cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext`, `selectors` | 5 | Unmodified; name the source location (in `THIRD_PARTY_NOTICES.md`) |

`cargo about` writes every text into `THIRD_PARTY_LICENSES.html` for each release. The Phase 2 work added no new external package.

### JavaScript dependencies

| Package | Licence | Shipped |
|---|---|---|
| react, react-dom | MIT | Yes |
| @tauri-apps/api, @tauri-apps/plugin-dialog | Apache-2.0 or MIT | Yes |
| vite, @vitejs/plugin-react, @types/* | MIT | Build only |
| typescript | Apache-2.0 | Build only |

No font, icon set or picture from a third party is bundled.

### Device data

| Data | Origin | Terms |
|---|---|---|
| Drawings and positions of the 215 new models | Drawn by this project's own scripts: standard key geometry and simple outlines | Apache-2.0 |
| AULA key positions and light maps | aula-studio, aula-f99-pro-hub and others, listed with licence text in `THIRD_PARTY_NOTICES.md` | MIT, notices kept |
| Ids and interfaces of the 160 shared-driver models | Facts from OpenRGB, ckb-next, G-Helper, libratbag, rivalcfg and Solaar | Facts; projects named in the notices |
| Light numbers of those models | `tools/devices/light_numbers.py`, rules written for this project; key usages from the USB-IF tables | Apache-2.0 |
| Key grid of the Razer keyboards | Razer's published Chroma key grid, confirmed with Colore | MIT notice kept |
| Ids and grids of the Razer models | Facts from OpenRGB and openrazer | Facts. Six grid sizes were corrected after independent sources agreed |
| Catalogue and wireless ids | usb.ids (XFree86 1.0), libratbag (MIT), rivalcfg (WTFPL) | Notices kept |

### Protocol code

| Module | Facts from | Their licence | Code copied |
|---|---|---|---|
| `ps-drivers/src/direct/*` | OpenRGB, ckb-next, SignalRGB plugins, G-Helper, rivalcfg, Wooting SDK notes | GPL-2.0-or-later, GPL-2.0, none stated, GPL-3.0, WTFPL | None |
| `ps-drivers/src/receivers.rs` | Solaar, G-Helper, OpenRGB, ckb-next | GPL | None |
| `ps-drivers/src/laptop.rs` | Lenovo Legion Toolkit, legion-spectrum, keyrgb, OpenRGB, alienfx-tools, msi-perkeyrgb | GPL and others | None. The MSI key drawing comes from klc-light (MIT, notice kept) |
| `ps-drivers/src/lamparray.rs` | USB-IF HID Usage Tables; OpenRGB for sizes seen in practice | Public standard; GPL | None |

The files were written for this project from written notes. The same person (an AI assistant) also read the sources, so this was not a two-team clean-room process.

## What stays outside

| Material | Where | Rule |
|---|---|---|
| Manufacturer packages (Synapse, iCUE, GG, NGENUITY, EPOMAKER, MSI, Acer, Lenovo, AULA) | `research/external/vendor/` in the research folder, ignored by git | Never ship or publish. Used only to confirm facts |
| Checkouts of other projects | `research/external/phase1/`, ignored by git | Read only |
| The research database | `research/db/` | Never ship: it holds facts taken from proprietary files. The exporters leave those out |

The catalogue exporter reads only usb.ids, libratbag and rivalcfg. For six Razer grids a manufacturer file was one of the confirming sources; the values themselves are also stated by an open project.

## Attribution duties for a release

1. Ship `LICENSE`, `NOTICE`, `THIRD_PARTY_NOTICES.md` and `THIRD_PARTY_LICENSES.html` (the release workflow does).
2. Keep the notices for the AULA data, usb.ids, libratbag and Colore.
3. Name the projects whose published facts were used (added to `THIRD_PARTY_NOTICES.md`).
4. Brand and product names identify compatible devices only. Do not use logos.

## How to repeat this audit

```powershell
cargo deny check licenses bans sources
```

Source licences are in the table `source` of the research database, and every fact names its source in the table `evidence`.
