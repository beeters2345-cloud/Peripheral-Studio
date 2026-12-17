# Razer HID protocol: mice and mouse mats (facts from OpenRazer and OpenRGB)

This file records protocol facts only. No GPL code was copied. The per-device data is in
`razer-openrazer-facts.json`: 141 PIDs (129 mice and receivers, 8 mouse mats, 4 docks or bungees).

Sources (master branches, read 2026-12-16):
- OpenRazer: `driver/razercommon.{h,c}`, `driver/razerchromacommon.c`, `driver/razermouse_driver.{c,h}`, `driver/razeraccessory_driver.{c,h}`, `daemon/openrazer_daemon/hardware/{mouse,mouse_mat,accessory,device_base}.py`.
  - The mouse mats now live in the accessory driver; `razermousemat_driver.*` no longer exist.
- OpenRGB: `Controllers/RazerController/RazerDevices.{cpp,h}`, `RazerControllerDetect.cpp`, `RazerController/RazerController.{cpp,h}`, `RazerController/RGBController_Razer.cpp`.

## 1. Transport

- **Transfer type.** HID feature reports on report ID 0.
- **OpenRazer (Linux).** Uses raw control transfers:
  - SET_REPORT: bmRequestType 0x21, bRequest 0x09, wValue 0x0300, wIndex = interface.
  - GET_REPORT: bmRequestType 0xA1, bRequest 0x01, wValue 0x0300, same wIndex.
  - wIndex is 0 for most devices. It is 0x03 for Naga X, Basilisk V3, Basilisk V3 35K, Viper V4 Pro and Mouse Dock V2 Pro.
- **OpenRGB (hidapi).** Prepends a report-ID byte 0x00, so it sends 91 bytes.
  - It opens a specific HID collection, usually interface 0, usage page 0x01, usage 0x02.
  - Some newer devices use interface 3, usage page 0x0C, usage 0x01. This applies to Basilisk V3, V3 35K, V4 Pro and Mouse Dock V2 Pro.
  - Naga Pro V3 uses usage page 0x01, usage 0x03.
  - The JSON field is `openrgb.detect`.
- **Mouse mats.** OpenRazer binds only interface 0 for Firefly V2, Firefly V2 Pro, Strider, Mouse Dock Pro, Dock V2 Pro and Bungee V3.

## 2. The 90-byte report

| Offset | Field | Notes |
|---|---|---|
| 0 | status | Host sends 0x00. Replies: 0x01 busy, 0x02 success, 0x03 failure, 0x04 timeout, 0x05 not supported. |
| 1 | transaction_id | Bitfield: device:3, id:5. Values in use: 0x1F, 0x3F, 0xFF, 0x80, 0x08. |
| 2-3 | remaining_packets | Big-endian. Always 0 here. |
| 4 | protocol_type | 0x00 |
| 5 | data_size | Number of argument bytes used. Maximum 80. |
| 6 | command_class | |
| 7 | command_id | Bit 7 set means get (device to host). For example 0x84 is get, 0x04 is set. |
| 8-87 | arguments[80] | |
| 88 | crc | XOR of bytes 2..87 |
| 89 | reserved | 0x00 |

### Reply handling

**OpenRazer:**
1. Sends SET_REPORT, sleeps for the device's wait time, then sends GET_REPORT.
2. Checks that remaining_packets, class and id match the request.
3. Treats status 0x02 as success. Status 0x01 (busy) is also accepted as success.
4. Retries up to 5 times with a 10 ms sleep between tries.

OpenRazer wait times (`razer_get_report`):

| Wait | Devices |
|---|---|
| 600 us (default) | Most devices |
| 31 ms (`RAZER_NEW_MOUSE_RECEIVER_WAIT_US`) | Naga Pro wireless, Cobra Pro, Basilisk V3 Pro, DA V3 Pro, Naga V2 Pro, and others |
| 59.9 ms (`RAZER_VIPER_MOUSE_RECEIVER_WAIT_US`) | Viper Ultimate, DA V2 Pro, HyperPolling dongle, Viper V3 Pro wireless, and others |
| 400 ms | Atheris and Orochi V2 receivers |

For the mouse mats, OpenRazer waits 600 us. The Mouse Dock and Thunderbolt 4 Dock wait 31 ms.

