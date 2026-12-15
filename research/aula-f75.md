# AULA F75: hardware and protocol findings (Stage 1)

Status key: **verified here** = observed on the owner's keyboard in this project. **Reported** = documented by another project as verified on their hardware. **Unverified** = from decompiled code or a single source only.

## The owner's keyboard

| Item | Value | Source |
|---|---|---|
| Connection during research | Wired USB-C | verified here |
| USB VID:PID (wired) | `258A:010C` (Sinowealth VID). Product string "Gaming Keyboard", manufacturer "BY Tech" | verified here |
| bcdDevice | `0x1100` | verified here (USB descriptor) |
| Variant | **Tri-mode AULA F75** (`Dev\kb\1` in the official app) | verified here: the `0x82` reply `03 00 00 00 00 cd` matches `Psd=3,0,0,0,0,cd` |
| Firmware | V11.0.0 (shown by the official app, USB) | verified here |
| 2.4 GHz dongle | `3554:FA09` (Compx) | official app KB.ini. Dongle not yet seen on this PC |
| Bluetooth | `3554:FA07` (LE "AULA-F75 5.0 KB"), `3554:FA08` (classic "3.0 KB") | reported (Lumen75) |
| Windows drivers | Stock only: `usbccgp`, `HidUsb`, `kbdhid`, `mouhid`. No vendor driver | verified here |
| Topology | Behind an external USB 2.0 hub (USBPcap3, device address 5 at capture time) | verified here |

**PID `258A:010C` is a generic Sinowealth ID** used by other boards, and OpenRGB registers it as "Sinowealth Keyboard". Detection must never rely on VID:PID alone. The identity check is the read-only `0x82` query, which the official app sends at startup, followed by the `0x84` lighting block, which must end in `5A A5`.

## USB / HID layout (wired)

Two interfaces, both HID, full-speed, 1 ms interval:

| Interface | Collections (usage page / usage) | Reports |
|---|---|---|
| 0 | `0x0001/0x0006` boot keyboard | Input 8 B, Output 1 B (LEDs) |
| 1 | `0x0001/0x0002` mouse | Input id 7 (7 B) |
| 1 | `0x0001/0x0006` NKRO keyboard | Input id 4 (15 B) |
| 1 | `0x0001/0x0080` system control | Input id 1 (1 B) |
| 1 | `0x000C/0x0001` consumer | Input id 2 (2 B) |
| 1 | `0xFF00/0x0001` vendor | Input id 3 (3 B) |
| 1 | `0xFF00/0x0001` vendor | Feature id 5 (5 B) |
| 1 | `0xFF00/0x0001` vendor (**config channel**, `MI_01&COL06`) | Feature id 6 (519 B + id = 520), Input id 6 (7 B) |

Raw data: `research/hid/2026-12-11_hid_survey.json` (report descriptors). The descriptor-only capture is in `research/captures/` (gitignored).

## What the official app does at startup (verified here, USBPcap)

With the app launched and its pages browsed but nothing saved, the only traffic to the keyboard was this, three times about 100 ms apart:

```
SET_REPORT feature id 6: 06 82 01 00 01 00 06 00 ...   (read cmd 0x02 | 0x80, sub 1, len 6)
GET_REPORT feature id 6 -> 06 82 01 00 01 00 06 00 03 00 00 00 00 cd   (14 bytes returned)
```

- The app identifies the variant from this reply and **does not read lighting, keymap or macros from the keyboard**. Its pages show its own saved profile (`%LOCALAPPDATA%\BYCOMBO4\AULA F75\profile.dct`, 13,312 bytes).
- With `ApplyNow=0` in `Cfg.ini`, nothing is written until Save is pressed.

## Wired protocol (feature report 0x06, 520 bytes)

Header: `[0]=06 [1]=cmd (read = cmd|0x80) [2]=sub (layer/group) [3]=0 [4]=total packets [5]=packet index [6..7]=payload length LE [8..]=payload`.
A read is SET_FEATURE (the request), a 20 ms wait, then GET_FEATURE. Writes are SET_FEATURE only, with no acknowledgement, so they are checked by reading back.

