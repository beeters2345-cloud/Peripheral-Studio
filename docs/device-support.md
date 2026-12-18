# Device support: how it works and what is still blocked

This page explains how Peripheral Studio decides what it can do with a peripheral, and why some
recognised devices still offer no lighting controls. The per-model table is generated from the
device database: see [hardware-compatibility.md](hardware-compatibility.md).

## How a device gets lighting controls

1. **Detection.** Every connected HID device is matched against the database
   (`crates/ps-devices/devices/*.json`) by USB vendor and product id, and for AULA keyboards that
   share ids, by the model id in the keyboard's read-only identity reply.
2. **Driver.** A database entry names its protocol. Razer entries use one shared driver
   (`crates/adapters/razer-chroma`) parameterised per model: frame type, frame size, transaction
   id and control interface. The AULA F75, Razer Naga Pro and ASUS TUF A14 keyboard have their own
   adapters.
3. **Drawing.** Each entry carries a drawing whose keys and zones name the LED slot they light, so
   selecting a key on screen addresses exactly that LED.
4. **Capabilities.** The lighting page, Chroma Studio, Ambient, audio-reactive effects and colour
   calibration are offered to any device whose driver streams frames. Nothing in the interface is
   tied to a model name.

Live lighting is always volatile: Razer frames are sent with the "no store" flag and the custom
frame effect, so nothing is written to the device's memory. Devices that are implemented but not
yet tested on hardware receive nothing until you turn on **Sync** for them
(Settings → Hardware tests).

## Classes

| Class | Meaning |
|---|---|
| Verified | Implemented and tested on the physical device. |
| Implemented, unverified | Built from documented protocols and covered by automated tests (simulated device), not yet tested on the device. |
| Partial | Some features work; the rest are documented as missing. |
| Detection only | Recognised and drawn; nothing is sent. |
| No controllable lighting | The hardware has no LED the host can address; no lighting controls are shown. |

## What was wrong (December 2026)

Devices other than the Naga Pro and AULA F75 could be recognised without lighting controls. The
interface was not the cause: it already offered the full lighting page to any device with a
streamed frame. The gaps were in the device database and drivers:

- The Razer database generator dropped lighting it could have offered. The DeathAdder V2 lost its
  frame because one source listed a 1×1 matrix for two zones; the DeathAdder V2 Lite and Naga X had
  a frame but no zone list; older mice driven LED by LED (DeathAdder Chroma, Naga Epic Chroma,
  Mamba 2012) had no supported frame type at all; docks and bungees were skipped.
- There were no Razer keyboards or keypads in the database.
- Mice without any LED were labelled "partial" instead of "no controllable lighting".
- AULA keyboards other than the F75 have no documented, verified way to change their lighting.

## Fixed

- **Per-LED Razer mice** (DeathAdder Chroma, Naga Epic Chroma, Mamba 2012): a new `per_led` frame
  type sends each LED's colour with `03/01`, after switching it on (`03/00`) and to static (`03/02`),
  all volatile and allow-listed.
- **DeathAdder V2, DeathAdder V2 Lite, Naga X:** frames and zones restored.
- **Mouse Dock, Mouse Dock Pro, Mouse Dock V2 Pro, Mouse Bungee V3 Chroma:** a new accessory kind.
- **53 Razer keyboards and keypads** (BlackWidow, Huntsman, Ornata, Cynosa, DeathStalker,
  Tartarus): frame size, transaction id and control interface per model, and a drawing in which
  each key lights the frame position OpenRGB's key map gives it. Models whose control report
  moved between firmware revisions try each listed interface.
- **No controllable lighting** is now its own class for 19 Razer mice.
- **AULA F87, F87 Pro, F108, H108, S75 Pro, F108 Pro, F98 Pro:** drawn from the official apps' key
  positions instead of a generic arrangement.

## Still blocked, and why

| Devices | Blocker |
|---|---|
| AULA F87, F87 Pro, F99, F99 Pro, F108, H108 | Same report format as the F75, but the lighting settings block differs per model: the official app locates the effect fields by searching for a marker and applying model-specific arithmetic. No public source documents those offsets or a verified per-key write, and a wrong write changes the keyboard's stored settings. |
| AULA F75 Max, F108 Pro, F98 Pro, S75 Pro | SONiX controller with 64-byte reports. Public research has encoders for parts of the protocol but no verified transport: its read and write page counts disagree. |
| EPOMAKER keyboards (TH40, TH66, TH80, TH96, RT65, RT100, Galaxy, Shadow, HE) | No public protocol documentation or open-source driver with verified lighting commands was found. Many are built on the same controllers as AULA boards, but the same controller does not mean the same firmware commands. |
| Razer Orbweaver Chroma, Tartarus Chroma | Per-device command sequences in OpenRGB that are not yet implemented here. |
| Razer BlackWidow V3 Pro over Bluetooth | No control interface is documented for the Bluetooth connection; use the cable or the receiver. |
| 26 older Razer mice (on/off LEDs or whole-zone effects only) | They have no colour frame. Their single-colour and effect commands are documented per model only in part; they stay detection only rather than guessing. |
| Razer headsets, headset stands, speakers, Base Station | Not researched yet. |

## Testing

Automated tests run every Razer definition through a simulated device: each LED lands in its
frame slot, every lighting command is volatile, per-LED mice only resend LEDs that changed, keys
never share an LED, and no definition addresses a slot outside its frame. Physical verification so
far covers the Razer Naga Pro, the AULA F75 and the ASUS TUF Gaming A14 keyboard only.
