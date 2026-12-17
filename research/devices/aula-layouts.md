# AULA F75 and F75 Max physical layouts

Researched 2026-12-16. Units: 1u = one key pitch (19.05 mm nominal). Positions are measured from the left edge of the key area (the left edge of `` ` ``/Esc). Row 0 is the function row.

## Sources

| Id | Source | Used for |
|---|---|---|
| M75 | Official EPOMAKER x AULA F75 quick start guide (PDF, page 1 line drawing and page 3 spec table): https://epomaker.com/cdn/shop/files/AULA_F75_Manual_56297d8c-b7f5-4fdf-aa17-c3e997b92a85.pdf | F75 layout, dimensions |
| MMAX | Official EPOMAKER x AULA F75 MAX quick start guide (image-only PDF, 28 pages), mirrored in the MIT repo VitalyArt/Aula-F75-Max-Driver as `site/aula-f75-max-manual.pdf` | F75 Max layout, dimensions, screen size, indicators |
| EPMAX | https://epomaker.com/products/epomaker-x-aula-f75-max | F75 Max specs |
| T4G-MAX | https://tech4gamers.com/aula-f75-max-review/ (review with photos) | screen position, Caps LED |
| T4G-75 | https://tech4gamers.com/epomaker-x-aula-f75-review/ | F75 knob, Caps LED |
| VA | https://github.com/VitalyArt/Aula-F75-Max-Driver (MIT): `Sources/AulaCore/KeyboardLayout.swift`, `docs/DEVELOPMENT.md`, `docs/android-ui-validation.md` | F75 Max IDs, interfaces, screen resolution, a second layout reading |
| F75CTL | https://github.com/BrionGahl/f75ctl (MIT): `crates/aula-proto/src/lib.rs` | F75 Max IDs, screen protocol |
| ORGB | OpenRGB MR !3062, `SinowealthKeyboard10cDevices.cpp` (GPL, facts only) | F75 LED matrix order |
| PS | This project: `crates/adapters/aula-f75/src/layout.rs`, `research/aula-f75.md` (KB.ini + official app view) | F75 matrix indices, existing geometry |

Measurements from the manual drawings were taken on a 300 dpi render of each page-1 drawing. The scale was set from the number row, which spans exactly 16u in both drawings (F75: 83.5 px/u; F75 Max: 96.75 px/u). Expect about ±0.05u on positions and ±0.1u on the bottom-row modifier widths, where the drawings are slightly inconsistent.

## Dimensions

| | F75 | F75 Max |
|---|---|---|
| Case L × W × H | 323 × 143 × 43 mm (M75); 322.7 × 143.2 × 43.1 mm ±1 (Epomaker page) | 327.69 × 143.17 × 43.26 mm ±0.5 (MMAX p.3); 32.8 × 14.3 × 4.4 cm (EPMAX) |
| Front height | not stated | 20 mm (EPMAX) |
| Weight | 1.02 kg (M75) | 960 g net (MMAX) |
| Key area | 16u × 6.25u (about 304.8 × 119 mm) | 16u × 6.25u |
| Side border (derived) | about 9 mm each side | about 11.5 mm each side |

The F75 Max case is about 5 mm longer than the F75 case. The key block is the same size.

## Rows 1 to 5 (identical on both boards)

Both drawings agree key for key on rows 1 to 4. Their widths and the right-hand column match the F75 geometry already in PS.

| Row | Keys (width in u) | Ends at |
|---|---|---|
| 1 | `` ` `` 1, 1…0, -, = (13 × 1u), Backspace 2u, **Delete** 1u | 16 |
| 2 | Tab 1.5, Q…] (12 × 1u), \ 1.5, **PgUp** 1u | 16 |
| 3 | Caps Lock 1.75, A…' (11 × 1u), Enter 2.25, **PgDn** 1u | 16 |
| 4 | LShift 2.25, Z…/ (10 × 1u), RShift 1.75, **↑** 1u (x = 14), **End** 1u (x = 15) | 16 |
| 5 | LCtrl 1.25, Win 1.25, LAlt 1.25, Space 6.25 (3.75 to 10.0), Fn ≈1.25 (10.0 to 11.2), RCtrl ≈1.25 (11.25 to 12.45), blocker gap ≈0.5u (a case notch rises between RCtrl and ←), ← (13), ↓ (14), → (15) | 16 |

