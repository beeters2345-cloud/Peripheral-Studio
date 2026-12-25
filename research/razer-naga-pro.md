# Razer Naga Pro: findings (Stage 1, first pass)

Priority 4 in the brief. Nothing is implemented until the F75 is complete. This page records what was observed so Stage 6 doesn't repeat it.

## Device on this PC

| Item | Value | Source |
|---|---|---|
| Connection during research | Wired (`1532:008F`, serial `000000000000`). Wireless PID is `0x0090` | verified here / OpenRazer |
| bcdDevice | `0x0100` | verified here |
| Interfaces | 4 HID: if0 boot mouse (Feature 90 B = classic Razer control report), if1 keyboard-ish multi-collection (NKRO id 1, consumer, system, ids 4/5), if2 boot keyboard (side-button keys), if3 **HID LampArray** (usage page `0x59`, feature ids 1-7) | verified here (descriptor survey) |
| Razer drivers | Upper filter `RzDev_008f` on the mouse and keyboard HID devices, `RzCommon` (RZCONTROL), `mshidkmdf` virtual devices (RZVIRTUAL). Package folders `C:\Program Files (x86)\Razer\PID008fDrv` and so on | verified here |
| Battery | 100 %, charging (Synapse) | verified here |

The LampArray interface means Windows Dynamic Lighting (and the Chroma app's "WDL compatible devices") can drive its LEDs through a standard API, a possible vendor-neutral lighting path. Not tested.

## Synapse 4.0.896 Naga Pro pages (UIA dumps in `research/ui/synapse/`)

- Header: profile dropdown (`PAVILION16G-Default`), profile actions (…), onboard-memory indicator, tabs CUSTOMIZE / PERFORMANCE / LIGHTING / POWER / CALIBRATION, battery % with charging icon, help.
- **Customize**: mouse illustration with leader-line labels per button (Left/Right/Scroll click, Scroll up/down, repeat scroll, side buttons such as "Q", "Switch Apps", "Cycle Up Sensitivity Stages", "Cycle Up Profile"). Side-plate selector with 4 thumbnails (top view, 2-, 6- and 12-button plates; the 2-button plate is marked active). Standard / Hypershift toggle. HyperSpeed multi-device pairing panel.
- **Performance**: Sensitivity Stages toggle, 5 DPI stages (300/400/800/6400/20000, range 100-20000, each with a colour dot, number field and slider). Wired polling rate 125/500/1000 Hz. Button to open the Windows mouse properties.
- **Lighting**: brightness toggle and slider (0-100, currently 14). Switch off lighting when the display is off, or after 1-15 idle minutes. Effects: Quick Effects / Advanced Effects (Chroma Studio "Chroma Effect 3" in use, "Launch Chroma Studio").
- **Power**: wireless sleep after 1-15 min (currently 5). Low-power mode below 5-100 % battery (currently 5).
- **Calibration**: Smart Tracking / Manual Calibration. Surface cards (Default, Mouse Mat calibrated 19 Oct 2024, Razer Firefly Cloth Edition active, Add a surface). Manual lift-off distance 1-10, asymmetric cut-off, reset instructions.

## Open-source coverage (OpenRazer GPL-2.0-or-later, OpenRGB GPL-2.0)

OpenRazer `RazerNagaProWired`/`Wireless` methods: DPI x/y, max DPI 20000, DPI stages, poll rate, battery, charging, idle time, low-battery threshold, logo / scroll wheel / thumb-grid effects (static, spectrum, wave, reactive, breath single/dual/random, none), brightness, custom frame (matrix 1×3). The wireless model adds charge effect/colour. OpenRGB has wired, wireless, V2 and V3 entries with 3 zones (scroll wheel, logo, numpad).

**Not covered by either project:** button remapping and Hypershift, side-plate detection, onboard profile storage, surface calibration, macros. These need USB captures of Synapse in Stage 6.

## Synapse / Chroma capture (2026-12-11, wired `1532:008F`)

Same method as the AULA capture: Synapse was driven by UI Automation (`tools/uia_act.py`, by element name) and by scripted clicks (`tools/ui_act.py`), with timestamped markers. Control transfers were captured through the privacy filter and decoded with `tools/razer_decode.py`, which uses OpenRazer's 90-byte report layout. Decoded result: `research/hid/2026-12-11_synapse_chroma_naga_writes.json`. Every changed setting was put back through Synapse afterwards (values below).

Owner's settings before the session (restored afterwards):
- DPI stages on: 300 / 400 / **800 (active, stage 3)** / 6400 / 20000.
- Polling rate 1000 Hz.
- Brightness 14 %, with both switch-off options off.
- Advanced Effects (Chroma Studio).
- Sleep 5 min, low-power mode at 5 %.
- Bindings: Q, Switch Apps and Cycle Up Sensitivity Stages customised. Cycle Up Profile at its default.

| Setting | Class / id | Args (captured) | Agrees with OpenRazer |
|---|---|---|---|
| DPI stages | `04 / 06` | `01 [active 1-5] [count 05]`, then per stage `[n 0-4] [X u16 BE] [Y u16 BE] 00 00` | yes |
| Polling rate | `00 / 0E` | `01 [01=1000, 02=500, 08=125]` | rate codes yes. Command id 0E differs from OpenRazer's 05 |
| Brightness | `0F / 04` | `01 00 [0-255]` (14 % → 23, 50 % → 7F) | yes (extended matrix) |
| Sleep timer | `07 / 03` | seconds as u16 BE (300 → `01 2C`, 600 → `02 58`) | yes |
| Low-battery threshold | `07 / 01` | `[percent·255/100]` (5 % → 0D, 20 % → 33) | yes |
| Lighting mode switch | `0F / 02` | `00 00 08 00 00 00` = custom-frame mode (sent once, when Chroma takes over) | yes |
| Live frame | `0F / 03` | `00 00 [row 0] [first 0] [last 2]` + 3 × RGB | yes (1 × 3 matrix) |
| Button binding | `02 / 0C` | `01 [button] [layer 00 std / 01 Hypershift] [type] [len] [data…]` | **not in OpenRazer**: new |

Behaviour learned:
- **All Chroma lighting is software-rendered**, including Static/Breathing/Wave/Fire/Starlight/Wheel quick effects and Chroma Studio. Synapse sends one mode switch (`0F/02`, effect 08), then streams 3-LED frames every **46 ms (~21.7 fps)**, even while idle. Our RGB engine can do the same, and there are no hardware effect ids to map for this mouse.
- Editing a DPI stage in Synapse also makes that stage the active one. Our app should keep the user's active stage unless they change it.
- Changes apply at once (no Save button). Polling rate and power settings are single reports.
- **Binding Save rewrites the whole button table** (about 14 reports for the visible plate and both layers).
  - Button `0x0E` = "Cycle Up Profile". Default `07 01 04`. Remapped to K = `02 02 00 0E` (keyboard: length 2, modifiers, HID usage).
  - Other types seen: `0C 01 01` on button `0x53` (sensitivity cycle up) and `06 01 06` on button `0x0C`. Button ids 0x50-0x55 hold keyboard keys (the six-button plate, corrected 2026-12-25).
  - Full type map: to finish in Stage 6 with more captures (macro, mouse function, Hypershift), always restoring through Synapse.
- Not captured: calibration (lift-off, surface), macros, Hypershift edits, profile switching, side plates 6/12. Listed for Stage 6.

## Coexistence notes

- Synapse's filter driver and services (`RzActionSvc`, Chroma SDK services, `RazerAppEngine`) run all the time. Our app must detect them and either share politely or ask the user to quit Synapse before taking control.
- Synapse applies changes immediately (no Save), so UI study must stay read-only.

## Repair and hardware verification (2026-12-12)

- **Why nothing reached the mouse:** the adapter picked the control interface by looking for the 90-byte feature item (`95 5A` + `B1`) in the report descriptor. Windows/hidapi rebuilds the descriptor and drops that constant item, so no collection matched and the app reported "found 0". It now selects interface 0, usage page 0x0001, usage 0x0002, the same rule OpenRGB's detector uses (`REGISTER_HID_DETECTOR_IPU(..., 0x00, 0x01, 0x02)`).
- Verified on the owner's wired Naga Pro (firmware v2.02), each step confirmed by eye: solid colour, three zones (wheel R, logo G, side B), breathing, spectrum, brightness, off, desk wave with the other devices.
- Transaction about 5 ms (median 4.7–5.0, max 12). No busy replies or errors at 46, 33, 23 or 16 ms per frame.
- Pace: Synapse streams every 46 ms; at that pace a slow Spectrum showed visible colour steps (about 9/255 per frame). Over the cable the app now sends every 23 ms (owner: smooth at 23 and 16 ms); over the receiver it keeps 46 ms. The controller renders at the same pace and each rendered frame is sent once, so the animation advances evenly (rendering at 30 fps for a 46 ms device made it stutter).
- Razer background services (RzSDK etc.) did not interfere; only the Synapse UI process (razerappengine.exe) is treated as a conflict.

## Stage 4 implementation notes (2026-12-12)

The lighting adapter is in `crates/adapters/razer-naga-pro` and has only been tested against a simulated mouse (`sim.rs`).

**Report format.** 90-byte feature report with transaction id `0x1F`. The CRC is the XOR of bytes 2..87. Source: OpenRazer protocol facts, and the Synapse captures above.

**Allow-list.** Every command is checked before it is sent. Only these are allowed:
- `0F/02` with the NOSTORE flag only (custom-frame mode);
- `0F/03` (frame);
- reads `0F/84` (brightness), `00/81` (firmware), `07/80` (battery) and `07/84` (charging).

`0F/04` (set brightness) uses VARSTORE, which is persistent, so it is refused. Brightness is applied in software by scaling the frame instead.

**Frames.**
- One frame per 46 ms at most, the same cadence as Synapse.
- Identical frames are skipped, with a 1 s keep-alive.
- LEDs: 0 is the wheel, 1 the logo, 2 the side panel.

**Side plates.** Update 2026-12-25: `00/B9` reports the plate on another owner's unit, see [devices/razer-remapping.md](devices/razer-remapping.md); unconfirmed on this one. Before that: there is no verified way to read which plate is fitted. The owner chooses it on the Lighting page, and the side zone is forced to black unless the 12-button plate is chosen.

**Connections.** Bluetooth is not supported. Wired and HyperSpeed receiver are allowed after the identity check (the firmware read).

**Conflicts.** While Synapse runs, the mouse is "Deferred" and nothing is sent.
