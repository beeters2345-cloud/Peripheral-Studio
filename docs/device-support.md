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

Some laptops have a lighting controller instead of a keyboard on USB (`crates/ps-drivers/src/laptop.rs`:
Lenovo Spectrum, MSI per-key, Dell G four zones). They are recognised by the controller and, for Dell,
the platform number it reports. The driver has a list of the commands it may send; commands that store
something are not on it. MSI and Dell have no command that hands the lighting back, and the app says so.

## Regional keyboards

The drawings are ANSI. For about 95 models the owner can choose ISO, for 70 ABNT2 and for 41 JIS
(device page, Overview). The other shapes are derived from the ANSI drawing and the light numbers of
the extra keys (`crates/ps-devices/src/regional.rs`), so they count as estimated until an owner has
checked one. The app does not guess the arrangement from the Windows keyboard language.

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

## Second pass (December 2026): keyboards other than the F75

After the first pass, other AULA keyboards still could not be customised. Why:

1. **The installed app was older than the fixes.** Version 0.2.1 was installed; the first pass lived on an unmerged branch.
2. **Live lighting was tied to the stored-settings write.** The F75 driver switches the keyboard to its per-key mode by
   rewriting its lighting block, then streams live frames. For the F87, F87 Pro, F99, F99 Pro, F108 and H108 that block
   is laid out differently, so they were left detection only. But the live frame itself does not need that write: it is
   the same report on all of them, and the keyboard shows it while frames arrive and returns to its own effect about a
   second after they stop (confirmed on hardware by independent projects on the F87 Pro and the F65). These keyboards now
   get live per-key lighting with **no** stored-settings write (`aula-f75/src/live.rs`: one read and one write allowed).
3. **The F75 Max had no driver.** It uses a different controller (SONiX). The MIT-licensed Aula-F75-Max-Driver documents
   and uses its real-time frame; `crates/adapters/aula-sonix` implements that sequence and nothing else.
4. **Quick key selections were F75-only.** WASD, arrows, function row and the other groups now work on every keyboard
   drawing that has those keys (keys are matched by id, alias or printed label).
5. **No Bloody driver.** `crates/adapters/bloody` adds the documented direct-colour reports for the W60 Pro, W70 Max,
   W90 Max, W90 Pro, W95 Max and MP-50RS, with a strict three-template allow-list (other commands on the same report
   id rewrite flash or enter the bootloader).

What each of these can do: every lighting effect, Ambient, the audio meter, the Chroma Studio and calibration, rendered
by Peripheral Studio and sent as live frames. What they cannot do yet: effects stored on the device, saving lighting
to the device, and control over the 2.4 GHz receiver or Bluetooth. None of them has been tested on the device by this
project.

## Third pass (December 2026): devices disappearing from the dashboard

**What the owner saw:** other peripherals no longer appeared at all.

**Root cause, part 1 (the installed app was not the app that ran):** an old development launcher
(`<repo>\bin\Peripheral Studio.exe`, from before the installer existed) sat in the Windows Startup
folder and in a second Start Menu entry. It starts a build of the 12 December source (version 0.1.0),
which had drivers for the AULA F75 and Razer Naga Pro only. Peripheral Studio runs as a single
instance, so at sign-in the old copy started first and every later start (the installed 0.2.1 from
the desktop shortcut) only brought the old window forward. The installed copy's own login entry was
missing, so nothing corrected it. Evidence: the running process path and version, the shortcut
targets, and the launcher log (last build 12 December).

**Root cause, part 2 (in every version):** discovery only listed devices that a driver or a
database entry claimed (`ps-discovery/src/lib.rs`, `scan`: collections no adapter claimed were
dropped). A keyboard or mouse without a driver, a new Razer model, or a SONiX keyboard reporting a
generic product string was invisible, and a driver that panicked while identifying its device
ended the discovery thread for every device.

**Fixed:**
- Discovery is independent of lighting support. Every external (USB or Bluetooth) device with a
  keyboard or mouse interface, or a vendor interface from a known peripheral maker, is shown. Those
  without a driver say so and are never sent anything (`ps-discovery/src/generic.rs`). The
  computer's own devices (touchpad, sensors, virtual HID devices), audio-only devices and game
  controllers stay out, with the reason recorded.
- A driver that fails while identifying a device no longer hides it or stops discovery: the device
  is shown read-only with the error, and the others continue. A failed discovery pass restarts.
- Every scan records what was decided about each physical device and why (`Decision`), shown in
  **Settings → Diagnostics** with each device's ids, interfaces, driver, capabilities, activation
  chain and last output error; Rescan, Retry, Copy and Export (identifiers redacted by default).
- The app now writes a log file (`<settings folder>\logs\peripheral-studio.log`, 2 MB, rotated).
- Diagnostics warns when a different copy of Peripheral Studio starts at sign-in, and offers to
  make the running copy the one that starts.
- `crates/ps-discovery/tests/scenarios.rs`: discovery scenarios (F75, F75 Max, Razer mouse,
  mousepad and keyboard, Bloody, unknown keyboards and mice, identical devices, many vendors,
  hubs, receivers, unplug and replug, restart, a failing driver, detection-only models, system and
  audio devices). Simulated; their fixtures' sources are listed in the file.

## Still blocked, and why

| Devices | Blocker |
|---|---|
| AULA F87, F87 Pro, F99, F99 Pro, F108, H108: stored effects only | Live per-key lighting works (above). Writing their stored lighting block is still blocked: the official app locates its fields by a marker search and model-specific arithmetic that no public source documents, and a wrong write changes the keyboard's stored settings. |
| AULA F108 Pro, F98 Pro, S75 Pro | SONiX controller like the F75 Max, but no public project documents a live frame or an LED map for them, and their read and write page counts disagree in the research. The F75 Max is no longer blocked (live frames only). |
| Bloody J90S, W60 Max and other Bloody models not listed in the database | No public source gives their USB ids, LED numbers or a verified lighting report. The documented Bloody family uses one report for every model, but the LED numbering differs per model, and the same report id also carries flash and bootloader commands, so nothing is sent to an unlisted model. |
| A4Tech/Bloody keyboards (B820R and others) | OpenRGB has a B820R controller; not implemented here yet. |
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
