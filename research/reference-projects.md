# Reference open-source projects (reviewed 2026-12-11)

Checked out shallow into `research/external/` (gitignored), read only and never executed. All target the same F75 IDs as the owner's board (`258A:010C` wired, `3554:FA09` dongle).

| Project | Commit | Stack | Licence | Reuse policy for us |
|---|---|---|---|---|
| whiskey00/lumen75 | 85dc9f8 (2026-10-22) | Tauri 2 + Rust + React/TS, WASAPI loopback via cpal | MIT | Code reusable with attribution |
| SibteProf/keylux | f2411f9 (2026-12-05) | Rust workspace: `aula-protocol`, `aula-effects`, `aula-app` (egui/eframe), hidapi | LICENSE file Apache-2.0. Cargo.toml says `MIT OR Apache-2.0` | Reusable under Apache-2.0 (NOTICE + attribution). Confirm the licence mismatch with the author before copying |
| TrueIG/AULA-F75-configurator | 5573c9c (2026-10-10) | Browser WebHID, vanilla JS | **None** | Study only. Do not copy code |
| FaizAsta/aula-control | 2a0025a (2026-12-09) | JS desktop app, 4 AULA protocols, documented "never send" codes | **None** | Study only (its `docs/PROTOCOL.md` is a useful safety reference) |
| trenbolone1122/aula-f75-linux | 4f7cebe (2026-10-21) | Rust (Linux), protocol recovered with Ghidra | **None** | Study only |
| cloudglides/aula-f75-linux | 3387dcc (2026-12-07) | TS, WebHID / desktop | MIT | Reusable with attribution. Origin of the wired live-frame header |
| livvaa/AulaToolkit | db2f419 (2026-11-14) | Electron + TS, many AULA devices | GPL-3.0 | Study only unless the project goes GPL |
| OpenRGB (sparse: Sinowealth, Razer controllers) | 86938c5 (2026-12-07) | C++ / Qt | GPL-2.0-or-later | Study only. Registers `258A:010C` as a generic "Sinowealth Keyboard" |
| openrazer/openrazer | d2ef627 (2026-12-06) | Linux kernel driver + Python daemon | GPL-2.0-or-later | Study only. Naga Pro capability list |
| bakiakyol/aula-f75-hub (upstream of Lumen75, not cloned yet) | — | Python | MIT | Original dongle protocol work and factory table dumps |

## Cross-check of the F75 protocol across projects

- Dongle framing (report `0x13`, 20 B, checksum): identical in Lumen75, Keylux, trenbolone, FaizAsta and cloudglides.
- Wired framing (feature `0x06`, 520 B): identical in Lumen75, trenbolone, FaizAsta and Keylux. Read commands `0x83/0x84/0x8A` are confirmed on hardware by two projects.
- Disagreements to settle on our hardware:
  1. Firmware effect id table (trenbolone 1:1 with the app vs. Lumen75's measured ids).
  2. Wired per-key persistent colours `0x06`/`0x86` (Keylux: works. Lumen75: not found).
  3. Wired macro write `0x05` (decompiled only).
  4. The meaning of `0x08` (live frame vs. memory write).

## What each project offers for the brief's features

| Feature | Lumen75 | Keylux | Others |
|---|---|---|---|
| Hardware effects / brightness / speed / colour | ✓ | ✓ | most |
| Per-key colours | ✓ (dongle), wired pending | ✓ wired (persistent) | trenbolone, cloudglides |
| Software animations (live stream) | ✓ | ✓ (about 21 fps wired) | cloudglides |
| Audio-reactive | ✓ (WASAPI loopback) | ? | trenbolone (`aula_music.rs`) |
| **Screen-reactive** | **✗** (not in current code, despite the brief's note) | ✗ | FaizAsta "screen" refers to F75 Max/S75 displays |
| Remapping / FN layers | ✓ | – | trenbolone, FaizAsta |
| Macros | ✓ (dongle) | – | trenbolone (wired, fixed bugs documented) |
| Bluetooth | reads (slow) | ✗ | view-only elsewhere |

## Project licence: decided

**Apache-2.0 only**, chosen by the owner on 2026-12-11. Files: `LICENSE`, `NOTICE`, `THIRD_PARTY_NOTICES.md`.

- May be incorporated, with attribution in `THIRD_PARTY_NOTICES.md`:
  - Lumen75 and cloudglides (MIT): keep their MIT notice.
  - Keylux (Apache-2.0): carry over its NOTICE content and mark modified files.
- Used **only as protocol references** (facts re-derived and verified on our hardware, never copied as code):
  - GPL projects: OpenRGB, OpenRazer, AulaToolkit.
  - Unlicensed projects: TrueIG, FaizAsta, trenbolone.
- In practice the protocol facts our code needs are now taken from the official apps' own USB traffic (captures of 2026-12-11), so borrowing code is optional rather than required.