| Function | Write | Read | Status |
|---|---|---|---|
| Device / variant ID | — | `0x82` (sub 1, len 6) | **read verified here** |
| Lighting + device-settings block (128 B, ends `5A A5`) | `0x04` (`06 04 00 00 01 00 80 00`) | `0x84` (len 0x80) | **official app capture + read-back verified here** |
| Key matrix, sub = layer 0..3 (4 B per key, 512 B per layer) | `0x03` (`06 03 LL 00 01 00 00 02`) | `0x83` (len 0x200) | **official app capture + read-back verified here** (all 4 layers) |
| Palette table (7 colours × 3 B per effect, effect e at offset 21·e) | `0x0A` (`06 0A 00 00 01 00 00 02`) | `0x8A` (len 0x200) | **official app capture + read-back verified here**. It is the palette, not "solid colour" |
| Per-key colour table (3 planes × 126 B: R[0..125], G[126..251], B[252..377]) | `0x06` (`06 06 00 00 01 00 80 01`, 378 B + 6 zero bytes) | `0x86` (len 0x17A) | **official app capture + read-back verified here**. Persistent: only on Save, never for animation |
| Macro buffer (index table + records) | `0x05` (`06 05 00 00 01 00 LL LL`) | `0x85` (static analysis only, not sent) | **official app capture verified here** (format below) |
| Real-time frame (126 × interleaved RGB at matrix index) | `0x08` (`06 08 00 00 01 00 7A 01`) | — | **official app capture verified here**: one frame every 46.5-47 ms while music mode runs |
| Reset to factory | `0x11` | — | decompiled only. **Never send outside an explicit user "factory reset"** |
| Firmware-code regions | — | `0x88/0x8B/0x8E/0x91` | return firmware code. **Never needed** |

Safety notes collected from the reference projects:
- **Live frames need at least 46 ms between writes (≤21.5 fps)** on the cable (Keylux, measured against the vendor driver). Faster starves the keyboard's key-scanning loop: keypresses are dropped or doubled, and at worst the board stops responding until replugged. This is a hard cap for the RGB engine's wired transmit rate.
- `0x08` is described as both "live frame" and "writes memory" in the official app. Use only the exact header verified by two independent projects, and never vary it.
- Do not select the config collection by usage page or reply width. Probe each vendor collection by asking for `0x84` and requiring `5A A5` (Keylux lost wired support once by rejecting on width).
- Close the official app (`OemDrv.exe`, which stays in the tray) before talking to the board: it uses the same channel.

## 2.4 GHz dongle protocol (report 0x13, 20-byte output/input, interface 1, usage page 0xFF02)

`[0]=13 [1]=cmd (read = cmd|0x40) [2]=total (bit7 = error in replies) [3]=index [4]=(sub<<4)|len(≤14) [5..18]=payload [19]=sum(0..18)&0xFF`.
Commands: `0x01/0x41` keymap, `0x02/0x42` per-key colours, `0x03/0x43` macros, `0x04/0x44` lighting block, `0x06` reset, `0x07` online flag, `0x09/0x49` palettes, `0x0A/0x4A` profile/battery (first byte = %), `0x88` real-time groups `[R,G,B,count,idx…]` (≤126 B per frame, 5 ms packet gap, no ack). The dongle's `MI_01&COL06` (feature id 6, 7 bytes) is a constant status report, **not** the colour pipe. Reported on hardware by Lumen75, Keylux and trenbolone. Not yet tested here (no dongle connected).

Bluetooth: same packets as the dongle, but multi-packet replies are lossy and config traffic can disrupt typing. Treat it as view-only plus battery until proven otherwise.

## Official app capture (2026-12-11, AULA F75 v2.0 driving the wired board)

