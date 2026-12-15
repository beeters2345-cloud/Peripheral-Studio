# Stage 3 hardware tests: AULA F75 lighting

These tests need the real F75 and the owner at the computer. Results go into `docs/stage3-verification.md` (one row per effect) and `docs/progress.md`. Never mark a test as passed without having seen it on the keyboard.

There is no Save button any more: every change shows on the keyboard at once when **Sync with keyboard** is on. Quick Effects are written to the keyboard's memory (the official app's commands, 350 ms after the last change). Advanced Effects (Chroma Studio) are streamed and never stored, unless **Store in keyboard** is pressed.

## Before you start

1. Connect the F75 **with the USB cable**. Receiver and Bluetooth are not covered.
2. Quit the official AULA app (`OemDrv.exe`), including its tray icon. Peripheral Studio refuses to send while it runs.
3. Make an independent backup with `tools\f75_backup.py`.
4. Start Peripheral Studio from the desktop shortcut (it rebuilds first if needed) and open the F75 tab. The device must show as **Verified**.
5. LIGHTING tab. The bar under the keyboard shows the sync state; **Sync with keyboard** must be on.

## A. Quick Effects (stored in the keyboard)

For each row, also set the same effect in the official AULA app afterwards (close Peripheral Studio first) and compare what the keyboard shows.

| # | Step | Expected |
|---|---|---|
| A1 | Effects card, Quick Effects, **Static**. Color: red | Within half a second all keys red. Sync bar: stored. A backup folder `%APPDATA%\PeripheralStudio\backups\f75-…` exists |
| A2 | Unplug and replug the cable | Still red |
| A3 | Drag Brightness to 30 | Dimmer while dragging stops; one write at the end |
| A4 | Each effect in the list: select it | The keyboard shows that effect. Write the result in the verification table |
| A5 | Breathing, Speed Slow then Fast | Speed changes. Note which end is slow |
| A6 | Breathing, tick **Random Color** | Cycles through the keyboard palette |
| A7 | Neon stream, palette swatch 2, Color green | Green stream |
| A8 | Brightness toggle off, then on | Dark, then the effect returns |
| A9 | **Off** in the list | Dark |
| A10 | **Custom (per key)**: Clear all, brush WASD red, Arrows blue (Quick selections) | Only those keys lit, as painted |
| A11 | Paint Esc, Space, Enter, Right, Fn different colours | Each colour on the right key |
| A12 | Replug | Per-key colours stay |
| A13 | Restore the original: Neon stream, orange (`#ff8000`), brightness ~89, speed one step below Fast | Matches the original look |

## B. Advanced Effects (streamed)

| # | Step | Expected |
|---|---|---|
| B1 | Effects card, **Advanced Effects** | The keyboard follows the preview within a second. Sync bar: streaming |
| B2 | Open Chroma Studio. Add **Static**, select WASD with the select tool, colour red | Only WASD red on the keyboard, over the wave |
| B3 | Leave the scene still for two minutes (pause with Space) | **The keyboard keeps showing the frozen frame.** It must not go black or revert |
| B4 | Type normally for a minute while streaming | No dropped, doubled or stuck keys |
| B5 | Add **Reactive**, type on the F75 | Pressed keys light up in the preview and on the keyboard |
| B6 | Hide a layer, hide a group, reorder layers by dragging, undo (Ctrl+Z), redo | Each change shows on the keyboard at once |
| B7 | Switch back to Quick Effects | The keyboard returns to the Quick Effect |
| B8 | Advanced again, then quit from the tray | The keyboard returns to its stored Quick Effect |
| B9 | Advanced, unplug the cable, wait, replug | No error loop; streaming resumes on reconnect |
| B10 | Static scene, **Store in keyboard**, quit | The colours stay without Peripheral Studio |
| B11 | If B1 shows nothing: note it. Keylux says block byte 59 must be `0x47` for streaming; on this board it already is | — |

## C. Profiles and power