- Right column, top to bottom: Delete, PgUp, PgDn, End. This holds for **both** boards (M75, MMAX drawings; T4G-75 lists "Page Up, Page Down, Delete, and End").
- The arrows are not dropped below the bottom row. In both drawings ←↓→ sit on the same baseline as Ctrl/Win/Alt, and ↑ sits in row 4 at x = 14. The "blocker" is the case notch in the 0.5u gap after RCtrl (T4G-MAX: arrows and nav keys "separated by a blocker").
- Bottom-right modifiers are **Fn + Ctrl** on both boards, with no right Alt (M75 and MMAX drawings both print `Fn` and `Ctrl`). VA's `KeyboardLayout.swift` labels them "Alt, Fn", draws them 1u each and lowers the arrows by 0.12u. The official drawing contradicts all three, so do not copy VA's bottom row.
- In the drawings Fn measures about 1.15 to 1.2u and RCtrl about 1.25u. PS currently models them as a 0.25u gap, Fn 1u and RCtrl 1.25u, which covers the same span (10.0 to 12.5). The drawing is closer to Fn 1.25u with no gap, but the visual difference is under 0.25u.
- LED/matrix order (F75, PS and ORGB agree): `led = column*6 + row`, with Esc 0, F1 12 … F12 78, Delete 85, PgUp 86, PgDn 87, ↑ 82, End 88, ← 77, ↓ 83, → 89, Fn 53, RCtrl 59, Space 35. This applies **only to the F75**. The F75 Max uses a different protocol (see below), so its per-key index order is not known from these sources.

## Row 0 (function row): this is where the boards differ

### F75 (M75 drawing)

| Element | x start (u) | Width (u) | Notes |
|---|---|---|---|
| Esc | 0.00 | 1.0 | |
| Narrow vertical element | ≈1.42 | ≈0.13 (≈0.9u tall) | drawn between Esc and F1. Probably the indicator or light bar, but **unconfirmed**: no text source names it |
| F1–F4 | 1.92 | 4 × 1u | gap after Esc ≈0.9u |
| F5–F8 | 6.25 | 4 × 1u | gap ≈0.33u |
| F9–F12 | 10.57 | 4 × 1u | gap ≈0.32u; F12 ends at 14.57 |
| Knob | ≈14.86 to 16.0 | outer ring ≈1.15u (≈22 mm), centre ≈x 15.44, in the row-0 band | above the Delete column. Silver-coated, with a white indentation above it (T4G-75). Press mutes or unmutes; hold switches Game/Office mode |

This matches PS `layout.rs`: F1 gap 0.9, group gaps 0.35, knob at x 15.

### F75 Max (MMAX drawing)

| Element | x start (u) | Width (u) | Notes |
|---|---|---|---|
| Esc | 0.00 | 1.05 | |
| F1–F4 | 1.18 | 4 × ≈1u (block 4.06u) | **no wide Esc gap and no vertical element** |
| F5–F8 | 5.35 | 4 × 1u | gap ≈0.11u |
| F9–F12 | 9.53 | 4 × 1u | gap ≈0.11u; F12 ends at ≈13.59 |
| TFT screen window | 13.70 to 14.78 | ≈1.08u × ≈1.05u, roughly square, top and bottom aligned with the F-keys | sits above the right part of Backspace. T4G-MAX: "about the size of one key", next to the knob |
| Knob | ≈14.97 to 16.0 | outer ring ≈1.03u (≈19.6 mm), inner cap ≈0.62u, centre ≈x 15.48 | above the Delete column. Metal knob (EPMAX). Controls volume or the screen; Fn+knob press toggles between them (MMAX p.2) |

Screen facts:
- 0.85-inch TFT (MMAX p.3 "Screen: 0.85-inch TFT Screen"; EPMAX).
- 128 × 128 px, upload format RGB565, up to 255 frames with a 256-byte timing header, sent in 4096-byte HID output reports on the wired display interface (VA `docs/DEVELOPMENT.md`; F75CTL `SCREEN_SIZE = 128`). A square panel, so it is drawn upright with no rotation. A 0.85-inch diagonal square is about 15.3 mm a side, inside the ≈20 mm window.
- Shows time, battery, connection and lock status, and custom GIFs (EPMAX). The Caps, Win and Num/Scroll lock states also appear on the screen (T4G-MAX, MMAX p.3).

## Indicators and lights