Method: the official app was driven by scripted clicks (`tools/ui_act.py`, which logs a timestamped marker before every action). USB control transfers of the F75 were recorded by `tools/capture_start.ps1`, which pipes USBPcap through `tools/usb_control_filter.py`, so only control transfers ever reach disk and keystrokes never do. Each write was attributed to the action that caused it and diffed against the block's previous state with `tools/aula_decode.py`. Decoded result: `research/hid/2026-12-11_aula_official_app_writes.json`. The raw control-transfer log stays local (`research/captures/`).

How the app writes:
- **Nothing is sent until Save.** Selecting an effect or moving a slider changes only the app's preview.
- **Lighting Save** reads the block first, then writes it back: `0x84` read, `0x04` write with only the edited bytes changed, then `0x0A` palette (all 512 B), or `0x06` per-key instead for Self-define.
- **Global settings** (Tap, Sleep, Debounce) write immediately with the same read-modify-write of the lighting block.
- **Key-assignment Save** writes `0x03` for every layer it considers changed, from the app's own profile, **without reading the keyboard first**. The first Save after the app starts wrote all four layers, which replaced the owner's stored Fn layer with the app's version. Our app must read-modify-write instead.
- Macros are uploaded (`0x05`) right after the keymap, only when a key is bound to a macro.
- The app never sent `0x11` (reset) or any firmware command during these captures. Reset was deliberately not clicked.

### Firmware effect ids (official app → offset 10)

| App effect | id | App effect | id |
|---|---|---|---|
| Fixed_on | 1 | Reaction | 12 |
| Respire | 2 | Sine_wave | 13 |
| Rainbow | 3 | Rotating windmill | 15 |
| Flash_away | 4 | Colorful waterfall | 16 |
| Raindrops | 5 | Blossoming | 17 |
| Ripples_shining | 7 | Self-define | 21 (0x15), plus offset 9 = 1 |
| Stars_twinkle | 8 | OFF | 0 (offset 9 = 0) |
| Retro_snake | 10 | Neon_stream | 11 |

This version of the app lists 16 entries. KB.ini's Rainbow_wheel (6), Shadow_disappear (9), Retinue scanning (14) and Rotating storm (18) are not offered. The ids match trenbolone's 1:1 numbering, not Lumen75's. The owner's earlier manual probe agrees: 12 dark until a key is pressed, 13 wave, 15 rotating, 16 flowing, 17 rainbow-like, and 18-34 dark.

### Lighting block offsets confirmed by the app

| Offset | Meaning (captured value changes) |
|---|---|
| 3 | Debounce: 0..4, shown as "stage" = value + 1 (owner: 1 = "2 Stage") |
| 9 | 1 = Self-define (per-key table) active |
| 10 | Effect id (table above) |
| 22 | Tap: 0 = off; on = sensitivity 1..127 (app default 10, slider 17..127) |
| 24 | Sleep: 0 = off; otherwise 30 s units (on = 10, slider 6 … 40) |
| 58 + 2·(id−1) | Brightness 0..9 for effect id |
| 59 + 2·(id−1) | `speed << 4 | colour`: speed 0..4, colour 0..6 = palette slot, 7 = Colourful |

Offsets 15, 18, 26 and 27 (Win lock, side bar, knob, OS mode) have no control in this app. They are changed by Fn combinations on the keyboard.

### Palette and per-key layouts
- Palette `0x0A`: effect *e* uses bytes `21·e … 21·e+20`: 7 colours of R,G,B. Slot 0 is the colour the app's picker edits (red `FF0000`, green `00FF00` and white `FFFFFF` were captured at 231..233 for effect 11).
- Per-key `0x06`: planar with 126-byte planes. F1 red set byte 12 (R plane, matrix index 12). F2 green set byte 144 = 126 + 18 (G plane, matrix index 18). The app pads the payload to 384 bytes (length field 0x180). The read `0x86` returns the 378 data bytes.
- Live frame `0x08`: **interleaved** `R,G,B` per matrix index (orange `FF 80 00` for index 20 at bytes 60..62). The app streams at 21.3-21.5 fps (gap ≥ 46.5 ms) and rewrites the lighting block (`0x84` + `0x04`) when music mode is switched off.

