# Stage 3 hardware tests: AULA F75 lighting

Everything in Stage 3 was built and tested without touching the keyboard (unit tests, captured-frame tests, a simulated keyboard and headless UI rendering). These tests need the real F75 and the owner at the computer. Until they pass, the lighting features stay marked **Not verified** in the app and **Device output** stays off by default.

Record each result (pass / fail, what was seen) in `docs/progress.md`. Never mark a test as passed without having seen it on the keyboard.

## Before you start

1. Connect the F75 **with the USB cable**. Receiver and Bluetooth are not covered.
2. Quit the official AULA app (`OemDrv.exe`), including its tray icon. Peripheral Studio refuses to send while it runs.
3. Optional but recommended: make an independent backup with `tools\f75_backup.py`.
4. Start Peripheral Studio, open the F75 tab. The device must show as **Verified**.
5. Lighting tab: click **Read from keyboard**. Expected: the current effect (the orange Neon stream) appears in the editor. This read changes nothing.
6. Turn on **Send lighting to the keyboard** (Device output card).

## A. Hardware effects (persistent writes)

| # | Step | Expected |
|---|---|---|
| A1 | Choose **Static**, palette colour 1 = red, Single colour, brightness 9, **Save to keyboard** | Message names the backup folder. All keys red. A folder `%APPDATA%\PeripheralStudio\backups\f75-…` exists with `manifest.json` |
| A2 | Unplug and replug the cable | Still red (stored in the keyboard) |
| A3 | Brightness 3, Save | Visibly dimmer |
| A4 | Each effect in the list (Breathing, Spectrum cycling, Flash away, Raindrops, Ripples, Starlight, Retro snake, Neon stream, Reactive, Wave, Rotating windmill, Colourful waterfall, Blossoming): select, Save | The keyboard shows that effect. Note any whose name does not match what you see |
| A5 | Breathing, speed Slowest then Fastest, Save each | Speed changes |
| A6 | Breathing, **Colourful**, Save | Cycles through the 7 palette colours |
| A7 | Neon stream, edit palette colour 1 to green, Single colour (slot 1), Save | Green stream |
| A8 | Mode **Off**, Save | All keys dark. Then restore an effect |
| A9 | Restore your original setup: Neon stream, orange (`#ff8000`), brightness 8, speed 3, Save | Matches the original look |

## B. Per-key colours (persistent)

| # | Step | Expected |
|---|---|---|
| B1 | Mode **Per-key colours**, Clear all, select WASD, pick red; select Arrows, pick blue; **Save to keyboard** | Only WASD red and arrows blue; other keys dark |
| B2 | Replug the cable | Unchanged |
| B3 | Check key positions: paint Esc, Space, Enter, Right arrow, Fn each a different colour, Save | Each colour is on the right key (LED slot map check) |

## C. Live Studio output (not stored)

| # | Step | Expected |
|---|---|---|
| C1 | Studio tab, default Wave layer, **Live output** on | The keyboard follows the in-app preview. Status: "Live output on" |
| C2 | Type normally for a minute while live output runs | No dropped, doubled or stuck keys (frames are limited to 21 per second) |
| C3 | Add a **Reactive** layer, type on the F75 | Pressed keys light up in the preview and on the keyboard |
| C4 | Live output off | The keyboard returns to its stored effect (from section A) |
| C5 | Live output on, then quit from the tray | The keyboard returns to its stored effect |
| C6 | Live output on, unplug the cable | Status shows "Live output stopped". No error loop. Replugging does not resume by itself |
| C7 | If C1 shows nothing: note it. Keylux reports lighting block byte 59 must be `0x47` for streaming; on this board it already is (capture of 2026-12-11), so a failure here needs a new capture of the AULA app's music mode | — |

## D. Safety checks

| # | Step | Expected |
|---|---|---|
| D1 | With Device output **off**, try Save to keyboard / Live output | Buttons disabled; nothing sent |
| D2 | Start the AULA app, then try to save | Refused: "OemDrv is running…" |
| D3 | While Live output is on, try **Save to keyboard** | Refused: "Turn off live Studio output first" |
| D4 | Compare the backup's `led_block.bin` with a fresh `tools\f75_backup.py` read after section A9 | Only lighting bytes (offsets 9, 10, 58–125) differ, if any |

## E. Profiles (no hardware needed, but check once)

Create, rename, duplicate, delete, export and import a profile. Profiles are files in `%APPDATA%\PeripheralStudio\profiles\lighting\aula-f75\`.

## Recovery

If the keyboard shows something unexpected, run `tools\f75_restore.py` with the backup folder from A1 (or the one made in step 3), or use the AULA app's lighting page. Never use the AULA app's factory **Reset**.
