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

## Coexistence notes

- Synapse's filter driver and services (`RzActionSvc`, Chroma SDK services, `RazerAppEngine`) run all the time. Our app must detect them and either share politely or ask the user to quit Synapse before taking control.
- Synapse applies changes immediately (no Save), so UI study must stay read-only.