**OpenRGB:**
- A query makes 3 send attempts. Each attempt reads up to 25 times, 2 ms apart.
- A reply is accepted when its transaction ID, class and ID all match and its status is not new (0x00) and not busy (0x01).
- When sending through a receiver (Mouse Dock Pro), it polls for up to 50 reads, 2 ms apart, before the next command.
- It sleeps 1 ms between rows of a custom frame.

### How OpenRazer chooses the transaction ID

The transaction ID is hard-coded per PID inside each `razer_attr_*` switch statement. A few devices mix values.

| ID | Device families |
|---|---|
| 0xFF | Pre-2017 devices. Examples: Naga Hex/2014, Abyssus, DeathAdder Chroma/Essential, Viper, Viper Mini, Viper Ultimate, Cobra (non-Pro), Basilisk X HyperSpeed. |
| 0x3F | Roughly 2016 to 2019 devices. Examples: Lancehead, Mamba Wireless 2018, Basilisk, DeathAdder Elite/V2/V2 Pro/V2 Mini, Naga Chroma/Hex V2. Also all mouse mats in OpenRazer. |
| 0x1F | 2019 and later. Examples: Naga Pro/X/Left-Handed/V2 Pro, Basilisk Ultimate/V2/V3/V3 Pro, Cobra Pro, DeathAdder V3 family, Viper V2/V3/V4, Mamba Elite, Pro Click, Orochi V2. |
| 0x80 | Mamba Chroma Wireless (0x0045), standard custom effect. |

Per-function overrides exist. For example:
- Naga Pro `matrix_effect_none` uses 0xFF.
- Cobra Pro `charge_low_threshold` uses 0xFF.
- Firefly V2 serial and device_mode use 0xFF.

`openrazer.transaction_id_by_function` in the JSON lists each override.

OpenRGB stores one transaction ID per device in its device table. Where it differs from OpenRazer, the JSON records both in `transaction_id_conflict`. Examples:
- Firefly V2 Pro: OpenRazer 0x3F, OpenRGB 0x1F.
- DeathAdder V2: OpenRazer 0x3F, OpenRGB 0x1F.
- Basilisk V2: OpenRazer 0x1F, OpenRGB 0x3F.

## 3. Lighting commands

**Storage byte.** `NOSTORE` = 0x00, `VARSTORE` = 0x01. OpenRazer uses VARSTORE for effects. OpenRGB uses NOSTORE (`RAZER_STORAGE_NO_SAVE`).

**LED IDs (`razercommon.h`):**

| ID | LED | ID | LED |
|---|---|---|---|
| 0x00 | ZERO (whole device) | 0x0F | docked |
| 0x01 | scroll wheel | 0x10 | right side |
| 0x03 | battery | 0x11 | left side |
| 0x04 | logo | 0x1A..0x1F | ARGB channels 1-6 |
| 0x05 | backlight (Naga: thumb grid) | 0x20 | charging |
| 0x07 | macro | 0x21 | fast charging |
| 0x08 | game | 0x22 | fully charged |
| 0x0C / 0x0D / 0x0E | red / green / blue profile | | |

OpenRGB defines the same IDs up to 0x1F.

### Extended matrix (class 0x0F)

**Set effect: 0x0F/0x02.** Arguments are `[storage, led_id, effect, a3, a4, a5, colours...]`. OpenRGB describes a3 as flags or direction, a4 as speed or rate, and a5 as colour count.

| Effect | ID | data_size | Arguments after storage, led, effect |
|---|---|---|---|
| none | 0x00 | 0x06 | all 0 |
| static | 0x01 | 0x09 | a5 = 0x01, then R G B |
| breathing | 0x02 | 0x06 / 0x09 / 0x0C | random: zeros. One colour: a3 = 1, a5 = 1, RGB. Two colours: a3 = 2, a5 = 2, RGB, RGB. |
| spectrum | 0x03 | 0x06 | zeros |
| wave | 0x04 | 0x06 | a3 = direction (0/1 on some devices, 1/2 on others), a4 = speed 0x28 (lower is faster) |
| reactive | 0x05 | 0x09 | a4 = speed 1..4, a5 = 1, RGB |
| ripple | 0x06 | | OpenRGB only |
| starlight | 0x07 | 0x06 / 0x09 / 0x0C | a4 = speed 1..3, a5 = colour count, colours |
| custom frame | 0x08 | 0x0C | storage 0 and led 0 (`00 00 08`, rest 0) |
| fire | 0x09 | | OpenRGB only |
| wheel | 0x0A | | OpenRazer, keyboards |

