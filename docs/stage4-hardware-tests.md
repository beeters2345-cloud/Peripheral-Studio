# Stage 4 hardware tests: ASUS TUF A14 keyboard, Razer Naga Pro, unified Chroma Studio

These tests need the real devices and the owner at the computer. Never mark a test as passed without seeing it on the device.

## Regression test (2026-12-24, nobody watching)

The release build ran on the AULA F75 (cable), Razer Naga Pro (cable) and ASUS TUF A14, with a copy of the settings. "Passed" here means the device accepted or confirmed the commands and the app sent the right colours. **Nobody looked at the lights**, so colours as seen by eye are not part of this result.

| Test | Result | Confirmed by |
|---|---|---|
| Three devices found once each, lighting restored 0.7 s after start | Passed | Firmware answers; the TUF by model name and driver |
| Red, green, blue, white and six brightness steps on the F75 and Naga Pro | Passed | Colours sent; no failed write |
| All 80 F75 keys lit one at a time | Passed | Colours sent: only the tested key was lit each time; 135 writes, none failed |
| Caps Lock colours its own key only, and only while on | Passed | Colours sent |
| Naga side panel test colour and limit | Passed: wheel and logo did not change | Colours sent |
| Naga side panel at 10 to 100 % white | Held at the owner's saved limit from 20 % up | Colours sent |
| TUF A14: four levels; Ambient with a dark screen | Passed: no level changes in 2 s | Level read back |
| Eleven effects on all three devices at once | Passed | No failed write (F75 and Naga; the TUF has no write counter) |
| Sync off for one device | The others carry on; the mouse comes back | Device status |
| F75 after Sync off | Own effect back (Always on, brightness 9) | Lighting block read back |
| Window hidden for five minutes | Web view released, lighting carries on, window reopens in 0.7 s | Log and process list |

Frame rates: F75 16 per second (59 ms per write), Naga Pro 27 per second over the cable. Not tested: unplugging, sleep and wake, the Naga's receiver, Bluetooth, and Ambient on the TUF with a changing screen.

## Results (2026-12-12, owner observing)

| Test | Result |
|---|---|
| Naga firmware read (identity) | Passed: v2.02 |
| Naga solid colour, then three zones (wheel R, logo G, side B) | Passed |
| Naga in the app: Static colour, brightness 20 %, off, on | Passed |
| Naga Breathing and Spectrum in the app | Stuttered at first (30 fps render vs 46 ms frames); after pacing fix and 23 ms frames over the cable: smooth |
| Naga Connection card | All five steps ticked |
| ASUS levels Off/Low/Medium/High (script and app) | Passed; each level read back |
| ASUS Fn keys | Fn changes are detected through DSTS and kept |
| ASUS Breathing | Stepped through levels at first; now uses the keyboard's own Breathe mode (B3, not saved): smooth |
| ASUS Static after Breathing | Stops breathing, steady |
| ASUS Audio Meter | Followed sound slowly at first; after 100 ms writes and 150 ms release: follows closely |
| Desk wave on F75 + Naga + ASUS together | All three follow. One run reported stutter; not reproduced on the next build, where timing logs showed Naga frames every 23.9 ms (max 24.9) and no errors |
| F75 after the changes | Same as before |

Not yet tested by eye: ASUS Ambient Awareness, custom brightness and reactive in this build; Naga over the HyperSpeed receiver.

## Status labels

| Label | Meaning |
|---|---|
| Implemented and software tested | Built and covered by automated tests with simulated devices |
| Verified through existing protocol evidence | Matches captured traffic from the vendor app, or the published protocol |
| Awaiting physical hardware verification | Not yet seen working on the real device |
| Unsupported due to hardware | The device cannot do it |

| Feature | Status |
|---|---|
| ASUS model detection (FA401W only) | Implemented and software tested; awaiting physical hardware verification |
| ASUS backlight levels Off/Low/Medium/High over ATKACPI | Implemented and software tested; awaiting physical hardware verification |
| ASUS Fn-key level preserved (read-back and adopt) | Implemented and software tested; awaiting physical hardware verification |
| ASUS rate limit (≤ 10 writes/s, changes only), hysteresis | Implemented; write rate measured on the laptop |
| ASUS colours, per-key or zone effects, levels between the four | Unsupported due to hardware |
| ASUS White Area Detection and Screen Luminance ambient | Implemented and software tested; awaiting physical hardware verification |
| ASUS custom brightness (keyframes), reactive on key press | Implemented and software tested; awaiting physical hardware verification |
| ASUS battery, idle and display-off rules | Implemented and software tested; awaiting physical hardware verification |
| ASUS brightness response (calibration) | Implemented and software tested |
| Naga Pro 3-zone live frames (wheel, logo, side panel) | Verified through existing protocol evidence (Synapse captures); awaiting physical hardware verification |
| Naga Pro identity check (firmware read) | Verified through existing protocol evidence; awaiting physical hardware verification |
| Naga Pro brightness | Implemented in software (frame scaling); the stored brightness is never written |
| Naga Pro 2- and 6-button side plates lit | Unsupported due to hardware (only the 12-button plate has LEDs) |
| Naga Pro lighting over Bluetooth | Unsupported due to hardware (not available over Bluetooth) |
| Naga Pro colour calibration (separate from the keyboards) | Implemented and software tested |
| Unified desk Studio, shared clock, desk configurations | Implemented and software tested (demo mode); awaiting physical hardware verification |

