# Licensing decisions

Date: 2026-12-24. Scope: the three questions left open by the [licensing audit](licensing-audit.md). This is a technical decision record, not legal advice.

## Decisions

| # | Data | Was | Now | Status |
|---|---|---|---|---|
| 1 | Device names, `crates/ps-devices/catalog.tsv` | 1,601 ids; 552 known only from GPL projects | 899 ids from sources that allow redistribution | Resolved |
| 2 | Wireless ids, `crates/ps-devices/wireless.tsv` | 153 ids, 124 of them listed in Solaar (GPL-2.0) | 59 Logitech ids from libratbag (MIT) | Resolved |
| 3 | Light numbers of 55 keyboards | 42 maps from SignalRGB plugins (no licence), 13 from OpenRGB (GPL-2.0-or-later) | Rules written for this project, `tools/devices/light_numbers.py` | Replaced; one point to confirm below |
| 3b | Key grids of the Razer keyboards | Per-model maps from OpenRGB | Razer's published Chroma key grid with per-model shifts, `tools/devices/razer_grid.py` | Replaced |

No device lost lighting. The generated light numbers equal the earlier ones, except the K100's Backslash key, which was unlit by mistake and is now light 45.

## Sources used now

| Source | Used for | Licence | Duty |
|---|---|---|---|
| USB ID Repository, `usb.ids` 2026.11.25 | 683 names | GPL-2.0-or-later **or** XFree86 1.0, at the user's choice; XFree86 1.0 chosen | Keep the notice |
| libratbag `f77322f9` | 120 names, 59 wireless ids | MIT | Keep the notice |
| rivalcfg `189ff05f` | 53 names | WTFPL 2 | None; credited |
| USB-IF HID Usage Tables | Key numbers of keyboards numbered by usage | Public standard | None |
| Colore (`Key.cs`) | Confirms the Chroma key grid, including European and Japanese keys | MIT | Keep the notice |

The remaining 43 catalogue lines hold an id and the word `shared`, and no name.

## What replaced the lost names

- A device that is not in the catalogue shows the name it reports over USB.
- A Logitech receiver is asked for the name of each paired device. This is read-only and part of the receiver check the owner has to allow.
- ASUS and Corsair receivers report ids that are also USB ids, so the device database names them.

## What a person should still confirm

**The light-number rules.** They were written by an author (an AI assistant) who had read the earlier maps, and they were checked against them. This is not a clean-room process. The position taken here:

- which number lights which key is a fact about the hardware;
- each keyboard follows a numbering rule, and the file states that rule in our own form;
- no map, name list, comment or code of another project is in the repository's current files.

If a reviewer disagrees, leave out the definitions named in `RULES` of `light_numbers.py` until an owner's test records the numbers.

**Ids and protocol bytes.** USB ids, interface numbers and command bytes from GPL projects are still used as facts, as before. `THIRD_PARTY_NOTICES.md` names the projects.

## How this stays true

- `python tools/devices/export_catalog.py <research>` and `export_wireless.py` read only the sources above.
- `research/devices/direct-facts.json` and `razer-keyboards-facts.json` no longer have a map field.