The effect IDs in the brief are confirmed. None 0 and starlight 7 are correct, and the full list also includes ripple 6, fire 9 and wheel 0x0A.

**Custom frame row: 0x0F/0x03.**
- Arguments: `[0x00, 0x00, row, start_col, stop_col, RGB × (stop-start+1)]`. Columns are inclusive.
- data_size:
  - OpenRazer usually uses a fixed 0x47.
  - OpenRazer uses `5 + 3*n` for Naga X, Naga Left-Handed, Naga Pro, Naga V2 Pro and Mamba Elite (the `set_custom_frame2(..., 0)` call).
  - OpenRGB always uses `5 + 3*n`.
- For mice, OpenRazer requires row 0.
- After sending the rows, switch to effect 0x08 with 0x0F/0x02.

**Brightness.**
- Set 0x0F/0x04, data_size 3: `[storage, led_id, 0..255]`.
- Get 0x0F/0x84: same arguments; the value is returned in argument 2.
- OpenRGB caps the DeathAdder Essential V2 at 100.

**Region and effect discovery (OpenRGB only).**
- 0x0F/0x80, data_size 0x50, returns 5-byte records. Each record starts with a region (LED) ID; a record of 0x00 ends the list.
- 0x0F/0x81 with arg0 = region returns the effect IDs that region supports, in args 1..data_size.

### Standard matrix (class 0x03)

**Effect: 0x03/0x0A.** arg0 is the effect.

| Effect | ID | Arguments |
|---|---|---|
| off | 0x00 | |
| wave | 0x01 | arg1 = direction 1/2 |
| reactive | 0x02 | speed 1-4, RGB |
| breathing | 0x03 | type 1/2/3 + colours (data_size 8) |
| spectrum | 0x04 | |
| custom | 0x05 | arg1 = storage/frame ID |
| static | 0x06 | RGB (data_size 4) |
| starlight | 0x19 | |

**Custom frame: 0x03/0x0B.**
- Arguments: `[0xFF frame id, row, start, stop, RGB...]`.
- data_size is 0x46 in OpenRazer and `4 + 3*n` in OpenRGB.
- Users: Naga Hex V2 (tid 0x3F) and keyboards.

**One-row frame: 0x03/0x0C.**
- data_size 0x32, arguments `[start, stop, RGB...]`.
- Users: Mamba Chroma 2015 wired/wireless, Mamba TE, Diamondback Chroma, Firefly (original). OpenRGB calls this `LINEAR`.
- Activate it with 0x03/0x0A effect 0x05.

**Brightness.** Set 0x03/0x03, get 0x03/0x83, arguments `[storage, led_id, value]`.

**Per-LED (old devices):**

| Command | Purpose | Arguments |
|---|---|---|
| 0x03/0x00 | LED state | `[storage, led, on]` |
| 0x03/0x01 | LED RGB | `[storage, led, R, G, B]` |
| 0x03/0x02 | LED effect | `[storage, led, effect 0..5]` |

The classic per-LED effects are static 0, blinking 1, breathing 2 and spectrum 4. OpenRGB's "custom" devices use these per-LED commands: DeathAdder Chroma, Naga Epic Chroma and Mamba 2012.

**Mouse extended effect: 0x03/0x0D (older OpenRazer builder).**
- Arguments: `[storage, led, effect, ...]`.
- Effect IDs follow the standard matrix: none 0, reactive 2, breathing 3, spectrum 4, static 6.
- OpenRazer uses it for Naga Pro whole-device spectrum and reactive, with BACKLIGHT_LED.

### Naga Trinity / Naga Pro static trick

OpenRazer sets "static" by first sending 0x0F/0x02 `00 00 08` (custom mode), then a 3-LED frame through 0x0F/0x03:
- data_size 0x0E
- arguments `00 00 00 00 02 RGB RGB RGB`

## 4. Other commands

