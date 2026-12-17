## The three hardware-tested devices: platforms and features

"Verified" means checked by eye on the maintainer's own device. Everything else is labelled with how it was tested.

| Device | Connection | Windows | Linux (beta) |
|---|---|---|---|
| AULA F75 | Wired (258A:010C) | Lighting **verified** | Implemented, not verified on hardware |
| AULA F75 | 2.4 GHz receiver (3554:FA09), Bluetooth | Not supported yet | Not supported yet |
| Razer Naga Pro | Wired (1532:008F) | Lighting **verified** (3 LEDs) | Implemented, not verified on hardware |
| Razer Naga Pro | HyperSpeed receiver (1532:0090) | Implemented, not verified | Implemented, not verified |
| ASUS TUF Gaming A14 keyboard (FA401W) | Internal (ATK ACPI / asus-wmi) | 4 backlight levels **verified** | Implemented through logind, not verified |

### Feature detail

| Feature | AULA F75 | Razer Naga Pro | ASUS TUF A14 keyboard |
|---|---|---|---|
| Hardware effects (stored on the device) | Verified | – | Firmware breathing: implemented, not confirmed by eye |
| Live software effects | Verified | Verified | Verified (4 levels) |
| Per-key / per-zone colour | Per key | 3 zones | Single zone, white |
| Ambient Awareness | Implemented | Implemented | Implemented: white coverage or brightness to 4 levels. Response awaiting confirmation |
| Audio meter | Implemented | Implemented | Implemented |
| Colour calibration | Implemented | Implemented | Brightness response |
| Adaptive per-zone calibration | – | Implemented, awaiting confirmation | – |
| Key remap, macros, DPI, power | Not implemented | Not implemented | – |

### Rules for adding devices

See [CONTRIBUTING.md](../CONTRIBUTING.md). Every command must come from a capture of the vendor's software or verified documentation. Only allow-listed commands are sent. Persistent writes and firmware updates are excluded.

### Linux (beta) for the new models

The new Razer models use the same hidraw access as the Naga Pro, through the udev rule in `packaging/linux/70-peripheral-studio.rules`, which is generated from this database and lists only controllable models. None of them has been tested on Linux.