### Key slot format (`0x03`, 4 bytes per matrix index)

| Type | Bytes | Captured examples |
|---|---|---|
| Key / shortcut | `00 mods k1 k2` (mods: 01 Ctrl, 02 Shift, 04 Alt, 08 Win) | `00 00 00 04` A. Key combination Ctrl+Shift+K = `00 03 00 0E`. Commands use byte 2: Close window = `00 04 3D 00` (Alt+F4), Lock PC = `00 08 0F 00` (Win+L), Run = `00 08 15 00`, Zoom in = `00 01 2E 00`, Zoom out = `00 01 2D 00`, Show desktop = `00 08 07 00`, Task manager = `00 05 4C 00` (Ctrl+Alt+Del), Undo = `00 01 1D 00`, Save = `00 01 16 00`. Disable = `00 00 00 00` |
| Mouse | `01 btn 01 00` | Left 01, Right 02, Middle 03, Forward 05, Back 04 (tooltip names, as captured) |
| Consumer (HID page 0x0C) | `02 00 hi lo` | Play/pause CD, Mute E2, Stop B7, Previous B6, Next B5, Vol+ E9, Vol− EA, WWW home 0223, Calculator 0192, Mail 018A, My computer 0194, Favourites 022A, Brightness+ 006F, Brightness− 0070 |
| Macro | `03 mode count index` | mode 01 = cycle *count* times, 02 = until any key pressed, 04 = until the key is released (each verified by switching a key's mode and re-saving) |
| Keyboard function | `07 00 00 xx` | 01 Lock Win, 02 Lock keyboard, 04 **Reset** (tooltip). The owner's stored Fn+Esc is `07 00 00 04` |
| Lighting function | `08 xx yy 00` | seen in the stored Fn layer; not offered by this app |
| Fn | `0D 00 00 00` | |
| (signature) | last slot `00 00 5A A5` | |

### Macro buffer (`0x05`)

Captured for a macro named "pstest" recorded as A down, A up (16 ms), B down (15 ms), B up:
`04 00 1D 00 | 0C 70 00 73 00 74 00 65 00 73 00 74 00 | 00 00 00 04 | 80 00 10 04 | 00 00 0F 05 | 80 00 00 05`
- Index table: one entry per bound macro, `u16 offset, u16 size`. The first record follows the table.
- Record: name length in bytes, the UTF-16LE name, then 4-byte events.
- Event: `[bit7 release | type<<4 | delay bits 19..16] [delay 15..8] [delay 7..0] [HID code]`, where the delay is the wait **after** the event in ms.
- This matches cloudglides' static analysis in every byte, now confirmed against the official app's real output.
- Pitfall: the app silently drops events it cannot map to a key code. Events typed as Unicode (VK_PACKET) were uploaded as an empty macro.

### Not captured
- FN2 and Tap layers: same command, sub 2 and 3. No assignment was made there.
- Factory reset: never clicked.
- Side light bar, knob and OS mode: no app control.
- Profile import/export and language: local to the app.

Side effect to note: the owner's FN2/Tap layers (sub 2/3) were never backed up before the app overwrote them with empty layers. Their earlier content is unknown. They are empty now, as is usual for these layers. They are included in backups from now on.

## First backup of the owner's board (2026-12-11 13:00, read-only)

Tool: `tools/f75_backup.py` (allow-listed read commands only; refuses to run while `OemDrv.exe` is open; checks the `0x82` id before reading anything else; reads everything twice and keeps the backup only if both passes match).
Location: `%APPDATA%\PeripheralStudio\backups\f75-20261211-130055\` (`manifest.json` holds the SHA-256 of each block). Keep this folder: it is the restore point for every later write.

Decoded state:
- Hardware effect **id 11**, brightness 8, speed 3, colour slot 0. Effect 11's palette slot 0 is customised to `#FF8000` (orange). Both effect tables in the reference projects call id 11 a "stream" effect ("Neon_stream" / "Stream"), so this is the first data point for settling the effect-id dispute. **Confirmed by the owner (2026-12-11): the board shows an orange flowing effect.** So firmware id 11 = stream/flow, the orange colour comes from palette slot 0 of effect 11, and the lighting block and palette offsets decode correctly. Both reference tables agree on id 11, so the dispute over the other ids is still open.
- Side light bar mode 2 (breathing). Sleep 0 (never, matching the app's Sleep OFF). Knob mode 1 (lighting). OS mode 0 (Windows). Win lock off. Self-define flag 0.
- Per-effect slots 1-34: mostly brightness 9 / speed 4 / colour 7 (multicolour). Slots 21-29 brightness 7. Slots 30-34 hold other values (meaning unknown).
- Layer 0 (base): Esc = `00 00 00 29` ✓, ends `00 00 5A A5`. 79 plain keys plus Fn at matrix index 53 (`0D 00 00 00`) and the knob (`07 00 00 1D`). In wired mode index 53 reads as Fn, matching Lumen75's note.
- Layer 1 (Fn), as stored in firmware (differs from the app's KB.ini defaults):
  - F1 consumer 0x223 (browser home). F2 vol− (0xEA). F3 vol+ (0xE9). F4 Win+E (`00 08 00 08`). F5 `08 03 02 00`. F6 mute (0xE2). F7 vol−. F8 vol+. F9 previous (0xB6). F10 play/pause (0xCD). F11 next (0xB5). F12 vol+.
  - U/I/O = PrintScreen / ScrollLock / Pause. Delete = Insert. End = Home.
  - Vendor functions `07 00 00 xx` on Esc, `, 1, 2, 3, Q, W, E, G, B, LWin. `08 0x xx 00` on Tab, LShift, \, F5 and the arrows (lighting brightness/speed, effect cycling: meaning to map).
- Palette: effect 0 all black. Effects 1-22 default 7 colours except customised slots (4 distinct palettes in total, including effect 11's orange).
- Per-key colour table: 9 LEDs orange `#FF8000` (Esc, W, A, S, D and the four arrows), all others black: a gaming-style custom layout saved earlier.

## Lighting block (128 bytes)

| Offset | Meaning |
|---|---|
| 9 | 1 = per-key "self-define" mode selected (OemDrv: `block[9] = (selected == GaoshouIndex)`) |
| 10 | Hardware effect id |
| 15 | Win-key lock |
| 18 | Side light bar mode: 0 off, 1 fill, 2 breathing, 3 static |
| 24 (0x18) | Sleep timer, 30 s units (KB.ini `SleepHW` 2..40 = 60..1200 s). 0 = never. Wireless only |
| 26 | Knob mode: 0 media, 1 lighting |
| 27 | OS mode: 0 Windows, 1 Android, 2 Mac |
| 58 + 2·(id−1) | Per-effect brightness 0..9 (ids 1..18) |
| 59 + 2·(id−1) | Per-effect `(speed 0..4) << 4 | colour 0..7` (0..6 palette slot, 7 = multicolour/random) |
| 94 / 95 | Self-define (id 21) brightness / speed·colour (list position 18, not 58 + 2·20) |
| 96 / 97 | Off (id 0) slot (list position 19) |
| 126..127 | `5A A5` signature |

## Effects

The official app lists 18 effects plus Self-define and Off (KB.ini `LedOpt` + `text.xml`). Columns in `LedOpt`: index, hw, speed, brightness, direction, random, colour.

| # | App name | Speed | Brightness | Direction | Colour/random |
|---|---|---|---|---|---|
| 1 | Fixed_on | – | ✓ | – | ✓ |
| 2 | Respire | ✓ | ✓ | – | ✓ |
| 3 | Rainbow | ✓ | ✓ | – | – |
| 4 | Flash_away | ✓ | ✓ | – | ✓ |
| 5 | Raindrops | ✓ | ✓ | – | ✓ |
| 6 | Rainbow_wheel | ✓ | ✓ | – | ✓ |
| 7 | Ripples_shining | ✓ | ✓ | – | ✓ |
| 8 | Stars_twinkle | ✓ | ✓ | – | ✓ |
| 9 | Shadow_disappear | ✓ | ✓ | – | ✓ |
| 10 | Retro_snake | ✓ | ✓ | – | ✓ |
| 11 | Neon_stream | ✓ | ✓ | – | ✓ |
| 12 | Reaction | ✓ | ✓ | – | ✓ |
| 13 | Sine_wave | ✓ | ✓ | – | ✓ |
| 14 | Retinue scanning | ✓ | ✓ | – | ✓ |
| 15 | Rotating windmill | ✓ | ✓ | – | – |
| 16 | Colorful waterfall | ✓ | ✓ | – | – |
| 17 | Blossoming | ✓ | ✓ | – | – |
| 18 | Rotating storm | ✓ | ✓ | – | ✓ |
| 19 | Self-define (per-key) | – | – | – | – |
| 20 | OFF | | | | |

**Firmware effect numbering: settled** by the official app capture (see "Firmware effect ids" above). The KB.ini index in this table is the firmware id: trenbolone's 1:1 mapping is right, and Lumen75's table does not apply to this firmware (V11.0.0). Range: brightness 0..9 (app `Light=0..9`), speed 0..4.

Music mode (software, host streams `0x08`/`0x88`): 10 named presets (Audio dance, Dazzling, Clouds rise and snow fly, Light Field Change, The gurgling stream, Blooming, Pearl falling jade plate, Clouds follow the moon, Mountains and Flowing Waters, Raining like silk), plus gain factor, smoothness, colour and multicolour.

## Layout

- 81 entries in KB.ini `[KEY]`: 80 keys plus the knob (`Wheel`, encoded as `0x09,0x01,0x0700001D`). The last field is the matrix/LED index (column-major, 6 rows: `led = column*6 + row`, Esc = 0, F1 = 12, … PgDn = 87, End = 88, Right = 89).
- Pixel rectangles in KB.ini describe the vendor's key image. Our illustration must be drawn independently: use the index mapping and physical 75 % geometry, not the vendor image.
- Default FN layer (`[FN1]`): F1-F12 carry consumer codes (media, volume, mail, calculator and so on). Esc, `, 1-3, Q/W/E, G, B, Win, Tab, \, LShift and the arrows carry vendor function codes (`0x07……`, `0x08……`). The app text confirms only "Fn+W = Windows mode". The meaning of the rest (connection/profile/OS switching, Win lock, lighting brightness/speed) is **inferred and unverified**: map it on hardware.

## Official app feature inventory (AULA F75 v2.0, OemDrv.exe)

Pages and features seen in the UI (screenshots kept locally in `research/screens/`):

1. **Key assignment**: layers Default / FN1 / FN2 / Tap; profiles (add, delete, import, export, copy, rename); assignment tabs Keyboard (all keys, keypad, modifiers, FN/FN2), Mouse (left/right/middle/forward/back/scroll/double-click), Multimedia (play, stop, prev/next, volume, mute, screen brightness, mail, home, my computer, calculator, favourites, media player), Macro, Commands (close window, lock PC, run, show desktop, zoom, task manager, undo, save, Win lock, keyboard lock, reset), Key combination. Disable key. Restore key.
2. **Lighting**: effect list above, brightness, speed, colour or "Colourful", colour wheel with hex and RGB sliders, 8 swatches, 10 custom-colour slots, per-key painting in self-define mode (drag to select).
3. **Music**: on/off, 10 presets, gain factor, smoothness, colour or multicolour.
4. **Macro editor**: folders, new/record/stop/delete, event list with hold times, insert key/delay/mouse move (X/Y), cycle modes (N times, until released, until any key pressed), view scale, preview.
5. **Settings (Global)**: Device info (model, firmware, software), language, autorun, close-button behaviour (exit or tray), Tap (on/off plus sensitivity), Sleep (wireless only, 60-1200 s), Debounce (stage slider, currently 2), Reset to factory.
6. Firmware/driver update (needs USB; **out of scope: never flash**), cloud sharing centre and account (out of scope: no accounts).

Strings shared from the OEM framework but not applicable to the F75 (mouse DPI, polling, fire key and so on) were ignored.


## Stage 3 correction: what OemDrv.exe does (Ghidra, 2026-12-12)

OemDrv.exe (AULA F75 v2.0) was decompiled with Ghidra 12.2 to confirm the lighting protocol. The decompiled code is not in the repository (`research/re/` is ignored); only these facts are.

### The lighting block builder (`FUN_0048d810`)

- `block[9] = 1` only when the selected list entry is KB.ini `GaoshouIndex` (18 = Self-define).
- `block[10]` = the entry's hardware id (`LedOpt` column 2). `block[11]` = colour group (not used by the F75 entries).
- `block[0x38]` and `block[0x39]` are set to `0xFF`.
- For each `LedOpt` entry *i* (list position 0..19): `block[0x3A + 2i]` = brightness and `block[0x3B + 2i]` = `speed << 4 | colour`. The slot is the **list position**, not the hardware id: ids 1..18 sit at position id − 1, Self-define (21) at 18 (offsets 94/95) and Off (0) at 19 (offsets 96/97). Our earlier Self-define offset (98) was wrong; it was never written, and `LedBlock::slot` now uses this mapping.
- Other fields written from the global settings in the same block: `[3]` debounce, `[0x16]` tap, `[0x18]` sleep, `[0x1A]` knob mode. Peripheral Studio leaves all of them untouched (read-modify-write limited to 9, 10 and 58..125).
- **No direction byte** exists for any effect: the `LedOpt` direction column is 0 for every entry and the builder never reads it. Direction controls are therefore not offered for Quick Effects.

### Side light bar

The side LED branch of the builder runs only when a family flag in the config is set; it is not set for the F75 profile. For the family that uses it, `[0x12]` = mode, `[0x13]` = colour index (0 red, 1 green, 2 blue, 3 yellow, 4 magenta, 5 cyan, 6 white, 7 random), `[0x14]` = brightness, `[0x15]` = speed. The owner's block holds 2, 0, 2, 1 there. The official app never writes these bytes for the F75, so Peripheral Studio does not either (the bar keeps being controlled by its Fn combination). Writing them would be an unverified command.

### Per-key and live frames

- `FUN_0048dbc0` writes the per-key table (`0x06`) only while Self-define is selected, then the block.
- `FUN_0047f250` (music mode) sends full live frames: `0x08`, sub 0, 0x17A = 378 bytes of interleaved RGB. There is no separate "volatile effect" command: firmware effects are always stored by the block write.
- The app streams frames **continuously** (about every 46.5–47 ms), including frames identical to the previous one. Community reports (cloudglides, Keylux) agree that the firmware shows live frames only while they keep arriving and otherwise falls back to the stored effect, which in Self-define mode is the stored per-key table.

### Why effects went black in the first Stage 3 build

Peripheral Studio skipped duplicate live frames and only re-sent a frame every 2 s. A still or slow Studio scene therefore stopped the frame flow; the keyboard fell back to its stored per-key table, which on this board is mostly black (9 orange keys). The output now repeats the latest frame continuously at the official app's cadence (`LIVE_REPEATS_UNCHANGED`), and a failed write keeps the keyboard's previous lighting instead of sending black.

### Wired commands used by OemDrv

`0x03` keymap, `0x04` lighting block, `0x05` macros, `0x06` per-key, `0x08` live frame, `0x0A` palette, `0x0B`, `0x0D`, `0x11` factory reset (never sent by Peripheral Studio). Reads are the same codes with bit 7 set.

### Open questions for the hardware test

1. Speed direction: is speed 0 the slowest or the fastest? The UI assumes 0 = slow.
2. Brightness 0: dim or dark?
3. Keylux states that byte 59 must be `0x47` for per-key streaming. On this board it already is; OemDrv has no such special case. Verify by streaming with the stored block unchanged.
4. Effect 12 (Reaction) shows nothing until a key is pressed; confirm it is not reported as "black".
