# Hardware research

<!-- Generated from crates/ps-devices/devices/*.json by `cargo test -p ps-devices` with UPDATE_DOCS=1. Do not edit by hand. -->

Every product in Peripheral Studio's device database, with the facts it is built from. Sources under the GPL (OpenRazer, OpenRGB) and other projects were read for protocol facts only: command numbers, USB ids, LED counts and order. No code was copied, so Peripheral Studio stays Apache-2.0. The detailed notes are in `research/devices/` (Razer protocol: `razer-protocol.md`, per-device facts: `razer-openrazer-facts.json`, geometry: `razer-geometry.json`, AULA: `aula-keyboards.json` and `aula-layouts.md`).

Generated definitions are rebuilt from those files by `tools/devices/gen_razer.py` and `tools/devices/gen_aula.py`.

## ASUS TUF Gaming A14 keyboard (FA401)

| | |
|---|---|
| Database id | `asus-tuf-a14-keyboard` |
| Kind | Keyboard |
| USB ids | `0B05:19B6` Wired (shared) |
| Protocol | Dedicated adapter `asus-tuf-a14` |
| Capabilities | ambient: implemented, unverified; lighting: verified; zones: verified |
| Drawing | Checked against references |
| Verification | Verified |

Known limitations:

- White backlight only, four physical levels: no colours and no per-key control.

Sources:

- research/asus-tuf-a14.md (Peripheral Studio research)

## AULA F108

| | |
|---|---|
| Database id | `aula-f108` |
| Kind | Keyboard |
| USB ids | `258A:010C` Wired (shared); `3554:FA09` Receiver (shared) |
| AULA model ids | 01BA |
| Protocol | AULA report 6, live per-key frame `0x08` only (126 slots) |
| Capabilities | hardware_effects: not implemented; lighting: implemented, unverified |
| Drawing | Checked against references |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by the model id in the keyboard's read-only identity reply (it shares USB ids with the F75 and other AULA keyboards).
- Live per-key lighting uses the same frame as the AULA F75 (06 08 ... 7A 01, 126 slots at column x 6 + row), which this project verified on the F75 and independent projects drove on the F87 Pro and F65. Peripheral Studio sends only live frames and never writes the keyboard's stored lighting, so effects stored on the keyboard and saving lighting to it are not available; the keyboard returns to its own effect about a second after Peripheral Studio stops.
- Lighting is controlled over the cable only; the 2.4 GHz receiver and Bluetooth are recognised but not driven.
- Stored lighting is not written. This model shares the F75's report format, but its lighting settings block is laid out differently: the official app finds the effect fields by searching for a marker and model-specific arithmetic, and no public source documents those offsets or a verified per-key write for it. Peripheral Studio will not guess them, because a wrong write would change the keyboard's stored settings.
- Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project). Each key's LED slot comes from the same official data.

Sources:

- research/devices/aula-keyboards.json (Peripheral Studio research)
- Dahuum/aula-studio data/models.json (MIT) (MIT (facts only))
- research/devices/aula-light-indexes.json (LED index per key, MIT sources listed there) (Peripheral Studio research)
- research/devices/aula-key-positions.json (from Dahuum/aula-studio data/models.json, MIT: the official apps' key positions) (MIT (facts only))

## AULA F108 Pro

| | |
|---|---|
| Database id | `aula-f108-pro` |
| Kind | Keyboard |
| USB ids | `0C45:800A` Wired (shared), product "F108Pro" |
| Protocol | None implemented |
| Capabilities | lighting: not implemented |
| Drawing | Checked against references |
| Verification | Detection only |

Known limitations:

- Recognised by its USB ids and product string only. It uses a SONiX controller with 64-byte reports; the public research has encoders for parts of it but no verified way to send them (the read and write page counts disagree), so Peripheral Studio sends it nothing.
- Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project).

Sources:

- research/devices/aula-keyboards.json (Peripheral Studio research)
- Dahuum/aula-studio docs (MIT) (MIT (facts only))
- parsiya/f108-pro ai-docs/hid-protocol.md (Reference (facts only))
- research/devices/aula-key-positions.json (from Dahuum/aula-studio data/models.json, MIT: the official apps' key positions) (MIT (facts only))

## AULA F75

| | |
|---|---|
| Database id | `aula-f75` |
| Kind | Keyboard |
| USB ids | `258A:010C` Wired (shared); `3554:FA09` Receiver (shared); `3554:FA07` Bluetooth; `3554:FA08` Bluetooth |
| AULA model ids | 00CD |
| Protocol | Dedicated adapter `aula-f75` |
| Capabilities | battery: not implemented; lighting: verified; live: verified; macros: not implemented; receiver: not implemented; remap: not implemented; zones: verified |
| Drawing | Checked against references |
| Verification | Verified |

Known limitations:

- Lighting control over the cable only.
- The wired USB id 258A:010C is a generic Sinowealth id: the keyboard is confirmed by a read-only identity query before anything is sent.

Sources:

- research/aula-f75.md (Peripheral Studio research)
- Official AULA F75 app traffic captured with USBPcap (2026-12-11) (Peripheral Studio research)

## AULA F75 Max

| | |
|---|---|
| Database id | `aula-f75-max` |
| Kind | Keyboard |
| USB ids | `0C45:800A` Wired (shared), product "F75Max" |
| Protocol | AULA SONiX 64-byte feature reports (usage page FF13), live frame `0x20` |
| Capabilities | hardware_effects: not implemented; lighting: implemented, unverified; screen: not implemented |
| Drawing | Checked against references |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by its USB ids, its USB product string (F75Max) and its 0xFF13 configuration collection; the ids are shared with other SONiX AULA keyboards.
- Live per-key lighting uses the F75 Max's real-time frame (feature reports on usage page 0xFF13: 04 18, 04 28 with the clock, 04 02, then 04 20 with 8 pages of [LED, R, G, B] records and 04 02), as implemented and used on hardware by the MIT-licensed Aula-F75-Max-Driver. Peripheral Studio has not run it on an F75 Max yet.
- Starting live lighting also sets the keyboard's clock to the computer's time, as the official app does.
- Peripheral Studio never writes the keyboard's stored lighting. When it stops sending frames the keyboard keeps the last colours until you pick an effect with its Fn keys or reconnect it.
- Only the wired connection is driven. Its 2.4 GHz dongle reports an Apple keyboard id (05AC:024F) and is deliberately not matched.
- Only the ANSI layout is drawn; an ISO version has not been documented.

Sources:

- research/devices/aula-layouts.md (Peripheral Studio research)
- research/devices/aula-keyboards.json (Peripheral Studio research)
- Official EPOMAKER x AULA F75 MAX quick start guide (layout drawing, dimensions, screen) (Reference (facts only))
- https://epomaker.com/products/epomaker-x-aula-f75-max (Public page (facts only))
- https://github.com/VitalyArt/Aula-F75-Max-Driver @ 325d3815 (MIT): USB ids, interfaces, live frame, LED index per key, layout (MIT (facts only))
- https://github.com/BrionGahl/f75ctl (MIT): USB ids (MIT (facts only))

## AULA F87

| | |
|---|---|
| Database id | `aula-f87` |
| Kind | Keyboard |
| USB ids | `258A:010C` Wired (shared); `3554:FA09` Receiver (shared) |
| AULA model ids | 008F, 0066 |
| Protocol | AULA report 6, live per-key frame `0x08` only (126 slots) |
| Capabilities | hardware_effects: not implemented; lighting: implemented, unverified |
| Drawing | Checked against references |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by the model id in the keyboard's read-only identity reply (it shares USB ids with the F75 and other AULA keyboards).
- Live per-key lighting uses the same frame as the AULA F75 (06 08 ... 7A 01, 126 slots at column x 6 + row), which this project verified on the F75 and independent projects drove on the F87 Pro and F65. Peripheral Studio sends only live frames and never writes the keyboard's stored lighting, so effects stored on the keyboard and saving lighting to it are not available; the keyboard returns to its own effect about a second after Peripheral Studio stops.
- Lighting is controlled over the cable only; the 2.4 GHz receiver and Bluetooth are recognised but not driven.
- Stored lighting is not written. This model shares the F75's report format, but its lighting settings block is laid out differently: the official app finds the effect fields by searching for a marker and model-specific arithmetic, and no public source documents those offsets or a verified per-key write for it. Peripheral Studio will not guess them, because a wrong write would change the keyboard's stored settings.
- Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project). Each key's LED slot comes from the same official data.

Sources:

- research/devices/aula-keyboards.json (Peripheral Studio research)
- Dahuum/aula-studio data/models.json (MIT) (MIT (facts only))
- Radiance-Philippines/aula-f87-control docs/PROTOCOL.md (GPL-2.0 (facts only, no code))
- research/devices/aula-light-indexes.json (LED index per key, MIT sources listed there) (Peripheral Studio research)
- research/devices/aula-key-positions.json (from Dahuum/aula-studio data/models.json, MIT: the official apps' key positions) (MIT (facts only))

## AULA F87 Pro

| | |
|---|---|
| Database id | `aula-f87-pro` |
| Kind | Keyboard |
| USB ids | `258A:010C` Wired (shared); `3554:FA09` Receiver (shared) |
| AULA model ids | 010B, 00A9 |
| Protocol | AULA report 6, live per-key frame `0x08` only (126 slots) |
| Capabilities | hardware_effects: not implemented; lighting: implemented, unverified |
| Drawing | Checked against references |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by the model id in the keyboard's read-only identity reply (it shares USB ids with the F75 and other AULA keyboards).
- Live per-key lighting uses the same frame as the AULA F75 (06 08 ... 7A 01, 126 slots at column x 6 + row), which this project verified on the F75 and independent projects drove on the F87 Pro and F65. Peripheral Studio sends only live frames and never writes the keyboard's stored lighting, so effects stored on the keyboard and saving lighting to it are not available; the keyboard returns to its own effect about a second after Peripheral Studio stops.
- Lighting is controlled over the cable only; the 2.4 GHz receiver and Bluetooth are recognised but not driven.
- Stored lighting is not written. This model shares the F75's report format, but its lighting settings block is laid out differently: the official app finds the effect fields by searching for a marker and model-specific arithmetic, and no public source documents those offsets or a verified per-key write for it. Peripheral Studio will not guess them, because a wrong write would change the keyboard's stored settings.
- Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project). Each key's LED slot comes from the same official data.

Sources:

- research/devices/aula-keyboards.json (Peripheral Studio research)
- Dahuum/aula-studio data/models.json (MIT) (MIT (facts only))
- HowardJoness/aula-f87pro-rgb (Reference (facts only))
- research/devices/aula-light-indexes.json (LED index per key, MIT sources listed there) (Peripheral Studio research)
- research/devices/aula-key-positions.json (from Dahuum/aula-studio data/models.json, MIT: the official apps' key positions) (MIT (facts only))

## AULA F98 Pro

| | |
|---|---|
| Database id | `aula-f98-pro` |
| Kind | Keyboard |
| USB ids | `0C45:800A` Wired (shared), product "F98Pro" |
| Protocol | None implemented |
| Capabilities | lighting: not implemented |
| Drawing | Checked against references |
| Verification | Detection only |

Known limitations:

- Recognised by its USB ids and product string only. It uses a SONiX controller with 64-byte reports; the public research has encoders for parts of it but no verified way to send them (the read and write page counts disagree), so Peripheral Studio sends it nothing.
- Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project).

Sources:

- research/devices/aula-keyboards.json (Peripheral Studio research)
- Dahuum/aula-studio docs (MIT) (MIT (facts only))
- parsiya/f108-pro ai-docs/hid-protocol.md (Reference (facts only))
- research/devices/aula-key-positions.json (from Dahuum/aula-studio data/models.json, MIT: the official apps' key positions) (MIT (facts only))

## AULA F99

| | |
|---|---|
| Database id | `aula-f99` |
| Kind | Keyboard |
| USB ids | `258A:010C` Wired (shared); `3554:FA09` Receiver (shared) |
| AULA model ids | 00A4, 00C3 |
| Protocol | AULA report 6, live per-key frame `0x08` only (126 slots) |
| Capabilities | hardware_effects: not implemented; lighting: implemented, unverified |
| Drawing | Checked against references |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by the model id in the keyboard's read-only identity reply (it shares USB ids with the F75 and other AULA keyboards).
- Live per-key lighting uses the same frame as the AULA F75 (06 08 ... 7A 01, 126 slots at column x 6 + row), which this project verified on the F75 and independent projects drove on the F87 Pro and F65. Peripheral Studio sends only live frames and never writes the keyboard's stored lighting, so effects stored on the keyboard and saving lighting to it are not available; the keyboard returns to its own effect about a second after Peripheral Studio stops.
- Lighting is controlled over the cable only; the 2.4 GHz receiver and Bluetooth are recognised but not driven.
- Stored lighting is not written. This model shares the F75's report format, but its lighting settings block is laid out differently: the official app finds the effect fields by searching for a marker and model-specific arithmetic, and no public source documents those offsets or a verified per-key write for it. Peripheral Studio will not guess them, because a wrong write would change the keyboard's stored settings.
- Key positions and LED slots come from the MIT-licensed aula-f99-pro-hub project's key map for the F99 Pro, which that tool also uses for the F99; the F99 itself is untested.

Sources:

- research/devices/aula-keyboards.json (Peripheral Studio research)
- OpenRGB MR !3062 SinowealthKeyboard10cDevices.cpp (facts only) (GPL-2.0 (facts only, no code))
- OpenRGB issue #5166 (GPL-2.0 (facts only, no code))
- research/devices/aula-light-indexes.json (LED index per key, MIT sources listed there) (Peripheral Studio research)

## AULA F99 Pro

| | |
|---|---|
| Database id | `aula-f99-pro` |
| Kind | Keyboard |
| USB ids | `258A:010C` Wired (shared); `3554:FA09` Receiver (shared) |
| AULA model ids | 0058 |
| Protocol | AULA report 6, live per-key frame `0x08` only (126 slots) |
| Capabilities | hardware_effects: not implemented; lighting: implemented, unverified |
| Drawing | Checked against references |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by the model id in the keyboard's read-only identity reply (it shares USB ids with the F75 and other AULA keyboards).
- Live per-key lighting uses the same frame as the AULA F75 (06 08 ... 7A 01, 126 slots at column x 6 + row), which this project verified on the F75 and independent projects drove on the F87 Pro and F65. Peripheral Studio sends only live frames and never writes the keyboard's stored lighting, so effects stored on the keyboard and saving lighting to it are not available; the keyboard returns to its own effect about a second after Peripheral Studio stops.
- Lighting is controlled over the cable only; the 2.4 GHz receiver and Bluetooth are recognised but not driven.
- Stored lighting is not written. This model shares the F75's report format, but its lighting settings block is laid out differently: the official app finds the effect fields by searching for a marker and model-specific arithmetic, and no public source documents those offsets or a verified per-key write for it. Peripheral Studio will not guess them, because a wrong write would change the keyboard's stored settings.
- Key positions and LED slots come from the MIT-licensed aula-f99-pro-hub project's key map.

Sources:

- research/devices/aula-keyboards.json (Peripheral Studio research)
- xx12ek/aula-f99-pro-hub (Reference (facts only))
- research/devices/aula-light-indexes.json (LED index per key, MIT sources listed there) (Peripheral Studio research)

## AULA H108

| | |
|---|---|
| Database id | `aula-h108` |
| Kind | Keyboard |
| USB ids | `258A:010C` Wired (shared); `3554:FA09` Receiver (shared) |
| AULA model ids | 037C |
| Protocol | AULA report 6, live per-key frame `0x08` only (126 slots) |
| Capabilities | hardware_effects: not implemented; lighting: implemented, unverified |
| Drawing | Checked against references |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by the model id in the keyboard's read-only identity reply (it shares USB ids with the F75 and other AULA keyboards).
- Live per-key lighting uses the same frame as the AULA F75 (06 08 ... 7A 01, 126 slots at column x 6 + row), which this project verified on the F75 and independent projects drove on the F87 Pro and F65. Peripheral Studio sends only live frames and never writes the keyboard's stored lighting, so effects stored on the keyboard and saving lighting to it are not available; the keyboard returns to its own effect about a second after Peripheral Studio stops.
- Lighting is controlled over the cable only; the 2.4 GHz receiver and Bluetooth are recognised but not driven.
- Stored lighting is not written. This model shares the F75's report format, but its lighting settings block is laid out differently: the official app finds the effect fields by searching for a marker and model-specific arithmetic, and no public source documents those offsets or a verified per-key write for it. Peripheral Studio will not guess them, because a wrong write would change the keyboard's stored settings.
- Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project). Each key's LED slot comes from the same official data.

Sources:

- research/devices/aula-keyboards.json (Peripheral Studio research)
- Dahuum/aula-studio data/models.json (MIT) (MIT (facts only))
- research/devices/aula-light-indexes.json (LED index per key, MIT sources listed there) (Peripheral Studio research)
- research/devices/aula-key-positions.json (from Dahuum/aula-studio data/models.json, MIT: the official apps' key positions) (MIT (facts only))

## AULA S75 Pro

| | |
|---|---|
| Database id | `aula-s75-pro` |
| Kind | Keyboard |
| USB ids | `0C45:800A` Wired (shared), product "S75Pro"; `0C45:FEFE` Receiver |
| Protocol | None implemented |
| Capabilities | lighting: not implemented |
| Drawing | Checked against references |
| Verification | Detection only |

Known limitations:

- Recognised by its USB ids and product string only. It uses a SONiX controller with 64-byte reports; the public research has encoders for parts of it but no verified way to send them (the read and write page counts disagree), so Peripheral Studio sends it nothing.
- Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project).

Sources:

- research/devices/aula-keyboards.json (Peripheral Studio research)
- Dahuum/aula-studio docs (MIT) (MIT (facts only))
- parsiya/f108-pro ai-docs/hid-protocol.md (Reference (facts only))
- research/devices/aula-key-positions.json (from Dahuum/aula-studio data/models.json, MIT: the official apps' key positions) (MIT (facts only))

## A4Tech Bloody MP-50RS

| | |
|---|---|
| Database id | `bloody-mp-50rs` |
| Kind | Mousepad |
| USB ids | `09DA:FA60` Wired |
| Protocol | A4Tech Bloody report 7 direct colour on FFF2:6009, 10 LEDs |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by its USB ids and its vendor collection (usage page FFF2, usage 6009).
- Colours are sent with the direct-colour report (feature report 7: 07 03 06 01 take control, 07 03 06 00 ... 01 enable, 07 03 06 02 + R,G,B per LED). It is volatile: the mouse returns to its stored lighting when it is reconnected. Nothing else is ever sent: no profile, key, sensor, firmware or flash command.
- OpenRGB lists ten LEDs in one zone without their positions: the drawing spreads them around the edge in order, which may not match the pad.
- The drawing is a plain rounded rectangle at an assumed size; it has not been measured.

Sources:

- OpenRGB Controllers/A4TechController/BloodyMouseController @ 0589517e (facts only: ids, usage, LED numbers per zone) (GPL-2.0 (facts only, no code))

## A4Tech Bloody W60 Pro

| | |
|---|---|
| Database id | `bloody-w60-pro` |
| Kind | Mouse |
| USB ids | `09DA:37EA` Wired |
| Protocol | A4Tech Bloody report 7 direct colour on FF33:0529, 15 LEDs |
| Capabilities | dpi: not implemented; hardware_effects: not implemented; lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by its USB ids and its vendor collection (usage page FF33, usage 0529, which is also the model id the mouse reports).
- Colours are sent with the direct-colour report (feature report 7: 07 03 06 01 take control, 07 03 06 00 ... 01 enable, 07 03 06 02 + R,G,B per LED). It is volatile: the mouse returns to its stored lighting when it is reconnected. Nothing else is ever sent: no profile, key, sensor, firmware or flash command.
- The drawing is a generic Bloody mouse outline and the lit areas are placed approximately from the LED descriptions; it has not been traced from photos of this model.

Sources:

- OpenRGB Controllers/A4TechController/BloodyMouseController @ 0589517e (facts only: ids, usage, LED numbers per zone) (GPL-2.0 (facts only, no code))

## A4Tech Bloody W70 Max

| | |
|---|---|
| Database id | `bloody-w70-max` |
| Kind | Mouse |
| USB ids | `09DA:79EF` Wired |
| Protocol | A4Tech Bloody report 7 direct colour on FF33:0518, 15 LEDs |
| Capabilities | dpi: not implemented; hardware_effects: not implemented; lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by its USB ids and its vendor collection (usage page FF33, usage 0518, which is also the model id the mouse reports).
- Colours are sent with the direct-colour report (feature report 7: 07 03 06 01 take control, 07 03 06 00 ... 01 enable, 07 03 06 02 + R,G,B per LED). It is volatile: the mouse returns to its stored lighting when it is reconnected. Nothing else is ever sent: no profile, key, sensor, firmware or flash command.
- OpenRGB gives it the W90 Max's LED layout.
- The drawing is a generic Bloody mouse outline and the lit areas are placed approximately from the LED descriptions; it has not been traced from photos of this model.

Sources:

- OpenRGB Controllers/A4TechController/BloodyMouseController @ 0589517e (facts only: ids, usage, LED numbers per zone) (GPL-2.0 (facts only, no code))

## A4Tech Bloody W90 Max

| | |
|---|---|
| Database id | `bloody-w90-max` |
| Kind | Mouse |
| USB ids | `09DA:3666` Wired |
| Protocol | A4Tech Bloody report 7 direct colour on FF33:053D, 15 LEDs |
| Capabilities | dpi: not implemented; hardware_effects: not implemented; lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by its USB ids and its vendor collection (usage page FF33, usage 053D, which is also the model id the mouse reports).
- Colours are sent with the direct-colour report (feature report 7: 07 03 06 01 take control, 07 03 06 00 ... 01 enable, 07 03 06 02 + R,G,B per LED). It is volatile: the mouse returns to its stored lighting when it is reconnected. Nothing else is ever sent: no profile, key, sensor, firmware or flash command.
- The drawing is a generic Bloody mouse outline and the lit areas are placed approximately from the LED descriptions; it has not been traced from photos of this model.

Sources:

- OpenRGB Controllers/A4TechController/BloodyMouseController @ 0589517e (facts only: ids, usage, LED numbers per zone) (GPL-2.0 (facts only, no code))

## A4Tech Bloody W90 Pro

| | |
|---|---|
| Database id | `bloody-w90-pro` |
| Kind | Mouse |
| USB ids | `09DA:39B6` Wired |
| Protocol | A4Tech Bloody report 7 direct colour on FF33:054D, 15 LEDs |
| Capabilities | dpi: not implemented; hardware_effects: not implemented; lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by its USB ids and its vendor collection (usage page FF33, usage 054D, which is also the model id the mouse reports).
- Colours are sent with the direct-colour report (feature report 7: 07 03 06 01 take control, 07 03 06 00 ... 01 enable, 07 03 06 02 + R,G,B per LED). It is volatile: the mouse returns to its stored lighting when it is reconnected. Nothing else is ever sent: no profile, key, sensor, firmware or flash command.
- OpenRGB gives it the W90 Max's LED layout.
- The drawing is a generic Bloody mouse outline and the lit areas are placed approximately from the LED descriptions; it has not been traced from photos of this model.

Sources:

- OpenRGB Controllers/A4TechController/BloodyMouseController @ 0589517e (facts only: ids, usage, LED numbers per zone) (GPL-2.0 (facts only, no code))

## A4Tech Bloody W95 Max

| | |
|---|---|
| Database id | `bloody-w95-max` |
| Kind | Mouse |
| USB ids | `09DA:1434` Wired |
| Protocol | A4Tech Bloody report 7 direct colour on FF33:0578, 15 LEDs |
| Capabilities | dpi: not implemented; hardware_effects: not implemented; lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Recognised by its USB ids and its vendor collection (usage page FF33, usage 0578, which is also the model id the mouse reports).
- Colours are sent with the direct-colour report (feature report 7: 07 03 06 01 take control, 07 03 06 00 ... 01 enable, 07 03 06 02 + R,G,B per LED). It is volatile: the mouse returns to its stored lighting when it is reconnected. Nothing else is ever sent: no profile, key, sensor, firmware or flash command.
- The W95 Max takes OpenRGB's W90 Max reports unchanged (bloody-w95-linux, tested on hardware).
- The drawing is a generic Bloody mouse outline and the lit areas are placed approximately from the LED descriptions; it has not been traced from photos of this model.

Sources:

- https://github.com/sprinterz5/bloody-w95-linux @ 8deb874 (MIT): ids, model id, LED map made on hardware, volatile direct mode (MIT (facts only))
- OpenRGB Controllers/A4TechController/BloodyMouseController @ 0589517e (facts only: ids, usage, LED numbers per zone) (GPL-2.0 (facts only, no code))

## Razer Abyssus 1800

| | |
|---|---|
| Database id | `razer-abyssus-1800` |
| Kind | Mouse |
| USB ids | `1532:0020` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_ABYSSUS_1800 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerAbyssus1800 (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Abyssus 2000

| | |
|---|---|
| Database id | `razer-abyssus-2000` |
| Kind | Mouse |
| USB ids | `1532:005E` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: implemented, unverified; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_ABYSSUS_2000 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerAbyssus2000 (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Abyssus 2014

| | |
|---|---|
| Database id | `razer-abyssus-2014` |
| Kind | Mouse |
| USB ids | `1532:0042` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_ABYSSUS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerAbyssus (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Abyssus Elite (D.Va Edition)

| | |
|---|---|
| Database id | `razer-abyssus-elite-d-va-edition` |
| Kind | Mouse |
| USB ids | `1532:006A` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×1 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model.
- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_ABYSSUS_ELITE_DVA_EDITION (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerAbyssusEliteDVaEdition (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: abyssus_elite_dva_edition_device (RAZER_ABYSSUS_ELITE_DVA_EDITION_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_ABYSSUS_ELITE_DVA_EDITION_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Abyssus Essential

| | |
|---|---|
| Database id | `razer-abyssus-essential` |
| Kind | Mouse |
| USB ids | `1532:006B` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×1 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_ABYSSUS_ESSENTIAL (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerAbyssusEssential (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: abyssus_essential_device (RAZER_ABYSSUS_ESSENTIAL_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_ABYSSUS_ESSENTIAL_PID (GPL-2.0 (facts only, no code))
- https://www.novatech.co.uk/products/peripherals/keyboardsandmice/gamingmice/rz01-02160300-r3m1.html (Public page (facts only))
- https://www.mousespecs.org/razer-abyssus (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Abyssus V2

| | |
|---|---|
| Database id | `razer-abyssus-v2` |
| Kind | Mouse |
| USB ids | `1532:005B` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, no frame 1×0 |
| Capabilities | dpi: implemented, unverified; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_ABYSSUS_V2 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerAbyssusV2 (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Atheris

| | |
|---|---|
| Database id | `razer-atheris` |
| Kind | Mouse |
| USB ids | `1532:0062` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_ATHERIS_RECEIVER (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerAtherisReceiver (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk

| | |
|---|---|
| Database id | `razer-basilisk` |
| Kind | Mouse |
| USB ids | `1532:0064` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×2 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasilisk (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_device (RAZER_BASILISK_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-basilisk (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk Essential

| | |
|---|---|
| Database id | `razer-basilisk-essential` |
| Kind | Mouse |
| USB ids | `1532:0065` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×1 |
| Capabilities | dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_ESSENTIAL (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskEssential (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_essential_device (RAZER_BASILISK_ESSENTIAL_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_ESSENTIAL_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk Mobile

| | |
|---|---|
| Database id | `razer-basilisk-mobile` |
| Kind | Mouse |
| USB ids | `1532:00D3` Wired; `1532:00D4` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_MOBILE_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskMobileWired (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_MOBILE_RECEIVER (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskMobileReceiver (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk Ultimate

| | |
|---|---|
| Database id | `razer-basilisk-ultimate` |
| Kind | Mouse |
| USB ids | `1532:0086` Wired; `1532:0088` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×14 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_ULTIMATE_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskUltimateWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_ultimate_wired_device (RAZER_BASILISK_ULTIMATE_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_ULTIMATE_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_ULTIMATE_RECEIVER (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskUltimateReceiver (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_ultimate_wireless_device (RAZER_BASILISK_ULTIMATE_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_ULTIMATE_WIRELESS_PID (GPL-2.0 (facts only, no code))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk V2

| | |
|---|---|
| Database id | `razer-basilisk-v2` |
| Kind | Mouse |
| USB ids | `1532:0085` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F (or 0x1F), extended frame 1×2 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The sources disagree on the transaction id (0x3F or 0X1F); the read-only identity check tries both.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_V2 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskV2 (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v2_device (RAZER_BASILISK_V2_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_V2_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-basilisk-v2 (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk V3

| | |
|---|---|
| Database id | `razer-basilisk-v3` |
| Kind | Mouse |
| USB ids | `1532:0099` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×11 |
| Capabilities | dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_V3 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskV3 (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v3_device (RAZER_BASILISK_V3_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_V3_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-basilisk-v3 (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk V3 35K

| | |
|---|---|
| Database id | `razer-basilisk-v3-35k` |
| Kind | Mouse |
| USB ids | `1532:00CB` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×13 |
| Capabilities | dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- OpenRazer and OpenRGB disagree on this model's LED count (13 or 11); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones.
- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_V3_35K (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskV3_35K (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v3_35k_device (RAZER_BASILISK_V3_35K_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_V3_35K_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-basilisk-v3 (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk V3 Pro

| | |
|---|---|
| Database id | `razer-basilisk-v3-pro` |
| Kind | Mouse |
| USB ids | `1532:00AA` Wired; `1532:00AB` Receiver; `1532:00AC` Bluetooth |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×13 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Lighting and settings over Bluetooth are untested.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_V3_PRO_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskV3ProWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v3_pro_wired_device (RAZER_BASILISK_V3_PRO_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_V3_PRO_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_V3_PRO_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskV3ProWireless (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v3_pro_wireless_device (RAZER_BASILISK_V3_PRO_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_V3_PRO_WIRELESS_PID (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v3_pro_bluetooth_device (RAZER_BASILISK_V3_PRO_BLUETOOTH_PID) (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-basilisk-v3-pro (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk V3 Pro 35K

| | |
|---|---|
| Database id | `razer-basilisk-v3-pro-35k` |
| Kind | Mouse |
| USB ids | `1532:00CC` Wired; `1532:00CD` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×13 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_V3_PRO_35K_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskV3Pro35KWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v3_pro_35k_wired_device (RAZER_BASILISK_V3_PRO_35K_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_V3_PRO_35K_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_V3_PRO_35K_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskV3Pro35KWireless (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v3_pro_35k_wireless_device (RAZER_BASILISK_V3_PRO_35K_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_V3_PRO_35K_WIRELESS_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-basilisk-v3-pro (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk V3 Pro 35K Phantom Green Edition

| | |
|---|---|
| Database id | `razer-basilisk-v3-pro-35k-phantom-green-edition` |
| Kind | Mouse |
| USB ids | `1532:00D6` Wired; `1532:00D7` Receiver; `1532:00D8` Bluetooth |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×12 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- OpenRazer and OpenRGB disagree on this model's LED count (12 or 13); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones.
- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Lighting and settings over Bluetooth are untested.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_V3_PRO_35K_PHANTOM_GREEN_EDITION_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskV3Pro35KPhantomGreenEditionWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v3_pro_35k_pg_wired_device (RAZER_BASILISK_V3_PRO_35K_PG_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_V3_PRO_35K_PG_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_V3_PRO_35K_PHANTOM_GREEN_EDITION_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskV3Pro35KPhantomGreenEditionWireless (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v3_pro_35k_pg_wireless_device (RAZER_BASILISK_V3_PRO_35K_PG_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_V3_PRO_35K_PG_WIRELESS_PID (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v3_pro_35k_pg_bluetooth_device (RAZER_BASILISK_V3_PRO_35K_PG_BLUETOOTH_PID) (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-basilisk-v3-pro (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk V3 X HyperSpeed

| | |
|---|---|
| Database id | `razer-basilisk-v3-x-hyperspeed` |
| Kind | Mouse |
| USB ids | `1532:00B9` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×1 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_V3_X_HYPERSPEED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskV3XHyperSpeed (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v3_x_hyperspeed_device (RAZER_BASILISK_V3_X_HYPERSPEED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_V3_X_HYPERSPEED_PID (GPL-2.0 (facts only, no code))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk V4 Pro

| | |
|---|---|
| Database id | `razer-basilisk-v4-pro` |
| Kind | Mouse |
| USB ids | `1532:00E2` Wired; `1532:00E3` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×13 |
| Capabilities | lighting: implemented, unverified; macros: not implemented; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v4_pro_wired_device (RAZER_BASILISK_V4_PRO_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_V4_PRO_WIRED_PID (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: basilisk_v4_pro_wireless_device (RAZER_BASILISK_V4_PRO_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_BASILISK_V4_PRO_WIRELESS_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Basilisk X HyperSpeed

| | |
|---|---|
| Database id | `razer-basilisk-x-hyperspeed` |
| Kind | Mouse |
| USB ids | `1532:0083` Receiver |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_BASILISK_X_HYPERSPEED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerBasiliskXHyperSpeed (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer BlackWidow 2019

| | |
|---|---|
| Database id | `razer-blackwidow-2019` |
| Kind | Keyboard |
| USB ids | `1532:0241` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow Chroma

| | |
|---|---|
| Database id | `razer-blackwidow-chroma` |
| Kind | Keyboard |
| USB ids | `1532:0203` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, standard frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow Chroma Overwatch

| | |
|---|---|
| Database id | `razer-blackwidow-chroma-overwatch` |
| Kind | Keyboard |
| USB ids | `1532:0211` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, standard frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- OpenRGB has no key map for this model, so its lit positions are drawn as a plain grid in frame order.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow Chroma Tournament Edition

| | |
|---|---|
| Database id | `razer-blackwidow-chroma-tournament-edition` |
| Kind | Keyboard |
| USB ids | `1532:0209` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, standard frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow Chroma V2

| | |
|---|---|
| Database id | `razer-blackwidow-chroma-v2` |
| Kind | Keyboard |
| USB ids | `1532:0221` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, standard frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow Elite

| | |
|---|---|
| Database id | `razer-blackwidow-elite` |
| Kind | Keyboard |
| USB ids | `1532:0228` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V3

| | |
|---|---|
| Database id | `razer-blackwidow-v3` |
| Kind | Keyboard |
| USB ids | `1532:024E` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Keys that OpenRGB's map gives no LED (Alt, Space) are drawn unlit.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V3 Mini (Wired)

| | |
|---|---|
| Database id | `razer-blackwidow-v3-mini-wired` |
| Kind | Keyboard |
| USB ids | `1532:0258` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 5×16 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Keys that OpenRGB's map gives no LED (Menu) are drawn unlit.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V3 Mini (Wireless)

| | |
|---|---|
| Database id | `razer-blackwidow-v3-mini-wireless` |
| Kind | Keyboard |
| USB ids | `1532:0271` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x9F, extended frame 5×16 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Keys that OpenRGB's map gives no LED (Menu) are drawn unlit.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V3 Pro (Wired)

| | |
|---|---|
| Database id | `razer-blackwidow-v3-pro-wired` |
| Kind | Keyboard |
| USB ids | `1532:025A` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V3 Pro (Wireless)

| | |
|---|---|
| Database id | `razer-blackwidow-v3-pro-wireless` |
| Kind | Keyboard |
| USB ids | `1532:025C` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V3 TKL

| | |
|---|---|
| Database id | `razer-blackwidow-v3-tkl` |
| Kind | Keyboard |
| USB ids | `1532:0A24` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×18 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V4

| | |
|---|---|
| Database id | `razer-blackwidow-v4` |
| Kind | Keyboard |
| USB ids | `1532:0287` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 8×23 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- Firmware revisions put the control report on different interfaces; Peripheral Studio tries each one OpenRGB lists.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V4 75% (Wired)

| | |
|---|---|
| Database id | `razer-blackwidow-v4-75-wired` |
| Kind | Keyboard |
| USB ids | `1532:02A5` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 6×18 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Keys that OpenRGB's map gives no LED (Menu) are drawn unlit.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V4 Low Profile TKL (Wired)

| | |
|---|---|
| Database id | `razer-blackwidow-v4-low-profile-tkl-wired` |
| Kind | Keyboard |
| USB ids | `1532:02D4` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 6×18 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V4 Low Profile TKL (Wireless)

| | |
|---|---|
| Database id | `razer-blackwidow-v4-low-profile-tkl-wireless` |
| Kind | Keyboard |
| USB ids | `1532:02D2` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x9F, extended frame 6×18 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V4 Pro

| | |
|---|---|
| Database id | `razer-blackwidow-v4-pro` |
| Kind | Keyboard |
| USB ids | `1532:028D` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 8×23 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- Firmware revisions put the control report on different interfaces; Peripheral Studio tries each one OpenRGB lists.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V4 Pro 75% (Wired)

| | |
|---|---|
| Database id | `razer-blackwidow-v4-pro-75-wired` |
| Kind | Keyboard |
| USB ids | `1532:02B3` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 6×18 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Keys that OpenRGB's map gives no LED (Menu) are drawn unlit.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V4 Pro 75% (Wireless)

| | |
|---|---|
| Database id | `razer-blackwidow-v4-pro-75-wireless` |
| Kind | Keyboard |
| USB ids | `1532:02B4` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 6×18 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Keys that OpenRGB's map gives no LED (Menu) are drawn unlit.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V4 TKL (Wired)

| | |
|---|---|
| Database id | `razer-blackwidow-v4-tkl-wired` |
| Kind | Keyboard |
| USB ids | `1532:02D7` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 6×18 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V4 TKL (Wireless)

| | |
|---|---|
| Database id | `razer-blackwidow-v4-tkl-wireless` |
| Kind | Keyboard |
| USB ids | `1532:02D5` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x9F, extended frame 6×18 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow V4 X

| | |
|---|---|
| Database id | `razer-blackwidow-v4-x` |
| Kind | Keyboard |
| USB ids | `1532:0293` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow X Chroma

| | |
|---|---|
| Database id | `razer-blackwidow-x-chroma` |
| Kind | Keyboard |
| USB ids | `1532:0216` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, standard frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer BlackWidow X Chroma Tournament Edition

| | |
|---|---|
| Database id | `razer-blackwidow-x-chroma-tournament-edition` |
| Kind | Keyboard |
| USB ids | `1532:021A` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, standard frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Cobra

| | |
|---|---|
| Database id | `razer-cobra` |
| Kind | Mouse |
| USB ids | `1532:00A3` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×1 |
| Capabilities | dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_COBRA (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerCobra (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: cobra_device (RAZER_COBRA_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_COBRA_PID (GPL-2.0 (facts only, no code))
- https://www.razer.com/gaming-mice/razer-cobra (Public page (facts only))
- https://www.mousespecs.org/razer-cobra (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Cobra HyperSpeed

| | |
|---|---|
| Database id | `razer-cobra-hyperspeed` |
| Kind | Mouse |
| USB ids | `1532:00DA` Wired; `1532:00DB` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_COBRA_HYPERSPEED_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerCobraHyperSpeed (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_COBRA_HYPERSPEED_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerCobraHyperSpeedWireless (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Cobra Pro

| | |
|---|---|
| Database id | `razer-cobra-pro` |
| Kind | Mouse |
| USB ids | `1532:00AF` Wired; `1532:00B0` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×11 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model.
- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_COBRA_PRO_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerCobraProWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: cobra_pro_wired_device (RAZER_COBRA_PRO_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_COBRA_PRO_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_COBRA_PRO_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerCobraProWireless (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: cobra_pro_wireless_device (RAZER_COBRA_PRO_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_COBRA_PRO_WIRELESS_PID (GPL-2.0 (facts only, no code))
- https://www.razer.com/gaming-mice/razer-cobra-pro (Public page (facts only))
- https://www.razer.com/gaming-mice/razer-cobra-pro/specs (Public page (facts only))
- https://www.mousespecs.org/razer-cobra-pro (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Cynosa Chroma

| | |
|---|---|
| Database id | `razer-cynosa-chroma` |
| Kind | Keyboard |
| USB ids | `1532:022A` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Cynosa Lite

| | |
|---|---|
| Database id | `razer-cynosa-lite` |
| Kind | Keyboard |
| USB ids | `1532:023F` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×1 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Cynosa V2

| | |
|---|---|
| Database id | `razer-cynosa-v2` |
| Kind | Keyboard |
| USB ids | `1532:025E` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer DeathAdder 1800

| | |
|---|---|
| Database id | `razer-deathadder-1800` |
| Kind | Mouse |
| USB ids | `1532:0038` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_1800 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdder1800 (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder 2000

| | |
|---|---|
| Database id | `razer-deathadder-2000` |
| Kind | Mouse |
| USB ids | `1532:004F` Wired; `1532:005F` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: implemented, unverified; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_2000 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdder2000 (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_2000_ALT (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdder2000_Alternate (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder 2013

| | |
|---|---|
| Database id | `razer-deathadder-2013` |
| Kind | Mouse |
| USB ids | `1532:0037` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, no frame 1×0 |
| Capabilities | dpi: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_2013 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdder2013 (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder 3.5G

| | |
|---|---|
| Database id | `razer-deathadder-3-5g` |
| Kind | Mouse |
| USB ids | `1532:0016` Wired; `1532:0029` Wired |
| Protocol | None implemented |
| Capabilities | lighting: not implemented |
| Drawing | Approximate |
| Verification | Detection only |

Known limitations:

- The drawing is a generic outline: this model's dimensions have not been researched yet.
- No documented protocol for this model: recognised and drawn only, nothing is sent to it.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_3_5G (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdder3_5G (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_3_5G_BLACK (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdder3_5GBlack (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder 3500

| | |
|---|---|
| Database id | `razer-deathadder-3500` |
| Kind | Mouse |
| USB ids | `1532:0054` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, no frame 1×0 |
| Capabilities | dpi: implemented, unverified; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_3500 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdder3500 (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder Chroma

| | |
|---|---|
| Database id | `razer-deathadder-chroma` |
| Kind | Mouse |
| USB ids | `1532:0043` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F (or 0x3F), per-LED frame 1×2 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both.
- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_CHROMA (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderChroma (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: deathadder_chroma_device (RAZER_DEATHADDER_CHROMA_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_DEATHADDER_CHROMA_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder Elite

| | |
|---|---|
| Database id | `razer-deathadder-elite` |
| Kind | Mouse |
| USB ids | `1532:005C` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×2 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_ELITE (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderElite (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: deathadder_elite_device (RAZER_DEATHADDER_ELITE_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_DEATHADDER_ELITE_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-deathadder-elite (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder Essential

| | |
|---|---|
| Database id | `razer-deathadder-essential` |
| Kind | Mouse |
| USB ids | `1532:006E` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×2 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_ESSENTIAL (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderEssential (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: deathadder_essential_device (RAZER_DEATHADDER_ESSENTIAL_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_DEATHADDER_ESSENTIAL_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-deathadder-essential (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder Essential (2021)

| | |
|---|---|
| Database id | `razer-deathadder-essential-2021` |
| Kind | Mouse |
| USB ids | `1532:0098` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F (or 0x3F), extended frame 1×2 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model.
- The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_ESSENTIAL_2021 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderEssential2021 (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: deathadder_essential_v2_device (RAZER_DEATHADDER_ESSENTIAL_V2_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_DEATHADDER_ESSENTIAL_V2_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-deathadder-essential (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder Essential (White Edition)

| | |
|---|---|
| Database id | `razer-deathadder-essential-white-edition` |
| Kind | Mouse |
| USB ids | `1532:0071` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×2 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_ESSENTIAL_WHITE_EDITION (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderEssentialWhiteEdition (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: deathadder_essential_white_edition_device (RAZER_DEATHADDER_ESSENTIAL_WHITE_EDITION_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_DEATHADDER_ESSENTIAL_WHITE_EDITION_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-deathadder-essential (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder V2

| | |
|---|---|
| Database id | `razer-deathadder-v2` |
| Kind | Mouse |
| USB ids | `1532:0084` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F (or 0x3F), extended frame 1×2 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- OpenRazer and OpenRGB disagree on this model's LED count (1 or 2); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones.
- The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V2 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV2 (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: deathadder_v2_device (RAZER_DEATHADDER_V2_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_DEATHADDER_V2_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-deathadder-v2 (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder V2 Lite

| | |
|---|---|
| Database id | `razer-deathadder-v2-lite` |
| Kind | Mouse |
| USB ids | `1532:00A1` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×1 |
| Capabilities | dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Which frame position drives which LED is taken from the order OpenRazer lists them in: check each zone with Identify lighting zones.
- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V2_LITE (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV2Lite (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder V2 Mini

| | |
|---|---|
| Database id | `razer-deathadder-v2-mini` |
| Kind | Mouse |
| USB ids | `1532:008C` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F (or 0x3F), extended frame 1×1 |
| Capabilities | dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V2_MINI (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV2Mini (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: deathadder_v2_mini_device (RAZER_DEATHADDER_V2_MINI_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_DEATHADDER_V2_MINI_PID (GPL-2.0 (facts only, no code))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder V2 Pro

| | |
|---|---|
| Database id | `razer-deathadder-v2-pro` |
| Kind | Mouse |
| USB ids | `1532:007C` Wired; `1532:007D` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×1 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V2_PRO_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV2ProWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: deathadder_v2_pro_wired_device (RAZER_DEATHADDER_V2_PRO_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_DEATHADDER_V2_PRO_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V2_PRO_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV2ProWireless (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: deathadder_v2_pro_wireless_device (RAZER_DEATHADDER_V2_PRO_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_DEATHADDER_V2_PRO_WIRELESS_PID (GPL-2.0 (facts only, no code))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder V2 X HyperSpeed

| | |
|---|---|
| Database id | `razer-deathadder-v2-x-hyperspeed` |
| Kind | Mouse |
| USB ids | `1532:009C` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V2_X_HYPERSPEED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV2XHyperSpeed (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder V3

| | |
|---|---|
| Database id | `razer-deathadder-v3` |
| Kind | Mouse |
| USB ids | `1532:00B2` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V3 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV3 (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-deathadder-v3 (Public page (facts only))
- https://www.mousespecs.org/razer-deathadder-v3-pro (Public page (facts only))
- https://www.mousespecs.org/razer-deathadder-v3-hyperspeed (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder V3 HyperSpeed

| | |
|---|---|
| Database id | `razer-deathadder-v3-hyperspeed` |
| Kind | Mouse |
| USB ids | `1532:00C4` Wired; `1532:00C5` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V3_HYPERSPEED_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV3HyperSpeedWired (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V3_HYPERSPEED_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV3HyperSpeedWireless (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-deathadder-v3 (Public page (facts only))
- https://www.mousespecs.org/razer-deathadder-v3-pro (Public page (facts only))
- https://www.mousespecs.org/razer-deathadder-v3-hyperspeed (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder V3 Pro

| | |
|---|---|
| Database id | `razer-deathadder-v3-pro` |
| Kind | Mouse |
| USB ids | `1532:00B6` Wired; `1532:00B7` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V3_PRO_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV3ProWired (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V3_PRO_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV3ProWireless (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-deathadder-v3 (Public page (facts only))
- https://www.mousespecs.org/razer-deathadder-v3-pro (Public page (facts only))
- https://www.mousespecs.org/razer-deathadder-v3-hyperspeed (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder V3 Pro

| | |
|---|---|
| Database id | `razer-deathadder-v3-pro-00c2` |
| Kind | Mouse |
| USB ids | `1532:00C2` Wired; `1532:00C3` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V3_PRO_WIRED_ALT (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV3ProWired_Alternate (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V3_PRO_WIRELESS_ALT (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV3ProWireless_Alternate (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-deathadder-v3 (Public page (facts only))
- https://www.mousespecs.org/razer-deathadder-v3-pro (Public page (facts only))
- https://www.mousespecs.org/razer-deathadder-v3-hyperspeed (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathAdder V4 Pro

| | |
|---|---|
| Database id | `razer-deathadder-v4-pro` |
| Kind | Mouse |
| USB ids | `1532:00BE` Wired; `1532:00BF` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V4_PRO_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV4ProWired (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DEATHADDER_V4_PRO_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDeathAdderV4ProWireless (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer DeathStalker Chroma

| | |
|---|---|
| Database id | `razer-deathstalker-chroma` |
| Kind | Keyboard |
| USB ids | `1532:0204` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, one-row frame 1×12 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer DeathStalker V2

| | |
|---|---|
| Database id | `razer-deathstalker-v2` |
| Kind | Keyboard |
| USB ids | `1532:0295` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer DeathStalker V2 Pro TKL (Wired)

| | |
|---|---|
| Database id | `razer-deathstalker-v2-pro-tkl-wired` |
| Kind | Keyboard |
| USB ids | `1532:0298` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 6×17 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Keys that OpenRGB's map gives no LED (Pause, PrtSc, ScrLk) are drawn unlit.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer DeathStalker V2 Pro TKL (Wireless)

| | |
|---|---|
| Database id | `razer-deathstalker-v2-pro-tkl-wireless` |
| Kind | Keyboard |
| USB ids | `1532:0296` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x9F, extended frame 6×17 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Keys that OpenRGB's map gives no LED (Pause, PrtSc, ScrLk) are drawn unlit.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer DeathStalker V2 Pro (Wired)

| | |
|---|---|
| Database id | `razer-deathstalker-v2-pro-wired` |
| Kind | Keyboard |
| USB ids | `1532:0292` Wired |
| Protocol | Razer 90-byte report, transaction id 0x9F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer DeathStalker V2 Pro (Wireless)

| | |
|---|---|
| Database id | `razer-deathstalker-v2-pro-wireless` |
| Kind | Keyboard |
| USB ids | `1532:0290` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x9F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Diamondback Chroma

| | |
|---|---|
| Database id | `razer-diamondback-chroma` |
| Kind | Mouse |
| USB ids | `1532:004C` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F (or 0xFF), one-row frame 1×21 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- The sources disagree on the transaction id (0x3F or 0XFF); the read-only identity check tries both.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_DIAMONDBACK_CHROMA (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerDiamondbackChroma (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: diamondback_chroma_device (RAZER_DIAMONDBACK_CHROMA_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_DIAMONDBACK_CHROMA_PID (GPL-2.0 (facts only, no code))
- https://www.play-asia.com/razer-diamondback-chroma-ambidextrous-gaming-mouse/13/70a9c9 (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Firefly

| | |
|---|---|
| Database id | `razer-firefly` |
| Kind | Mousepad |
| USB ids | `1532:0C00` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F (or 0xFF), one-row frame 1×15 |
| Capabilities | lighting: implemented, unverified; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- The sources disagree on the transaction id (0x3F or 0XFF); the read-only identity check tries both.
- The drawing uses a generic size: this mousepad's dimensions have not been researched yet.

Sources:

- openrazer driver/razeraccessory_driver.c: USB_DEVICE_ID_RAZER_FIREFLY (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse_mat.py: class RazerFirefly (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: firefly_device (RAZER_FIREFLY_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_FIREFLY_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Firefly Hyperflux

| | |
|---|---|
| Database id | `razer-firefly-hyperflux` |
| Kind | Mousepad |
| USB ids | `1532:0068` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×17 |
| Capabilities | lighting: implemented, unverified; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- OpenRazer and OpenRGB disagree on this model's LED count (17 or 14); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones.
- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- The drawing uses a generic size: this mousepad's dimensions have not been researched yet.

Sources:

- openrazer driver/razeraccessory_driver.c: USB_DEVICE_ID_RAZER_FIREFLY_HYPERFLUX (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse_mat.py: class RazerFireflyHyperflux (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: firefly_hyperflux_device (RAZER_FIREFLY_HYPERFLUX_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_FIREFLY_HYPERFLUX_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Firefly V2

| | |
|---|---|
| Database id | `razer-firefly-v2` |
| Kind | Mousepad |
| USB ids | `1532:0C04` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×19 |
| Capabilities | lighting: implemented, unverified; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.

Sources:

- openrazer driver/razeraccessory_driver.c: USB_DEVICE_ID_RAZER_FIREFLY_V2 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse_mat.py: class RazerFireflyV2 (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: firefly_v2_device (RAZER_FIREFLY_V2_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_FIREFLY_V2_PID (GPL-2.0 (facts only, no code))
- https://www.razer.com/ap-en/gaming-mouse-mats/razer-firefly-v2 (Public page (facts only))
- https://www.digitaltrends.com/computing/razer-firefly-v2-hands-on-features-price-photos-release-date (Public page (facts only))
- https://www.pcgamer.com/razer-made-a-brighter-and-thinner-version-of-its-original-rgb-mouse-pad (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Firefly V2 Pro

| | |
|---|---|
| Database id | `razer-firefly-v2-pro` |
| Kind | Mousepad |
| USB ids | `1532:0C08` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F (or 0x3F), extended frame 1×17 |
| Capabilities | lighting: implemented, unverified; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both.

Sources:

- openrazer driver/razeraccessory_driver.c: USB_DEVICE_ID_RAZER_FIREFLY_V2_PRO (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse_mat.py: class RazerFireflyV2Pro (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: firefly_v2_pro_device (RAZER_FIREFLY_V2_PRO_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_FIREFLY_V2_PRO_PID (GPL-2.0 (facts only, no code))
- https://razer.com/gaming-mouse-mats/razer-firefly-v2-pro (Public page (facts only))
- https://pcper.com/2024/04/razer-firefly-v2-pro/ (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Goliathus

| | |
|---|---|
| Database id | `razer-goliathus` |
| Kind | Mousepad |
| USB ids | `1532:0C01` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×1 |
| Capabilities | lighting: implemented, unverified; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The drawing uses a generic size: this mousepad's dimensions have not been researched yet.

Sources:

- openrazer driver/razeraccessory_driver.c: USB_DEVICE_ID_RAZER_GOLIATHUS_CHROMA (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse_mat.py: class RazerGoliathus (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: goliathus_device (RAZER_GOLIATHUS_CHROMA_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_GOLIATHUS_CHROMA_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Goliathus Chroma 3XL

| | |
|---|---|
| Database id | `razer-goliathus-chroma-3xl` |
| Kind | Mousepad |
| USB ids | `1532:0C06` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F (or 0x3F), extended frame 1×1 |
| Capabilities | lighting: implemented, unverified; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both.

Sources:

- openrazer driver/razeraccessory_driver.c: USB_DEVICE_ID_RAZER_GOLIATHUS_CHROMA_3XL (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse_mat.py: class RazerGoliathusChroma3XL (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: goliathus_chroma_3xl_device (RAZER_GOLIATHUS_CHROMA_3XL_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_GOLIATHUS_CHROMA_3XL_PID (GPL-2.0 (facts only, no code))
- https://razer.com/gaming-mouse-mats/razer-goliathus-chroma (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Goliathus Extended

| | |
|---|---|
| Database id | `razer-goliathus-extended` |
| Kind | Mousepad |
| USB ids | `1532:0C02` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×1 |
| Capabilities | lighting: implemented, unverified; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The drawing uses a generic size: this mousepad's dimensions have not been researched yet.

Sources:

- openrazer driver/razeraccessory_driver.c: USB_DEVICE_ID_RAZER_GOLIATHUS_CHROMA_EXTENDED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse_mat.py: class RazerGoliathusExtended (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: goliathus_extended_device (RAZER_GOLIATHUS_CHROMA_EXTENDED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_GOLIATHUS_CHROMA_EXTENDED_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Huntsman

| | |
|---|---|
| Database id | `razer-huntsman` |
| Kind | Keyboard |
| USB ids | `1532:0227` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Huntsman Elite

| | |
|---|---|
| Database id | `razer-huntsman-elite` |
| Kind | Keyboard |
| USB ids | `1532:0226` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 9×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Huntsman Mini

| | |
|---|---|
| Database id | `razer-huntsman-mini` |
| Kind | Keyboard |
| USB ids | `1532:0257` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 5×15 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Huntsman Mini Analog

| | |
|---|---|
| Database id | `razer-huntsman-mini-analog` |
| Kind | Keyboard |
| USB ids | `1532:0282` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 5×15 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Huntsman Tournament Edition

| | |
|---|---|
| Database id | `razer-huntsman-tournament-edition` |
| Kind | Keyboard |
| USB ids | `1532:0243` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×18 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Huntsman V2

| | |
|---|---|
| Database id | `razer-huntsman-v2` |
| Kind | Keyboard |
| USB ids | `1532:026C` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Huntsman V2 Analog

| | |
|---|---|
| Database id | `razer-huntsman-v2-analog` |
| Kind | Keyboard |
| USB ids | `1532:0266` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 9×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Huntsman V2 TKL

| | |
|---|---|
| Database id | `razer-huntsman-v2-tkl` |
| Kind | Keyboard |
| USB ids | `1532:026B` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×17 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Huntsman V3 HE Magnetic Mini

| | |
|---|---|
| Database id | `razer-huntsman-v3-he-magnetic-mini` |
| Kind | Keyboard |
| USB ids | `1532:02E4` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- OpenRGB has no key map for this model, so its lit positions are drawn as a plain grid in frame order.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Huntsman V3 Pro

| | |
|---|---|
| Database id | `razer-huntsman-v3-pro` |
| Kind | Keyboard |
| USB ids | `1532:02A6` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Keys that OpenRGB's map gives no LED (→) are drawn unlit.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Huntsman V3 Pro TKL White

| | |
|---|---|
| Database id | `razer-huntsman-v3-pro-tkl-white` |
| Kind | Keyboard |
| USB ids | `1532:02A7` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×19 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Keys that OpenRGB's map gives no LED (Pause, PrtSc, ScrLk) are drawn unlit.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer HyperPolling Wireless Dongle

| | |
|---|---|
| Database id | `razer-hyperpolling-wireless-dongle` |
| Kind | Mouse |
| USB ids | `1532:00B3` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- This is the wireless receiver. It passes settings to the mouse paired with it, which Peripheral Studio cannot identify, so the drawing is a generic mouse.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_HYPERPOLLING_WIRELESS_DONGLE (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerHyperPollingWirelessDongle (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Imperator 2012

| | |
|---|---|
| Database id | `razer-imperator-2012` |
| Kind | Mouse |
| USB ids | `1532:002F` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: implemented, unverified; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_IMPERATOR (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerImperator (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Lancehead

| | |
|---|---|
| Database id | `razer-lancehead` |
| Kind | Mouse |
| USB ids | `1532:0059` Wired; `1532:005A` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×16 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_LANCEHEAD_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerLanceheadWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: lancehead_2017_wired_device (RAZER_LANCEHEAD_2017_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_LANCEHEAD_2017_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_LANCEHEAD_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerLanceheadWireless (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: lancehead_2017_wireless_device (RAZER_LANCEHEAD_2017_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_LANCEHEAD_2017_WIRELESS_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-lancehead (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Lancehead Tournament Edition

| | |
|---|---|
| Database id | `razer-lancehead-tournament-edition` |
| Kind | Mouse |
| USB ids | `1532:0060` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×16 |
| Capabilities | dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_LANCEHEAD_TE_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerLanceheadTE (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: lancehead_te_device (RAZER_LANCEHEAD_TE_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_LANCEHEAD_TE_WIRED_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-lancehead (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Lancehead Wireless

| | |
|---|---|
| Database id | `razer-lancehead-wireless` |
| Kind | Mouse |
| USB ids | `1532:0070` Wired; `1532:006F` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×16 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_LANCEHEAD_WIRELESS_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerLanceheadWirelessWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: lancehead_2019_wired_device (RAZER_LANCEHEAD_2019_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_LANCEHEAD_2019_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_LANCEHEAD_WIRELESS_RECEIVER (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerLanceheadWirelessReceiver (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: lancehead_2019_wireless_device (RAZER_LANCEHEAD_2019_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_LANCEHEAD_2019_WIRELESS_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-lancehead (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Mamba

| | |
|---|---|
| Database id | `razer-mamba` |
| Kind | Mouse |
| USB ids | `1532:0044` Wired; `1532:0045` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x3F (or 0x80), one-row frame 1×15 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- The sources disagree on the transaction id (0x3F or 0X80); the read-only identity check tries both.
- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_MAMBA_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerMambaChromaWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: mamba_2015_wired_device (RAZER_MAMBA_2015_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MAMBA_2015_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_MAMBA_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerMambaChromaWireless (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: mamba_2015_wireless_device (RAZER_MAMBA_2015_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MAMBA_2015_WIRELESS_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Mamba 2012

| | |
|---|---|
| Database id | `razer-mamba-2012` |
| Kind | Mouse |
| USB ids | `1532:0024` Wired; `1532:0025` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x3F, per-LED frame 1×1 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_MAMBA_2012_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerMamba2012Wired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: mamba_2012_wired_device (RAZER_MAMBA_2012_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MAMBA_2012_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_MAMBA_2012_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerMamba2012Wireless (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: mamba_2012_wireless_device (RAZER_MAMBA_2012_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MAMBA_2012_WIRELESS_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Mamba Elite

| | |
|---|---|
| Database id | `razer-mamba-elite` |
| Kind | Mouse |
| USB ids | `1532:006C` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×20 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_MAMBA_ELITE (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerMambaElite (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: mamba_elite_device (RAZER_MAMBA_ELITE_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MAMBA_ELITE_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-mamba-elite (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Mamba Hyperflux

| | |
|---|---|
| Database id | `razer-mamba-hyperflux` |
| Kind | Mouse |
| USB ids | `1532:0069` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×2 |
| Capabilities | lighting: implemented, unverified; macros: not implemented; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- OpenRGB Controllers/RazerController/RazerDevices.cpp: mamba_hyperflux_device (RAZER_MAMBA_HYPERFLUX_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MAMBA_HYPERFLUX_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Mamba Tournament Edition

| | |
|---|---|
| Database id | `razer-mamba-tournament-edition` |
| Kind | Mouse |
| USB ids | `1532:0046` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F (or 0xFF), one-row frame 1×16 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- The sources disagree on the transaction id (0x3F or 0XFF); the read-only identity check tries both.
- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_MAMBA_TE_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerMambaTE (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: mamba_te_device (RAZER_MAMBA_TE_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MAMBA_TE_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Mamba Wireless

| | |
|---|---|
| Database id | `razer-mamba-wireless` |
| Kind | Mouse |
| USB ids | `1532:0073` Wired; `1532:0072` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×16 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- OpenRazer and OpenRGB disagree on this model's LED count (16 or 2); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_MAMBA_WIRELESS_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerMambaWirelessWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: mamba_2018_wired_device (RAZER_MAMBA_2018_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MAMBA_2018_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_MAMBA_WIRELESS_RECEIVER (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerMambaWirelessReceiver (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: mamba_2018_wireless_device (RAZER_MAMBA_2018_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MAMBA_2018_WIRELESS_PID (GPL-2.0 (facts only, no code))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Mouse Bungee V3 Chroma

| | |
|---|---|
| Database id | `razer-mouse-bungee-v3-chroma` |
| Kind | Accessory |
| USB ids | `1532:0F1D` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×8 |
| Capabilities | lighting: implemented, unverified; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- The drawing is a generic round base: this accessory's dimensions have not been researched yet, and its LED positions are spread evenly.

Sources:

- openrazer driver/razeraccessory_driver.c: USB_DEVICE_ID_RAZER_MOUSE_BUNGEE_V3_CHROMA (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/accessory.py: class RazerMouseBungeeV3Chroma (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: mouse_bungee_device (RAZER_MOUSE_BUNGEE_V3_CHROMA_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MOUSE_BUNGEE_V3_CHROMA_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Mouse Dock

| | |
|---|---|
| Database id | `razer-mouse-dock` |
| Kind | Accessory |
| USB ids | `1532:007E` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×1 |
| Capabilities | lighting: implemented, unverified; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The drawing is a generic round base: this accessory's dimensions have not been researched yet, and its LED positions are spread evenly.

Sources:

- openrazer driver/razeraccessory_driver.c: USB_DEVICE_ID_RAZER_MOUSE_DOCK (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/accessory.py: class RazerMouseDock (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: mouse_dock_chroma_device (RAZER_MOUSE_DOCK_CHROMA_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MOUSE_DOCK_CHROMA_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Mouse Dock Pro

| | |
|---|---|
| Database id | `razer-mouse-dock-pro` |
| Kind | Accessory |
| USB ids | `1532:00A4` Receiver |
| Protocol | Razer 90-byte report, transaction id 0xFF, extended frame 1×9 |
| Capabilities | lighting: implemented, unverified; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- OpenRazer and OpenRGB disagree on this model's LED count (8 or 9); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones.
- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- The drawing is a generic round base: this accessory's dimensions have not been researched yet, and its LED positions are spread evenly.

Sources:

- openrazer driver/razeraccessory_driver.c: USB_DEVICE_ID_RAZER_MOUSE_DOCK_PRO (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/accessory.py: class RazerMouseDockPro (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: mouse_dock_pro_device (RAZER_MOUSE_DOCK_PRO_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MOUSE_DOCK_PRO_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Mouse Dock V2 Pro

| | |
|---|---|
| Database id | `razer-mouse-dock-v2-pro` |
| Kind | Accessory |
| USB ids | `1532:00F1` Receiver |
| Protocol | Razer 90-byte report, transaction id 0xFF, extended frame 1×8 |
| Capabilities | lighting: implemented, unverified; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- The drawing is a generic round base: this accessory's dimensions have not been researched yet, and its LED positions are spread evenly.

Sources:

- openrazer driver/razeraccessory_driver.c: USB_DEVICE_ID_RAZER_MOUSE_DOCK_V2_PRO (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/accessory.py: class RazerMouseDockV2Pro (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: mouse_dock_v2_pro_device (RAZER_MOUSE_DOCK_V2_PRO_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_MOUSE_DOCK_V2_PRO_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga

| | |
|---|---|
| Database id | `razer-naga` |
| Kind | Mouse |
| USB ids | `1532:0015` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNaga (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga 2012

| | |
|---|---|
| Database id | `razer-naga-2012` |
| Kind | Mouse |
| USB ids | `1532:002E` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_2012 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNaga2012 (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga 2014

| | |
|---|---|
| Database id | `razer-naga-2014` |
| Kind | Mouse |
| USB ids | `1532:0040` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: implemented, unverified; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_2014 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNaga2014 (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga Chroma

| | |
|---|---|
| Database id | `razer-naga-chroma` |
| Kind | Mouse |
| USB ids | `1532:0053` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, one-row frame 1×3 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- OpenRazer and OpenRGB use different frame commands for this model (extended or standard_one_row); Peripheral Studio follows OpenRGB.
- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_CHROMA (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaChroma (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: naga_chroma_device (RAZER_NAGA_CHROMA_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_NAGA_CHROMA_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga Classic

| | |
|---|---|
| Database id | `razer-naga-classic` |
| Kind | Mouse |
| USB ids | `1532:0093` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×3 |
| Capabilities | lighting: implemented, unverified; macros: not implemented; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- OpenRGB Controllers/RazerController/RazerDevices.cpp: naga_classic_device (RAZER_NAGA_CLASSIC_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_NAGA_CLASSIC_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga Epic

| | |
|---|---|
| Database id | `razer-naga-epic` |
| Kind | Mouse |
| USB ids | `1532:001F` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_EPIC (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaEpic (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga Epic Chroma

| | |
|---|---|
| Database id | `razer-naga-epic-chroma` |
| Kind | Mouse |
| USB ids | `1532:003E` Wired; `1532:003F` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F (or 0x3F), per-LED frame 1×2 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both.
- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_EPIC_CHROMA (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaEpicChromaWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: naga_epic_chroma_device (RAZER_NAGA_EPIC_CHROMA_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_NAGA_EPIC_CHROMA_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_EPIC_CHROMA_DOCK (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaEpicChromaWireless (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga Hex

| | |
|---|---|
| Database id | `razer-naga-hex` |
| Kind | Mouse |
| USB ids | `1532:0041` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_HEX (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaHex (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga Hex (Red)

| | |
|---|---|
| Database id | `razer-naga-hex-red` |
| Kind | Mouse |
| USB ids | `1532:0036` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_HEX_RED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaHexRed (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga Hex V2

| | |
|---|---|
| Database id | `razer-naga-hex-v2` |
| Kind | Mouse |
| USB ids | `1532:0050` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, standard frame 1×3 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_HEX_V2 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaHexV2 (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: naga_hex_v2_device (RAZER_NAGA_HEX_V2_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_NAGA_HEX_V2_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga Left-Handed Edition 2020

| | |
|---|---|
| Database id | `razer-naga-left-handed-edition-2020` |
| Kind | Mouse |
| USB ids | `1532:008D` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×3 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_LEFT_HANDED_2020 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaLeftHanded2020 (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: naga_left_handed_device (RAZER_NAGA_LEFT_HANDED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_NAGA_LEFT_HANDED_PID (GPL-2.0 (facts only, no code))
- https://www.razer.com/gaming-mice/razer-naga-left-handed-edition (Public page (facts only))
- https://www.tomshardware.com/news/razer-naga-left-handed-edition-mouse-gaming (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga Pro

| | |
|---|---|
| Database id | `razer-naga-pro` |
| Kind | Mouse |
| USB ids | `1532:008F` Wired; `1532:0090` Receiver |
| Protocol | Dedicated adapter `razer-naga-pro` |
| Capabilities | battery: implemented, unverified; calibration: implemented, unverified; dpi: not implemented; lighting: verified; polling: not implemented; receiver: implemented, unverified; remap: not implemented; side_plate_detection: hardware cannot; zones: verified |
| Drawing | Checked against references |
| Verification | Verified |

Known limitations:

- Only the 12-button side plate is lit; the 2- and 6-button plates have no lighting.
- No lighting over Bluetooth.

Sources:

- research/razer-naga-pro.md (Peripheral Studio research)
- Razer Synapse traffic captured with USBPcap (2026-12-11) (Peripheral Studio research)

## Razer Naga Pro V3

| | |
|---|---|
| Database id | `razer-naga-pro-v3` |
| Kind | Mouse |
| USB ids | `1532:00E7` Wired; `1532:00E8` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×3 |
| Capabilities | lighting: implemented, unverified; macros: not implemented; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- OpenRGB Controllers/RazerController/RazerDevices.cpp: naga_pro_v3_wired_device (RAZER_NAGA_PRO_V3_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_NAGA_PRO_V3_WIRED_PID (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: naga_pro_v3_wireless_device (RAZER_NAGA_PRO_V3_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_NAGA_PRO_V3_WIRELESS_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga Trinity

| | |
|---|---|
| Database id | `razer-naga-trinity` |
| Kind | Mouse |
| USB ids | `1532:0067` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F (or 0x1F), extended frame 1×3 |
| Capabilities | dpi: implemented, unverified; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model.
- The sources disagree on the transaction id (0x3F or 0X1F); the read-only identity check tries both.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_TRINITY (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaTrinity (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: naga_trinity_device (RAZER_NAGA_TRINITY_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_NAGA_TRINITY_PID (GPL-2.0 (facts only, no code))
- https://ee.co.uk/add-to-plan/razer-naga-trinity (Public page (facts only))
- https://www.mousespecs.org/razer-naga-trinity (Public page (facts only))
- https://www.rtings.com/mouse/reviews/razer/naga-trinity (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga V2 HyperSpeed

| | |
|---|---|
| Database id | `razer-naga-v2-hyperspeed` |
| Kind | Mouse |
| USB ids | `1532:00B4` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_V2_HYPERSPEED_RECEIVER (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaV2HyperSpeedReceiver (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-naga-v2-hyperspeed (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga V2 Pro

| | |
|---|---|
| Database id | `razer-naga-v2-pro` |
| Kind | Mouse |
| USB ids | `1532:00A7` Wired; `1532:00A8` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×3 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- OpenRazer and OpenRGB disagree on this model's LED count (3 or 2); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_V2_PRO_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaV2ProWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: naga_pro_v2_wired_device (RAZER_NAGA_PRO_V2_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_NAGA_PRO_V2_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_V2_PRO_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaV2ProWireless (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: naga_pro_v2_wireless_device (RAZER_NAGA_PRO_V2_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_NAGA_PRO_V2_WIRELESS_PID (GPL-2.0 (facts only, no code))
- https://www.razer.com/mena-en/gaming-mice/razer-naga-v2-pro (Public page (facts only))
- https://www.mousespecs.org/razer-naga-v2-pro (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Naga X

| | |
|---|---|
| Database id | `razer-naga-x` |
| Kind | Mouse |
| USB ids | `1532:0096` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×2 |
| Capabilities | dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Which frame position drives which LED is taken from the order OpenRazer lists them in: check each zone with Identify lighting zones.
- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_NAGA_X (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerNagaX (GPL-2.0 (facts only, no code))
- https://www.tomshardware.com/reviews/razer-naga-x (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Ornata Chroma

| | |
|---|---|
| Database id | `razer-ornata-chroma` |
| Kind | Keyboard |
| USB ids | `1532:021E` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Ornata Chroma V2

| | |
|---|---|
| Database id | `razer-ornata-chroma-v2` |
| Kind | Keyboard |
| USB ids | `1532:025D` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 6×22 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Ornata V3

| | |
|---|---|
| Database id | `razer-ornata-v3` |
| Kind | Keyboard |
| USB ids | `1532:028F` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×10 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Ornata V3 rev2

| | |
|---|---|
| Database id | `razer-ornata-v3-rev2` |
| Kind | Keyboard |
| USB ids | `1532:02A1` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×10 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Ornata V3 TKL

| | |
|---|---|
| Database id | `razer-ornata-v3-tkl` |
| Kind | Keyboard |
| USB ids | `1532:02A3` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×8 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Ornata V3 X

| | |
|---|---|
| Database id | `razer-ornata-v3-x` |
| Kind | Keyboard |
| USB ids | `1532:0294` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×1 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Ornata V3 X Rev2

| | |
|---|---|
| Database id | `razer-ornata-v3-x-rev2` |
| Kind | Keyboard |
| USB ids | `1532:02A2` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×1 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Orochi

| | |
|---|---|
| Database id | `razer-orochi` |
| Kind | Mouse |
| USB ids | `1532:0048` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: implemented, unverified; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_OROCHI_CHROMA (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerOrochiWired (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Orochi 2011

| | |
|---|---|
| Database id | `razer-orochi-2011` |
| Kind | Mouse |
| USB ids | `1532:0013` Wired |
| Protocol | None implemented |
| Capabilities | lighting: not implemented |
| Drawing | Approximate |
| Verification | Detection only |

Known limitations:

- The drawing is a generic outline: this model's dimensions have not been researched yet.
- No documented protocol for this model: recognised and drawn only, nothing is sent to it.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_OROCHI_2011 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerOrochi2011 (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Orochi 2013

| | |
|---|---|
| Database id | `razer-orochi-2013` |
| Kind | Mouse |
| USB ids | `1532:0039` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: implemented, unverified; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_OROCHI_2013 (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerOrochi2013 (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Orochi V2

| | |
|---|---|
| Database id | `razer-orochi-v2` |
| Kind | Mouse |
| USB ids | `1532:0094` Receiver; `1532:0095` Bluetooth |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Lighting and settings over Bluetooth are untested.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_OROCHI_V2_RECEIVER (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerOrochiV2Receiver (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_OROCHI_V2_BLUETOOTH (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerOrochiV2Bluetooth (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-orochi-v2 (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Orochi V2 2026

| | |
|---|---|
| Database id | `razer-orochi-v2-2026` |
| Kind | Mouse |
| USB ids | `1532:00E0` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_OROCHI_V2_2026_RECEIVER (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerOrochiV22026Receiver (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Ouroboros

| | |
|---|---|
| Database id | `razer-ouroboros` |
| Kind | Mouse |
| USB ids | `1532:0032` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_OUROBOROS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerOuroboros (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Pro Click

| | |
|---|---|
| Database id | `razer-pro-click` |
| Kind | Mouse |
| USB ids | `1532:0080` Wired; `1532:0077` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_PRO_CLICK_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerProClickWired (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_PRO_CLICK_RECEIVER (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerProClickReceiver (GPL-2.0 (facts only, no code))
- https://www.eloshapes.com/mouse/compare?p=razer-pro-click (Public page (facts only))
- https://www.rtings.com/mouse/reviews/razer/pro-click (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Pro Click Mini

| | |
|---|---|
| Database id | `razer-pro-click-mini` |
| Kind | Mouse |
| USB ids | `1532:009A` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_PRO_CLICK_MINI_RECEIVER (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerProClickMiniReceiver (GPL-2.0 (facts only, no code))
- https://www.yugatech.com/spec/razer-pro-click-mini/ (Public page (facts only))
- https://www.rtings.com/mouse/reviews/razer/pro-click-mini (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Pro Click V2

| | |
|---|---|
| Database id | `razer-pro-click-v2` |
| Kind | Mouse |
| USB ids | `1532:00D0` Wired; `1532:00D1` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_PRO_CLICK_V2_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerProClickV2Wired (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_PRO_CLICK_V2_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerProClickV2Wireless (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Pro Click V2 Vertical Edition

| | |
|---|---|
| Database id | `razer-pro-click-v2-vertical-edition` |
| Kind | Mouse |
| USB ids | `1532:00C7` Wired; `1532:00C8` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_PRO_CLICK_V2_VERTICAL_EDITION_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerProClickV2VerticalEditionWired (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_PRO_CLICK_V2_VERTICAL_EDITION_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerProClickV2VerticalEditionWireless (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Strider Chroma

| | |
|---|---|
| Database id | `razer-strider-chroma` |
| Kind | Mousepad |
| USB ids | `1532:0C05` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×19 |
| Capabilities | lighting: implemented, unverified; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- The drawing uses a generic size: this mousepad's dimensions have not been researched yet.

Sources:

- openrazer driver/razeraccessory_driver.c: USB_DEVICE_ID_RAZER_STRIDER_CHROMA (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse_mat.py: class RazerStriderChroma (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: strider_chroma_device (RAZER_STRIDER_CHROMA_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_STRIDER_CHROMA_PID (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Taipan

| | |
|---|---|
| Database id | `razer-taipan` |
| Kind | Mouse |
| USB ids | `1532:0034` Wired |
| Protocol | Razer 90-byte report, transaction id 0xFF, no frame 1×0 |
| Capabilities | dpi: implemented, unverified; lighting: not implemented; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Partial support |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_TAIPAN (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerTaipan (GPL-2.0 (facts only, no code))
- https://manualzilla.com/doc/7429282/razer-taipan-specifications (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Tartarus Pro

| | |
|---|---|
| Database id | `razer-tartarus-pro` |
| Kind | Keyboard |
| USB ids | `1532:0244` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×21 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- The keypad is drawn as a grid of its lit positions, not as its real shape.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Tartarus V2

| | |
|---|---|
| Database id | `razer-tartarus-v2` |
| Kind | Keyboard |
| USB ids | `1532:022B` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 4×6 |
| Capabilities | lighting: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it.
- The keypad is drawn as a grid of its lit positions, not as its real shape.
- Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.

Sources:

- research/devices/razer-keyboards-facts.json (Peripheral Studio research)
- OpenRGB RazerDevices.cpp and RazerControllerDetect.cpp (facts only) (GPL-2.0 (facts only, no code))

## Razer Viper

| | |
|---|---|
| Database id | `razer-viper` |
| Kind | Mouse |
| USB ids | `1532:0078` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×1 |
| Capabilities | dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViper (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: viper_device (RAZER_VIPER_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_VIPER_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-viper (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Viper 8KHz

| | |
|---|---|
| Database id | `razer-viper-8khz` |
| Kind | Mouse |
| USB ids | `1532:0091` Wired |
| Protocol | Razer 90-byte report, transaction id 0x1F, extended frame 1×1 |
| Capabilities | dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model.
- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_8K (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViper8KHz (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: viper_8khz_device (RAZER_VIPER_8KHZ_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_VIPER_8KHZ_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-viper-8k-hz (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Viper Mini

| | |
|---|---|
| Database id | `razer-viper-mini` |
| Kind | Mouse |
| USB ids | `1532:008A` Wired |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×1 |
| Capabilities | dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_MINI (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperMini (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: viper_mini_device (RAZER_VIPER_MINI_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_VIPER_MINI_PID (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-viper-mini (Public page (facts only))
- https://www.razer.com/gaming-mice/razer-viper-mini (Public page (facts only))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Viper Mini Signature Edition

| | |
|---|---|
| Database id | `razer-viper-mini-signature-edition` |
| Kind | Mouse |
| USB ids | `1532:009E` Wired; `1532:009F` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_MINI_SE_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperMiniSEWired (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_MINI_SE_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperMiniSEWireless (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Viper Ultimate

| | |
|---|---|
| Database id | `razer-viper-ultimate` |
| Kind | Mouse |
| USB ids | `1532:007A` Wired; `1532:007B` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x3F, extended frame 1×1 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: implemented, unverified; macros: not implemented; polling: implemented, unverified; remap: not implemented; zones: implemented, unverified |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_ULTIMATE_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperUltimateWired (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: viper_ultimate_wired_device (RAZER_VIPER_ULTIMATE_WIRED_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_VIPER_ULTIMATE_WIRED_PID (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_ULTIMATE_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperUltimateWireless (GPL-2.0 (facts only, no code))
- OpenRGB Controllers/RazerController/RazerDevices.cpp: viper_ultimate_wireless_device (RAZER_VIPER_ULTIMATE_WIRELESS_PID) (GPL-2.0 (facts only, no code))
- OpenRGB RazerControllerDetect.cpp: REGISTER_HID_DETECTOR for RAZER_VIPER_ULTIMATE_WIRELESS_PID (GPL-2.0 (facts only, no code))
- https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp (GPL-2.0 (facts only, no code))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Viper V2 Pro

| | |
|---|---|
| Database id | `razer-viper-v2-pro` |
| Kind | Mouse |
| USB ids | `1532:00A5` Wired; `1532:00A6` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_V2_PRO_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperV2ProWired (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_V2_PRO_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperV2ProWireless (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-viper-v2-pro (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Viper V3 HyperSpeed

| | |
|---|---|
| Database id | `razer-viper-v3-hyperspeed` |
| Kind | Mouse |
| USB ids | `1532:00B8` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_V3_HYPERSPEED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperV3HyperSpeed (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-viper-v3-hyperspeed (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Viper V3 Pro

| | |
|---|---|
| Database id | `razer-viper-v3-pro` |
| Kind | Mouse |
| USB ids | `1532:00C0` Wired; `1532:00C1` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_V3_PRO_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperV3ProWired (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_V3_PRO_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperV3ProWireless (GPL-2.0 (facts only, no code))
- https://www.mousespecs.org/razer-viper-v3-pro (Public page (facts only))
- https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/mouse.py (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Viper V3 Pro SE

| | |
|---|---|
| Database id | `razer-viper-v3-pro-se` |
| Kind | Mouse |
| USB ids | `1532:00DE` Wired; `1532:00DF` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_V3_PRO_SE_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperV3ProSEWired (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_V3_PRO_SE_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperV3ProSEWireless (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

## Razer Viper V4 Pro

| | |
|---|---|
| Database id | `razer-viper-v4-pro` |
| Kind | Mouse |
| USB ids | `1532:00E5` Wired; `1532:00E6` Receiver |
| Protocol | Razer 90-byte report, transaction id 0x1F, no frame 1×0 |
| Capabilities | battery: implemented, unverified; dpi: implemented, unverified; dpi_stages: not implemented; lighting: hardware cannot; macros: not implemented; polling: implemented, unverified; remap: not implemented |
| Drawing | Approximate |
| Verification | Implemented, unverified |

Known limitations:

- Button remapping and macros are not implemented yet.
- The drawing is a generic outline: this model's dimensions have not been researched yet.

Sources:

- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_V4_PRO_WIRED (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperV4ProWired (GPL-2.0 (facts only, no code))
- openrazer driver/razermouse_driver.c: USB_DEVICE_ID_RAZER_VIPER_V4_PRO_WIRELESS (razer_attr_* switch cases, probe) (GPL-2.0 (facts only, no code))
- openrazer daemon/openrazer_daemon/hardware/mouse.py: class RazerViperV4ProWireless (GPL-2.0 (facts only, no code))
- research/devices/razer-protocol.md (Peripheral Studio research)

