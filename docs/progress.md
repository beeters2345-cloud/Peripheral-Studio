# Progress log

Read this first when resuming. The full scope is in [project-brief.md](project-brief.md). Tool versions and locations are in [dev-environment.md](dev-environment.md).

## Stage 0: Environment setup, complete (2026-12-11)

- All tools are installed and verified. USBPcap is verified after the restart (captures need admin). See dev-environment.md.

## Stage 1: Inspection and research, in progress (started 2026-12-11)

Done:
- **F75 identified**: tri-mode AULA F75, wired `258A:010C`, firmware V11.0.0, matched to the official app's `Dev\kb\1` definition through the read-only `0x82` query. → [research/aula-f75.md](../research/aula-f75.md)
- Official app (AULA F75 v2.0, `OemDrv.exe`) inventoried: every page, effects list, KB.ini layout/LED index map, UI strings, startup USB traffic. The "F75 Max Gasket" app targets different hardware (Sonix `0C45:800A`) and is irrelevant.
- Read-only HID descriptor survey of both devices → `research/hid/2026-12-11_hid_survey.json` (tool: `tools/hid_survey.py`).
- Reference projects cloned and compared, licences recorded → [research/reference-projects.md](../research/reference-projects.md). Lumen75 has **no screen-reactive feature** (the brief assumed it did).
- Synapse 4.0.896: Naga Pro pages dumped through UIA (`research/ui/synapse/`, tool `tools/uia_dump.py`). Chroma app home page dumped. → [research/razer-naga-pro.md](../research/razer-naga-pro.md)
- Draft [feature-matrix.md](feature-matrix.md) and [architecture.md](architecture.md) (stack proposal: Rust core + Tauri 2, pending measurements).

Side effects to know about:
- Opening the Chroma app made it download and install its own module update (Razer's updater). The installed versions still read 4.0.896.
- The AULA app was closed from the tray after browsing (nothing saved). Synapse and Chroma were left open.
- Vendor UI screenshots are in `research/screens/` (gitignored, local only).

Remaining in Stage 1:
1. Chroma Studio walkthrough (layers, effects, selection tools) and the Synapse home/settings pages, through UIA dumps.
2. ~~First backup~~ **Done 2026-12-11**: read-only backup of the lighting block, keymap layers 0-1, palette and per-key table, stable across two passes, at `%APPDATA%\PeripheralStudio\backups\f75-20261211-130055\` (tool `tools/f75_backup.py`, decoded in research/aula-f75.md). Still open, each only after owner approval: the effect-id table (write `0x04` + read-back, restoring from the backup afterwards), the per-key write `0x06`, the live frame `0x08` (≥46 ms gap), and a read of keymap layers 2-3.
3. Capture the AULA app's own Save for each feature (elevated USBPcap, control transfers only) to confirm write formats.
4. Owner decisions: project licence (recommendation Apache-2.0 / `MIT OR Apache-2.0`) and stack confirmation after the measurements in architecture.md.
5. Then Stage 2.