| Function | Set | Get | Layout |
|---|---|---|---|
| Firmware | | 0x00/0x81, data_size 2 | Reply args 0 = major, 1 = minor |
| Serial | | 0x00/0x82, data_size 0x16 | 22 ASCII bytes |
| Device mode | 0x00/0x04, data_size 2 | 0x00/0x84 | `[mode, 0]`: 0x00 normal/hardware, 0x03 driver/software. OpenRazer blocks 0x02 (factory). |
| Poll rate | 0x00/0x05, data_size 1 | 0x00/0x85 | 0x01 = 1000 Hz, 0x02 = 500 Hz, 0x08 = 125 Hz |
| HyperPolling poll rate | 0x00/0x40, data_size 2 | 0x00/0xC0, data_size 1 | Set `[arg0, code]`, get reply code in args[1]. Codes: 0x01 = 8000, 0x02 = 4000, 0x04 = 2000, 0x08 = 1000, 0x10 = 500, 0x20 = 250, 0x40 = 125. |
| DPI | 0x04/0x05, data_size 7 | 0x04/0x85, data_size 7 | `[storage, X hi, X lo, Y hi, Y lo, 0, 0]` big-endian. OpenRazer clamps to 100..50000. |
| DPI (1-byte, old) | 0x04/0x01 | 0x04/0x81 | One byte per axis. Naga Hex and similar devices. |
| DPI stages | 0x04/0x06, data_size 0x26 | 0x04/0x86, data_size 0x26 with arg0 = VARSTORE | `[storage, active (1-based), count, then 7 bytes per stage]` (see below). OpenRazer allows at most 5 stages. |
| Battery | | 0x07/0x80, data_size 2 | args[1] = 0..255. The daemon scales it to a percentage. |
| Charging | | 0x07/0x84, data_size 2 | args[1] = 0 or 1 |
| Idle time | 0x07/0x03, data_size 2 | 0x07/0x83 | Big-endian seconds, clamped to 60..900 |
| Low-battery threshold | 0x07/0x01, data_size 1 | 0x07/0x81 | 0x0C..0x3F. 0x0C ≈ 5 %, 0x26 ≈ 15 %, 0x3F ≈ 25 %. |
| Receiver pairing slots (OpenRGB) | | 0x00/0xBF, data_size 0x50 | arg0 = slot count; then per slot: status (1 = connected) and a big-endian PID (0xFFFF = empty) |

**Poll-rate details.**
- 0x00/0x05 with an unknown rate defaults to 500 Hz.
- For HyperPolling set, OpenRazer sends the request with arg0 = 0x00 and again with 0x01. It does this for the Viper 8K, the HyperPolling dongle, DA V3 Pro alt-wireless, Viper Mini SE, DA V3, Viper V3 Pro wireless, DA V4 Pro and Viper V4 Pro.

**DPI details.**
- OpenRazer's builder always writes VARSTORE in arg0, whatever storage is requested.
- OpenRazer reads DPI with NOSTORE for most devices.

**DPI stage layout.** Each stage is 7 bytes: `[stage index, X hi, X lo, Y hi, Y lo, 0, 0]`.
- On write, OpenRazer numbers stages from 0.
- On read, the reply shows stages numbered from 1, starting at args[3]; OpenRazer copies the 4 DPI bytes starting at args[4].

**Daemon defaults.** When a device sets no `POLL_RATES`, the daemon advertises [125, 500, 1000] (`device_base.py`).

## 5. Priority devices

### Naga Pro: 0x008F (wired), 0x0090 (receiver)

| | OpenRazer | OpenRGB |
|---|---|---|
| Matrix type | Extended | Extended |
| Transaction ID | 0x1F | 0x1F |
| LED ID | | 0x05 (backlight) |
| Matrix | 1×3 | 1×3 |
| Column order | Not stated | Scroll Wheel, Logo, Numpad (from the zone list) |
| Detect | | Interface 0, usage page 0x01, usage 0x02 |

- **Custom frame.** 0x0F/0x03 with data_size `5 + 3*n`, then 0x0F/0x02 effect 0x08.
- **Per-zone LEDs.** OpenRazer exposes logo (0x04) and scroll (0x01) through 0x0F/0x02 and 0x0F/0x04.
- **Whole-device commands.**
  - Brightness uses ZERO_LED.
  - Spectrum and reactive use 0x03/0x0D with BACKLIGHT_LED.
  - "None" uses 0x03/0x0A with tid 0xFF.
- **Other features.** DPI max 20000 and DPI stages. Polling 125/500/1000 via 0x00/0x05. Battery, charging, idle and low-battery are all exposed on both PIDs.
- **Waits.** 31 ms on 0x0090, 600 us on 0x008F.