| # | Step | Expected |
|---|---|---|
| C1 | Profile menu: New profile, change the effect, switch back to the first profile | The keyboard switches with the profile |
| C2 | Restart Peripheral Studio | The active profile is applied without any click |
| C3 | Switch off lighting: "When idle for" 1 minute, leave mouse and keyboard | Lighting off after a minute, back on at the next key press |
| C4 | "When display is turned off", turn the display off | Lighting off, back on with the display |

## D. Safety checks

| # | Step | Expected |
|---|---|---|
| D1 | Sync with keyboard off, change effects | Preview changes, keyboard does not |
| D2 | Start the AULA app | Sync bar: refused, "OemDrv is running…". Nothing sent |
| D3 | Compare the backup's `led_block.bin` with a fresh `tools\f75_backup.py` read after A13 | Only lighting bytes (offsets 9, 10, 58–125) differ, if any |

## E. Colour calibration (pending, added 2026-12-12)

Design and support levels: [calibration-and-ambient.md](calibration-and-ambient.md). The wizard streams test colours; nothing is stored in the keyboard until a preset is saved and a Quick Effect is written.

| # | Step | Expected |
|---|---|---|
| E1 | LIGHTING tab, COLOR CALIBRATION card before any preset exists | "Not calibrated", toggle disabled, keyboard unchanged |
| E2 | Calibrate display → Display step | Every connected display listed with name, resolution, HDR state. Choosing another display shows the reference full screen there; no display setting changes |
| E3 | White balance: move Red to 60 % | Keyboard white turns cyan-ish at once, no Apply needed |
| E4 | Primaries: Red hue +20° | Red keys shift towards orange at once |
| E5 | Brightness and gamma: 10 % level, then "Check with a gradient" | Dark grey visible but dim; gradient smooth, no visible steps |
| E6 | Verify: Before / After | Keyboard switches between original and calibrated colours |
| E7 | Cancel (also try Esc, and hiding the window to the tray) | Previous effect, brightness and calibration back; reference window gone |
| E8 | Run again, Save as "Test" | Card shows "Test" applied; Chroma Studio static white looks calibrated |
| E9 | Restart Peripheral Studio | "Test" still selected and applied |
| E10 | Quick Effect Static with a colour; then Random Color; then effect 3 | Card says Partly / Not calibrated / Not calibrated; keyboard colour matches what the card says |
| E11 | Rename, Duplicate, Delete the preset; Reset calibration | Each takes effect at once; Reset keeps presets, keyboard back to original colours |
| E12 | `tools\f75_backup.py` after E10 vs. before | Only lighting bytes changed (offsets 9, 10, 58–125) |

## F. Ambient Awareness (pending, added 2026-12-12)

| # | Step | Expected |
|---|---|---|
| F1 | Chroma Studio → Add effect → Ambient Awareness, play a video | Keys follow the screen; left keys follow the left of the screen (Spatial) |
| F2 | Video with subtitles, then a letterboxed film | Subtitles do not turn the keyboard white; black bars ignored |
| F3 | Scene cut, then a slowly changing scene | Cut followed quickly, slow scene without flicker |
| F4 | Each sampling mode and performance mode | Behaves as described; Task Manager: record CPU and GPU for Peripheral Studio per mode |
| F5 | Hide the layer, or switch the profile to a Quick Effect | Sampling stops within about 2 s (status line "Not sampling") |
| F6 | Turn the display off (Windows power settings), unplug and replug the keyboard | Sampling pauses; resumes; no errors |
| F7 | Calibration on during F1 | Ambient colours are calibrated |
| F8 | After 10 minutes of F1, `tools\f75_backup.py` vs. before | No stored lighting changed by Ambient (live frames only) |
| F9 | HDR on (if the display supports it) | Colours similar to SDR, highlights not blown out |
| F10 | A portrait (rotated) display as the source | Left/right/top/bottom mapping correct (not verified yet) |

## Recovery

If the keyboard shows something unexpected, run `tools\f75_restore.py` with the backup folder from A1 (or the one made before starting), or use the AULA app's lighting page. Never use the AULA app's factory **Reset**.
