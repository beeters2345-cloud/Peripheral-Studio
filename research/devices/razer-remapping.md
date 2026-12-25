# Razer mouse buttons, on-board memory and settings

What is known, how well, and from where. Used by `crates/ps-remap` (`src/models.json`, `src/protocol.rs`).
Facts only: no code from the projects below is in this repository.

**Nothing here has been written to a real mouse by Peripheral Studio yet.** The Naga Pro commands were
captured from Razer Synapse on an owner's mouse, which is "protocol verified", not "hardware verified".

## Evidence classes

| Class | Meaning | In the app |
|---|---|---|
| Hardware verified | Peripheral Studio did it on a real unit and the result was seen | on |
| Protocol verified | Captured from Synapse, or published from tests on this exact model | on, after the owner assigns something |
| Simulation tested | Only against the simulated mouse | not used for a released model |
| Experimental | Known on relatives, or one unconfirmed report | off until the owner allows the model |
| Unsupported | No description found, or known not to work | never sent |

## Transport

90-byte feature report (91 with report id 0) on the collection with usage page 1, usage 2. Transaction id 0x1F on
current models. Status, class, command and checksum of every answer are compared with the request.
Over Bluetooth these mice expose no known configuration channel, so nothing is sent there. Repeated feature report
requests over Bluetooth are reported to upset some models.

## Commands

| Command | Use | Read back |
|---|---|---|
| `02/84` | list of button ids the mouse has | – |
| `02/8C`, `02/0C` | read, write one button: `[slot, button, layer, class, length, data x5]` | yes, after every write |
| `05/84` | active on-board slot | – |
| `00/B9` | side plate: 0 none, 1 two, 3 twelve, 4 six buttons | – |
| `00/82` | serial number of the unit | – |
| `04/86`, `04/06` | sensitivity stages | yes |
| `00/8E`, `00/0E` | polling rate per slot | yes |
| `07/83`, `07/03` and `07/81`, `07/01` | sleep timer, low battery level | yes |

Slot 0 is the working copy: it acts at once and is lost with power or on a slot change. Slots 1 to 5 are flash.
Layer 0 is normal, layer 1 is what Razer calls Hypershift.

**Never sent:** `00/04` device mode, `00/0B` factory and pairing reset, `05/02` and `05/03` create and delete slots, `06/0A`
macro storage format, class `10` firmware.

## Button ids

`01` left, `02` right, `03` wheel click, `04` back, `05` forward, `09` / `0A` wheel up / down, `34` / `35` tilt, `0B` / `0C` sensitivity,
`0E` profile button (underside), `40`–`4B` twelve-button grid, `50`–`55` six-button plate.

- The older note that `50`–`55` belong to the two-button plate was a guess from the capture and is wrong: that plate uses `04` and `05`.
- Twelve-button grid from the left side, front of the mouse to the left: 3 6 9 12 / 2 5 8 11 / 1 4 7 10.
- The physical order of `50`–`55` on the six-button plate is **not confirmed**. The app says so next to the drawing.

## Side plate of the Naga Pro

`00/B9` comes from a pull request to Renari/naga-synapse and was reported working on an original Naga Pro (firmware 1.0,
cable and receiver). The owner's mouse here has firmware 2.02, where it is unconfirmed. An unknown answer counts as "not reported",
and the manual choice always wins.

## Identity

- USB descriptors of the Naga Pro carry an all-zero serial number, so they identify nothing. `00/82` returns the unit's own; whether it is the same over
  cable and receiver is checked by comparison, never assumed. Without a match the owner is asked.
- Bluetooth uses vendor id `068E` with product `0092`. It is recognised by id and name together.
- A receiver that answers with "no device" is a receiver, not a mouse.

## No software fallback for other mice

Windows can tell which device an input came from (Raw Input) but offers a normal program no way to stop that one input.
Hooks can stop input but do not know the device, so a Naga's "1" and the keyboard's "1" would both change. A filter driver could do both; this project does
not install drivers. Mice without on-board assignment are therefore shown as unsupported.
Programs are started this way instead: the mouse itself is told to send F13 to F24, and Raw Input confirms that the key came from that mouse.

## Models

