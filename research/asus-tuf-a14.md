# ASUS TUF Gaming A14 (FA401) keyboard backlight: findings

Status: research complete; implementation built and tested with a simulated ACPI interface only. Nothing has been sent to the real laptop.

## Target machine

- The registry (`HKLM\HARDWARE\DESCRIPTION\System\BIOS`, read-only) reports:
  - SystemProductName "ASUS TUF Gaming A14 FA401WV_FA401WV";
  - BaseBoardProduct "FA401WV";
  - BIOS version "FA401WV.322".
- The keyboard backlight is a single white zone with four levels: Off, Low, Medium, High. It is changed with the Fn brightness keys.
- There is no per-key or colour lighting on this model. Peripheral Studio must not simulate levels in between, and it does not: every effect is rounded to one of the four levels.

## Interface used

The ASUS ATK ACPI driver, as used by the Linux `asus-wmi` driver and by G-Helper. Only facts are reproduced here: both projects are GPL, so no code was copied.

- Device: `\\.\ATKACPI`, opened with `CreateFileW`.
- Call: `DeviceIoControl` with control code `0x0022240C`.
  - Input buffer: `[method u32 LE][argument length u32 LE][arguments]`.
  - Output: 16 bytes; the first u32 is the result.
- Methods used:
  - `DSTS` (`0x53545344`), get device status.
  - `DEVS` (`0x53564544`), set a device. A reply of 1 means accepted.
- Device id `0x00050021` is the keyboard backlight:
  - DSTS bit `0x00010000` means present.
  - The level is `value & 0x7F` (0–3).
  - DEVS writes `0x80 | level`.
- G-Helper additionally sends a HID feature report (`5A BA C5 C4 level`) to the ASUS keyboard device. Peripheral Studio does not use that path.

## Detection (`crates/adapters/asus-tuf-a14`)

- **Model gate.** The manufacturer must contain "ASUS" and a word of the product name must start with "FA401W". The device is never listed on other computers.
- **Permission gate.** Until the owner allows the hardware test (Settings → Hardware tests), the device is listed with identity "IDs only" and nothing is opened or sent.
- **Identity check.** After permission, the check is read-only: DSTS presence, and a level below 4. If either fails, the identity is "Mismatch" and nothing is written.
- **Vendor software.** While Armoury Crate (`armourycrate.exe`) or G-Helper (`ghelper.exe`) runs, the device is "Deferred". It is shown as a conflict, and nothing is sent.

## Safety rules in the adapter

- Allow-list: device `0x00050021` (level) and `0x0010005A` (lighting mode, written only by `acpi::set_mode`), and only DSTS and DEVS. Any other device id is refused before the driver is called.
- Writes happen only when the level changes, and at most every 100 ms. Measured: a DEVS takes about 1 ms, a DSTS 0.3 ms, and every level read back correctly with writes 50 ms apart. Each level write is read back; a mismatch is reported as an error.
- The quantiser has hysteresis (±0.06), so a value near a boundary does not flicker between two levels.
- **Fn keys are preserved.** When the lighting is steady, the level is read back every 2 s. If it differs from the last write, the Fn keys changed it: Peripheral Studio adopts that level and stops writing until the lighting changes.
- If Peripheral Studio switched the light off itself (idle, display off or battery rule), it restores the level it found when it stops.
- Nothing is persistent. Each write is the same volatile level change the Fn keys make; no firmware or NVRAM setting is touched.

## Firmware lighting modes (verified 2026-12-12)

Sources: G-Helper `AsusACPI.TUFKeyboardRGB` and `Aura.cs`, Linux `asus-wmi.c` `kbd_rgb_mode_store` (facts only).

- Device `0x00100056` (`TUF_KB` / `TUF_RGB_MODE`) answers "Incorrect function" here. `0x0010005A` (`TUF_KB2` / `TUF_RGB_MODE2`) reports the presence bit (`0x00010000`); Linux uses MODE2 exactly in this case.
- DEVS arguments: device id, then `[cmd, mode, R, G, B, speed]`. `cmd` `0xB3` = set, `0xB4` = save to BIOS (Linux comment). **Peripheral Studio sends only `0xB3`.**
- Modes: 0 static, 1 breathe, 10 strobe (G-Helper offers only these three for white keyboards). Speeds: `0xE1` slow, `0xEB` normal, `0xF5` fast. The level stays with `0x00050021`.
- Observed by the owner: Breathe at Normal looks stepped; at Slow it is smooth, and G-Helper's breathing looks the same. Reply to the DEVS: 1 (OK).
- The app uses firmware Breathe (Slow below 80 % speed) for a single visible Breathing layer outside the desk, and sets Static once before streaming levels for every other effect.

## Answered on the laptop (2026-12-12)

- DSTS reports presence and the level (`0x0005000N`). Fn-key changes are visible through DSTS.
- DEVS writes are honoured with G-Helper and the ASUS services running, so those are notices, not conflicts. G-Helper can also change the level (once it was reset to 0 by something external); Peripheral Studio keeps a level it sets, like an Fn-key change.
- There is no `0B05:5A` HID device on this laptop (only `0B05:19B6` HIDI2C), so G-Helper's HID brightness report does not apply; ACPI is the only path.
- All keys, hotkeys included, are backlit; the power button is not.

## Still open

- Does the firmware's own backlight timeout interact with ours?
- Which device path does the internal keyboard use for raw input? The app treats ASUS USB keyboards (VID 0B05) and ACPI PS/2 keyboards as "the laptop keyboard" for key-press effects.
