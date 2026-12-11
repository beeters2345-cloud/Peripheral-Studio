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

- **F75 backup** (read-only, 2026-12-11 13:00) at `%APPDATA%\PeripheralStudio\backups\f75-20261211-130055\`. A full backup including layers 2-3 was taken at 14:29 (`f75-20261211-142927`).
- **Official AULA app captured end to end** (owner's instruction 2026-12-11: use the official app as the primary protocol reference, minimal manual involvement):
  - The app was driven by scripted UI clicks with timestamped markers, while a privacy-filtered USBPcap pipeline kept control transfers only.
  - Captured: every effect id, brightness/speed/colour/Colourful, palette, per-key (Self-define), Tap, Sleep, Debounce, all key-assignment types (keyboard, mouse, multimedia, commands, key combination, macro with all three repeat modes), the macro buffer and live music-mode frames.
  - The effect-id dispute is settled (trenbolone's 1:1 numbering). Write formats are verified for `0x03/0x04/0x05/0x06/0x08/0x0A`. → research/aula-f75.md "Official app capture"
  - Tools: `tools/capture_start.ps1`, `tools/usb_control_filter.py`, `tools/ui_act.py`, `tools/capture_view.py`, `tools/aula_decode.py`, `tools/f75_restore.py`.
- **Keyboard restored** after the capture with `tools/f75_restore.py`, which uses the official app's own frames. A fresh read matched the original backup byte for byte in all five blocks.
- The manual effect probe was stopped at the owner's request. Its notes (`research/hid/f75_effect_ids.json`) agree with the app-derived table.

Side effects of the capture session:
- The app's first key-assignment Save overwrote the stored Fn layer from its own profile. That layer was restored from the backup. FN2/Tap layers (never backed up) are now empty.
- A test macro "pstest" (A, B) remains in the keyboard's macro buffer. No key references it.
- The app's own profile (`profile.dct`) now holds the test assignments. It does not affect the keyboard until the app saves again.
- The F75 re-enumerated once on its own (14:13:36) while no write was in flight. Cause unknown. Watch for repeats.

- **Synapse and Chroma captured** with the same method (UI Automation by element name, plus scripted clicks): DPI stages, polling rate, brightness, sleep, low battery, all Chroma quick effects and Advanced Effects, and one button remap. Every setting was put back through Synapse, and "LIGHTING APP IN USE: Chroma Studio" was confirmed afterwards. → research/razer-naga-pro.md "Synapse / Chroma capture"
  - Finding: all Razer lighting on this mouse is software-rendered frames (`0F/03`, 46 ms). The button-binding command `02/0C` is new (not in OpenRazer).

Remaining in Stage 1:
1. Optional deeper Razer captures for Stage 6: calibration, macros, Hypershift, 6/12-button plates.
2. ~~Project licence~~ **Decided 2026-12-11: Apache-2.0 only** (`LICENSE`, `NOTICE`, `THIRD_PARTY_NOTICES.md`; reuse rules in research/reference-projects.md). Still open: stack confirmation after the measurements in architecture.md.
3. Then Stage 2 (implementation inside the planned Synapse-style UI, unchanged).