<!-- models -->
| Model | USB ids | Buttons: cable | Buttons: receiver | Buttons: Bluetooth | Controls | On-board settings | Sources |
|---|---|---|---|---|---|---|---|
| Naga Pro | 008F wired, 0090 receiver | protocol verified | protocol verified | unsupported | 30 (three plates) | dpi stages, sleep, low battery, polling | Synapse capture on an owner's mouse; A1mAssist/OpenSynapse; jagbhandal/keyzer; openrazer |
| Naga V2 Pro | 00A7 wired, 00A8 receiver | protocol verified | protocol verified | unsupported | 30 (three plates) | dpi stages, sleep, low battery, polling | A1mAssist/OpenSynapse; rom4ster/RazerNagaProV2Control; OpenMouse-Project/mouse-protocol; openrazer |
| Naga Pro V3 | 00E7 wired, 00E8 receiver | experimental | experimental | unsupported | 31 | – | A1mAssist/OpenSynapse |
| Naga V2 HyperSpeed | 00B4 receiver | – | protocol verified | unsupported | 21 | dpi stages, sleep, low battery | Zer0codestuff/OpenNaga; A1mAssist/OpenSynapse; OpenMouse-Project/mouse-protocol; openrazer |
| Naga Left-Handed Edition 2020 | 008D wired | protocol verified | – | – | 22 | – | khaosdoctor/opensynapse; A1mAssist/OpenSynapse |
| Naga Trinity | 0067 wired | experimental | – | – | 30 | – | khaosdoctor/opensynapse; A1mAssist/OpenSynapse |
| Naga Classic | 0093 wired | experimental | – | – | 30 | – | khaosdoctor/opensynapse; A1mAssist/OpenSynapse |
| Naga X | 0096 wired | experimental | – | – | 18 | dpi stages | A1mAssist/OpenSynapse; OpenMouse-Project/mouse-protocol; openrazer |
| Basilisk V3 | 0099 wired | protocol verified | – | – | 13 | dpi stages | geezmolycos/razerqdhid; OpenMouse-Project/mouse-protocol; openrazer |
| Basilisk V3 35K | 00CB wired | experimental | – | – | 13 | dpi stages | OpenMouse-Project/mouse-protocol; openrazer |
| Basilisk V3 Pro | 00AA wired, 00AB receiver, 00AC bluetooth | protocol verified | protocol verified | unsupported | 13 | dpi stages, sleep, low battery | bhattyash32/razer-basilisk-v3-pro; OpenMouse-Project/mouse-protocol; openrazer |
| Basilisk V3 Pro 35K | 00CC wired, 00CD receiver | experimental | experimental | – | 13 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Basilisk V3 Pro 35K Phantom Green Edition | 00D6 wired, 00D7 receiver, 00D8 bluetooth | experimental | experimental | unsupported | 13 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Basilisk V4 Pro | 00E2 wired, 00E3 receiver | protocol verified | protocol verified | – | 14 | – | OpenMouse-Project/mouse-protocol |
| Basilisk Ultimate | 0086 wired, 0088 receiver | protocol verified | protocol verified | – | 13 | sleep, low battery | openrazer issue 2845; openrazer |
| Basilisk V2 | 0085 wired | experimental | – | – | 13 | – | OpenMouse-Project/mouse-protocol |
| Basilisk | 0064 wired | experimental | – | – | 13 | – | OpenMouse-Project/mouse-protocol |
| Basilisk X HyperSpeed | 0083 receiver | – | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Basilisk V3 X HyperSpeed | 00B9 receiver | – | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Basilisk Mobile | 00D3 wired, 00D4 receiver | experimental | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Viper V3 HyperSpeed | 00B8 receiver | – | protocol verified | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Viper V3 Pro | 00C0 wired, 00C1 receiver | protocol verified | protocol verified | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Viper V3 Pro SE | 00DE wired, 00DF receiver | experimental | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Viper Mini | 008A wired | protocol verified | – | – | 8 | dpi stages | OpenMouse-Project/mouse-protocol; openrazer |
| DeathAdder V3 Pro | 00B6 wired, 00B7 receiver | protocol verified | protocol verified | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| DeathAdder V3 Pro | 00C2 wired, 00C3 receiver | experimental | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| DeathAdder V4 Pro | 00BE wired, 00BF receiver | experimental | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Viper V2 Pro | 00A5 wired, 00A6 receiver | experimental | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Viper Ultimate | 007A wired, 007B receiver | experimental | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Viper | 0078 wired | experimental | – | – | 8 | dpi stages | OpenMouse-Project/mouse-protocol; openrazer |
| Viper 8KHz | 0091 wired | experimental | – | – | 8 | dpi stages | OpenMouse-Project/mouse-protocol; openrazer |
| Viper V4 Pro | 00E5 wired, 00E6 receiver | experimental | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| DeathAdder V2 | 0084 wired | experimental | – | – | 8 | – | OpenMouse-Project/mouse-protocol |
| DeathAdder V2 Pro | 007C wired, 007D receiver | experimental | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| DeathAdder V2 Mini | 008C wired | experimental | – | – | 8 | dpi stages | OpenMouse-Project/mouse-protocol; openrazer |
| DeathAdder V2 X HyperSpeed | 009C receiver | – | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| DeathAdder V3 | 00B2 wired | experimental | – | – | 8 | dpi stages | OpenMouse-Project/mouse-protocol; openrazer |
| DeathAdder V3 HyperSpeed | 00C4 wired, 00C5 receiver | experimental | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Cobra Pro | 00AF wired, 00B0 receiver | experimental | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Cobra | 00A3 wired | experimental | – | – | 8 | dpi stages | OpenMouse-Project/mouse-protocol; openrazer |
| Cobra HyperSpeed | 00DA wired, 00DB receiver | experimental | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Orochi V2 | 0094 receiver, 0095 bluetooth | – | experimental | unsupported | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |
| Orochi V2 2026 | 00E0 receiver | – | experimental | – | 8 | dpi stages, sleep, low battery | OpenMouse-Project/mouse-protocol; openrazer |

