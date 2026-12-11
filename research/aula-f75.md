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
| Lighting + device-settings block (128 B, ends `5A A5`) | `0x04` | `0x84` (len 0x80) | **read verified here**. Write reported on hardware (Lumen75), applies at once |
| Key matrix, sub = layer 0..3 (4 B per key, 512 B per layer) | `0x03` | `0x83` (len 0x200) | **read verified here for layers 0-1**. Layers 2-3 not read over the cable yet. Write: decompiled only |
| Palette table (7 colours per effect) | `0x0A` | `0x8A` (len 0x200) | **read verified here**. Write disputed: palette (trenbolone/FaizAsta) vs. "solid colour" (Keylux) |
| Per-key colour table (378 B planar R/G/B, 126 LEDs) | `0x06` | `0x86` (len 0x17A) | **read verified here** (returned a real custom table). Write: Keylux reports it persists but "repeated writes blank the board", so it's never for animation. Lumen75: not found |
| Macro buffer | `0x05` | — | decompiled only |
| Real-time frame (122 LEDs × RGB at matrix index, header `06 08 00 00 01 00 7A 01`) | `0x08` | — | reported on hardware, about 20 fps. **Keyboard falls back after about 2 s without frames** |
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
| 9 | 1 = per-key "self-define" mode selected (unverified) |
| 10 | Hardware effect id |
| 15 | Win-key lock |
| 18 | Side light bar mode: 0 off, 1 fill, 2 breathing, 3 static |
| 24 (0x18) | Sleep timer, 30 s units (KB.ini `SleepHW` 2..40 = 60..1200 s). 0 = never. Wireless only |
| 26 | Knob mode: 0 media, 1 lighting |
| 27 | OS mode: 0 Windows, 1 Android, 2 Mac |
| 58 + 2·(id−1) | Per-effect brightness 0..9 |
| 59 + 2·(id−1) | Per-effect `(speed 0..4) << 4 | colour 0..7` (0..6 palette slot, 7 = multicolour/random) |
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

**Firmware effect numbering is disputed.** trenbolone maps app index → firmware id 1:1 (self-define = 21). Lumen75 tried ids 1-34 on hardware and reports a different set (for example 6 = wave, 15 = rainbow wheel, 32 = per-key). This must be **verified on this keyboard** with read-back before any effect picker ships. Verified so far: **id 11 = flowing "stream" effect** (owner observation, 2026-12-11). Range: brightness 0..9 (app `Light=0..9`), speed 0..4.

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