### Cobra Pro: 0x00AF (wired), 0x00B0 (receiver)

**OpenRazer** has no custom frame for this mouse:
- It offers whole-device (ZERO_LED) static, wave, spectrum and none through 0x0F/0x02, with brightness through 0x0F/0x04.
- It offers per-zone logo (0x04) and scroll (0x01) static, wave, spectrum and none.
- It supports DPI (max 30000) and DPI stages, and 0x00/0x05 polling (the daemon advertises the default [125, 500, 1000]).
- It supports battery, charging, idle and low-battery. Low-battery uses tid 0xFF; every other command uses 0x1F.
- It waits 31 ms on both PIDs.

**OpenRGB** uses an extended matrix, tid 0x1F, LED ID 0x00, 1 row × 11 columns, detected on interface 0, usage page 0x01, usage 0x02. The 11 LEDs map to frame columns like this:

| Column | Zone | Type |
|---|---|---|
| 0 | Logo | single |
| 1 | Scroll Wheel | single |
| 2..10 | Underglow | linear, 9 LEDs |

Two caveats:
- OpenRGB's comment block says "Underglow 11 LED", but the zone structure declares 1×9. The total width of 11 is consistent with 1 + 1 + 9.
- How the underglow LEDs map to physical positions, and in which direction they run, is not stated in either source.

### Firefly V2: 0x0C04 (wired)

| | OpenRazer (accessory driver) | OpenRGB |
|---|---|---|
| Matrix type | Extended | Extended |
| Transaction ID | 0x3F | 0x3F |
| LED ID | 0x00 | 0x00 |
| Matrix | 1×19 | 1×19, one linear zone "LED Strip" |
| Custom frame | 0x0F/0x03, fixed data_size 0x47 | 0x0F/0x03 |

- Effects: static, wave, spectrum, reactive, breathing, none and custom.
- Serial and device_mode use tid 0xFF.
- OpenRazer binds only interface 0. It does not read brightness from the device; it keeps the last value written.
- **LED 0 position and direction are not stated in any source checked.** That covers the OpenRazer driver, daemon and `scripts/driver/firefly_v2/test.py` (which only tests LEDs 0x00 and 0x12 as "first and last"), OpenRGB, and Polychromatic `openrazer.json`. Find the order with a hardware test: light one column at a time.

### Firefly V2 Pro: 0x0C08 (wired)

| | OpenRazer | OpenRGB |
|---|---|---|
| Matrix type | Extended | Extended |
| Transaction ID | **0x3F** | **0x1F** (sources disagree) |
| Matrix | 1×17 | 1×17, one linear zone "LED Strip" |

- OpenRazer's probe expects interface protocol MOUSE.
- From the OpenRazer PR #2357 discussion: Razer markets 15 zones. A contributor found 17 individually addressable LEDs, with the large top-left and top-right corner zones each made of 2 LEDs. The starting LED and direction are still not stated.

## 6. Uncertain or conflicting facts

- Connection type and `paired_with` were assigned by hand from product names in the sources.
- Bluetooth PIDs (0x0095, 0x00AC, 0x00D8) are listed under VID 0x1532. Bluetooth HID devices may actually enumerate with VID 0x068E.
- Matrix size conflicts between the OpenRazer daemon and OpenRGB:

| Device | OpenRazer daemon | OpenRGB |
|---|---|---|
| Mamba Wireless 2018 | 1×16 | 1×2 |
| DeathAdder V2 | 1×1 | 1×2 |
| Naga V2 Pro | 1×3 | 1×2 |
| Basilisk V3 35K | 1×13 | 1×11 |
| Basilisk V3 Pro 35K Phantom Green | 1×12 | 1×13 |
| Firefly Hyperflux | 1×17 | 1×14 |
| Mouse Dock Pro | 1×8 | 1×9 |

- Some mice appear only in OpenRGB: Naga Classic 0x0093, Mamba Hyperflux 0x0069, Basilisk V3 Pro Bluetooth, Basilisk V4 Pro, Naga Pro V3, and Basilisk V3 Pro 35K Phantom Green Bluetooth.
- Many newer mice appear only in OpenRazer and have no RGB lighting, for example the DA V3 Pro and Viper V3 Pro.