No confirmed button commands (49): Abyssus 1800, Abyssus 2000, Abyssus 2014, Abyssus Elite (D.Va Edition), Abyssus Essential, Abyssus V2, Atheris, Basilisk Essential, DeathAdder 1800, DeathAdder 2000, DeathAdder 2013, DeathAdder 3.5G, DeathAdder 3500, DeathAdder Chroma, DeathAdder Elite, DeathAdder Essential, DeathAdder Essential (2021), DeathAdder Essential (White Edition), DeathAdder V2 Lite, Diamondback Chroma, Imperator 2012, Lancehead, Lancehead Tournament Edition, Lancehead Wireless, Mamba, Mamba 2012, Mamba Elite, Mamba Hyperflux, Mamba Tournament Edition, Mamba Wireless, Naga, Naga 2012, Naga 2014, Naga Chroma, Naga Epic, Naga Epic Chroma, Naga Hex, Naga Hex (Red), Naga Hex V2, Orochi, Orochi 2011, Orochi 2013, Ouroboros, Pro Click, Pro Click Mini, Pro Click V2, Pro Click V2 Vertical Edition, Taipan, Viper Mini Signature Edition.
<!-- /models -->

## Sources

| Project | Licence | Used for |
|---|---|---|
| Own captures (`research/hid/2026-12-11_synapse_chroma_naga_writes.json`) | – | Naga Pro writes over the cable |
| [openrazer](https://github.com/openrazer/openrazer), [issue 2845](https://github.com/openrazer/openrazer/issues/2845) | GPL-2.0-or-later | ids, settings commands, button report |
| [khaosdoctor/opensynapse](https://github.com/khaosdoctor/opensynapse) | GPL-2.0 | button command, assignment classes |
| [jagbhandal/keyzer](https://github.com/jagbhandal/keyzer) | MIT | Naga assignments |
| [rom4ster/RazerNagaProV2Control](https://github.com/rom4ster/RazerNagaProV2Control) | none stated for its own code | Naga V2 Pro |
| [geezmolycos/razerqdhid](https://github.com/geezmolycos/razerqdhid) | MIT | command overview, on-board slots |
| [bhattyash32/razer-basilisk-v3-pro](https://github.com/bhattyash32/razer-basilisk-v3-pro) | none stated | Basilisk V3 Pro |
| OpenMouse-Project/mouse-protocol | AGPL-3.0 | button and settings facts for many models |
| A1mAssist/OpenSynapse | none stated | button tables |
| Zer0codestuff/OpenNaga | MIT | grid geometry, Naga V2 HyperSpeed |
| Renari/naga-synapse | GPL | side plate report |
| [libratbag](https://github.com/libratbag/libratbag), [piper](https://github.com/libratbag/piper), [ckb-next](https://github.com/ckb-next/ckb-next), OpenRGB | MIT, GPL-2.0 | checked; no Razer button protocol |

The per-model column names the source of each entry.