## Before you start

1. Quit Razer Synapse (tray icon included) for the Naga tests. G-Helper and the ASUS services may keep running: they can change the backlight level too, and Peripheral Studio keeps a level it sets.
2. Open the device's **LIGHTING** page and click **Turn on Sync** in the Connection card (or switch on **Sync with keyboard / mouse**). That one switch is the permission: until then the device is sent nothing, not even an identity check. **Settings → Hardware tests** shows the same switch.
3. The Connection card shows Detected, Authorised, Connected, Synchronised and Responding; Responding is ticked only after the device acknowledged a command.
4. To stop at any time, switch Sync off, or withdraw the permission in Settings. The ASUS keyboard can always be changed with its Fn keys.

## A. ASUS TUF A14 keyboard backlight

| # | Step | Expected |
|---|---|---|
| A1 | Note the level the keyboard has now (set it with Fn to Medium). Allow the hardware test | The tab shows Verified. Nothing changes on the keyboard yet |
| A2 | Sync on. Quick Effects **Static**, Brightness **High** | Backlight High within a second |
| A3 | Brightness Low, Medium, Off, High | Each level exactly; no flicker between levels |
| A4 | Press the Fn brightness keys while Static is shown | The level changes and stays. The sync bar says it was set with the Fn keys |
| A5 | Change the effect | Peripheral Studio takes over again |
| A6 | **Breathing**, speed slow | The keyboard's own smooth breathing up to the Brightness level |
| A7 | **Custom brightness**, preset Heartbeat | Steps follow the curve's levels |
| A8 | Custom brightness, Start **On key press** (preset Key flash). Type on the laptop keyboard | Lights on key press, then fades by level. Keys on the external F75 do not trigger it |
| A9 | **Reactive** | Any key on the laptop keyboard lights it, then it fades |
| A10 | **Ambient Awareness**, Detection **White areas**. Open a white document full screen, then a dark video | White page: High. Dark video: Off. Mixed: in between |
| A11 | Detection **Screen brightness** | Follows the overall screen lightness |
| A12 | Brightness response **Dimmer**, then **Brighter** | Same effect, fewer or more High steps. Other devices unchanged |
| A13 | Switch off lighting: When idle for 1 min. Do not touch anything | Off after 1 minute, back on input |
| A14 | On battery power ✓, limit Low. Unplug the charger | Not above Low on battery; full level again on mains |
| A15 | When display is turned off ✓. Turn the display off (Win+P or timeout) | Backlight off, back when the display returns |
| A16 | With the light switched off by a rule, quit Peripheral Studio from the tray | The level from A1 returns |
| A17 | Start Armoury Crate or G-Helper | The tab shows the conflict; nothing is sent until it closes |

## B. Razer Naga Pro

| # | Step | Expected |
|---|---|---|
| B1 | Wired. Allow the hardware test | Verified, firmware shown in Device information |
| B2 | Sync on. Quick Effects **Static**, white | Wheel, logo and side panel white (12-button plate fitted) |
| B3 | **Spectrum Cycling** | All three zones cycle smoothly, no stutter |
| B4 | Side plate: choose **6 buttons** | Side zone goes dark in the preview and on the mouse; nothing else changes |
| B5 | Brightness 30 | Dimmer. Replug the mouse: its own stored brightness is unchanged |
| B6 | Switch to the HyperSpeed receiver | Lighting continues after the identity check |
| B7 | Bluetooth | The sync bar says lighting over Bluetooth is not supported; nothing is sent |
| B8 | Quit Peripheral Studio, then replug | The mouse returns to the lighting stored by Synapse (frames are never stored) |
| B9 | Start Synapse | The tab shows the conflict; nothing is sent |
| B10 | Calibration card: calibrate against the display | Mouse colours change; the F75's calibration does not |

## C. Unified Chroma Studio (Home → Chroma Studio)

| # | Step | Expected |
|---|---|---|
| C1 | All three devices connected and verified, each with Sync on. Add a **Wave**, Synchronise on, **Apply to devices** | The wave moves from the F75 to the mouse to the laptop keyboard, in step |
| C2 | Drag the mouse to the left of the F75 on the desk, Apply | The wave reaches the mouse first |
| C3 | Untick **Shared effects** on the mouse, give it its own Static red, Apply | Mouse red, keyboards keep the wave |
| C4 | Add **Ambient Awareness** as a shared effect, Apply | F75: per-key screen colours. Naga: zone colours. ASUS: white level from white areas |
| C5 | Save the desk, restart Peripheral Studio | The desk is still listed and loads the same layout |