| | F75 | F75 Max |
|---|---|---|
| Caps Lock LED | small LED on the left case edge beside Caps Lock (T4G-75; drawn as a small slot at the Caps row on the left edge in M75) | same position (T4G-MAX; same slot in the MMAX drawing). Caps key backlight also turns white (MMAX p.3) |
| Win lock | key backlight (Win key flashes or stays white) | Win key stays white when locked (MMAX p.3), also shown on the screen |
| Scroll lock | n/a | "indicator 1 lights up" (MMAX p.3) |
| Battery | Fn+B lights the number row 1–0 green, red when low (M75 p.3) | on the screen (MMAX, EPMAX) |
| Mode/pairing | `` ` `` key blinks green (2.4G), 1/2/3 blink blue (BT) (M75) | same key-blink scheme plus on-screen text (MMAX p.3) |
| Side/light bar | firmware has a light-bar mode byte (PS research, offset 18, Fn-controlled). The only physical candidate is the vertical element between Esc and F1. Unconfirmed | none mentioned in any source; that element is absent from the drawing |
| Backlight | per-key RGB. North-facing LEDs, south-facing on side-printed variants (AULA page) | per-key RGB, south-facing (EPMAX, MMAX) |

Both boards have the mode switch (BT / wired / 2.4G) and the USB-C port on the top edge, left of centre, and a dongle slot (M75/MMAX drawings show the switch and port outline on the top edge; T4G-MAX: magnetic dongle slot on the left side).

## Summary: F75 vs F75 Max layout

- **Same:** 80 keys. Rows 1 to 5 are identical, including the Delete / PgUp / PgDn / End right column, ↑ at x 14 with End beside it, the Fn + Ctrl bottom-right modifiers, and the 0.5u notch before the ←↓→ cluster. The knob sits above the Delete column on both.
- **Different (row 0 only):** the F75 has a wide ≈0.9u gap after Esc, holding a narrow vertical element, and ≈0.33u gaps between F-groups. Its F12 ends at ≈14.57u and the knob is larger (≈1.15u). The F75 Max packs the F-row to the left (gaps ≈0.12u, F12 ends at ≈13.6u) so a ≈1u square 0.85-inch 128×128 TFT window fits at 13.7 to 14.8u. Its knob is ≈1.0u. T4G-MAX's claim that the screen "replaces the F13 key (which was delete)" is not borne out by the drawings: the F75 has no F13 key, and Delete is still in row 1 on both boards.
- **Case:** the F75 Max is about 5 mm longer (327.7 vs 322.7 mm). Weights are not comparable: the F75 figure of 1.02 kg may include the cable and receiver.

## F75 Max: USB IDs and protocol

| Connection | VID:PID | Interfaces | Source |
|---|---|---|---|
| Wired | `0C45:800A` (product "AULA F75Max") | if 3, usage page `0xFF13`: 64-byte feature reports (commands). If 2, usage page `0xFF68`: 4096-byte output, 64-byte input (screen data) | VA docs; F75CTL `VENDOR_ID`/`PRODUCT_ID` |
| 2.4 GHz dongle | `05AC:024F` ("2.4G Dongle", enumerates as an Apple Aluminium Keyboard ANSI, so Linux `hid_apple` treats F1–F12 as media keys) | if 4, usage page `0xFF59`: 64-byte commands. If 3, usage page `0xFF60`: 32-byte raw | VA `docs/android-ui-validation.md`; resko1987/Aula-F75-Max-LinuxConfig (lsusb) |
| Bluetooth | **unknown** (names "AULA F75 Max 1/2/3", MMAX p.3). No source gives IDs; AULA tools report no configuration channel over Bluetooth | — |

**Its protocol does not match the F75's.**
- VID `0x0C45` is SONiX, not the F75's `258A` (SinoWealth) or `3554` (dongle). The F75 Max uses 64-byte reports with `0x04`-prefixed ops (`0x18` begin, `0x13` lighting, `0xF0` apply, `0x02` end, `0x28` clock, `0x72` screen; F75CTL). The F75 uses feature report 6 at 520 bytes, with commands `0x82`/`0x84`/`0x04`/`0x03`/`0x0A`.
- The wired ID, the interface split (`0xFF13` commands plus `0xFF68` 4096-byte display) and the `05AC:024F` dongle are the same as the **AULA F108 Pro**. That board is documented as a SONiX SN32F290 MCU (parsiya/f108-pro, AuRoN89). The AULA S75 Pro and F98 Pro also use `0C45:800A`. So the F75 Max belongs to the SONiX screen-keyboard family, not the BY Tech / SinoWealth F75 family.
- Vendor app: Epomaker ships a separate Windows driver for the F75 Max. T4G-MAX says its UI "looks identical" to the Galaxy70 and Tecware Spectre 75 software, a different app family from BYCOMBO's "AULA F75". No source shows a KB.ini for the F75 Max. Not checked here: the installer was not downloaded.
- Community support: VitalyArt/Aula-F75-Max-Driver (MIT; macOS/Linux/Android; tested on hardware over wired and dongle) and BrionGahl/f75ctl (MIT; wired screen, clock, effects; per-key "protocol unknown" in that tool). Neither OpenRGB nor any F75 project (Keylux, Lumen75, trenbolone, aula-studio) supports it.
- Shared `0C45:800A` across S75 Pro, F108 Pro, F98 Pro and F75 Max means detection must also match the USB product string ("AULA F75Max"), and then the usage page. This mirrors the F75's need for the `0x82` identity check on the shared `258A:010C`.

## F87 and F99 (partial, from community layouts)

These were not measured from photos.
- **F99** (ORGB `aula_f99_layout`): a 6-row full-size matrix. The top row has Esc, F1–F12, then Delete, Home, End, PgUp, PgDn. Rows 1 to 5 carry a numpad (NumLk, /, *, -, 7-9, +, 4-6, 1-3, Enter, 0, .). There is no Insert/Home/PgUp block beside the main keys; ↑ sits after RShift and ←↓→ after RCtrl. LED index `column*6 + row`, highest index 112. Model id `0xA4`. A knob is present.
- **F87 / F87 Pro**: standard 87-key TKL. aula-studio `data/models.json` carries an 87-key geometry (MIT) that could be reused for drawing. It was not checked against photos here.
