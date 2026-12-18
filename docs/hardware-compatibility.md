# Hardware compatibility

<!-- Generated from crates/ps-devices/devices/*.json by `cargo test -p ps-devices` with UPDATE_DOCS=1. Do not edit by hand. -->

**Verified** means implemented and tested on a physical device. **Implemented, unverified** means built from documented protocols (vendor captures, or facts from open-source projects, used without copying their code) and covered by automated tests, but not yet tested on the device. **Detection only** means Peripheral Studio recognises and draws the device but sends it nothing. **Unsupported** means there is not enough reliable information to control it safely.

Nothing is sent to an unverified device until you turn on **Sync** for it (Settings → Hardware tests). Live lighting is always volatile: nothing is written to the device's memory.

## Summary

| Status | Products |
|---|---|
| Verified | 3 |
| Implemented, unverified | 121 |
| Partial support | 34 |
| Detection only | 12 |
| Unsupported | 0 |
| **Total researched** | **170** |

Of these, 19 have **no controllable lighting** in hardware (their Lighting column reads "No (hardware)"); Peripheral Studio shows them no lighting controls.

## Keyboards

| Device | Status | Connections | USB ids | Lighting | Zones / keys | DPI | Polling | Battery | Remap | Drawing |
|---|---|---|---|---|---|---|---|---|---|---|
| AULA F75 | Verified | Wired, Receiver, Bluetooth | `258A:010C` `3554:FA09` `3554:FA07` `3554:FA08` | Verified | – | – | – | Not yet | Not yet | Checked against references |
| ASUS TUF Gaming A14 keyboard (FA401) | Verified | Wired | `0B05:19B6` | Verified | – | – | – | – | – | Checked against references |
| Razer BlackWidow 2019 | Implemented, unverified | Wired | `1532:0241` | Unverified | 105 keys | – | – | – | – | Approximate |
| Razer BlackWidow Chroma | Implemented, unverified | Wired | `1532:0203` | Unverified | 110 keys | – | – | – | – | Approximate |
| Razer BlackWidow Chroma Tournament Edition | Implemented, unverified | Wired | `1532:0209` | Unverified | 88 keys | – | – | – | – | Approximate |
| Razer BlackWidow Chroma V2 | Implemented, unverified | Wired | `1532:0221` | Unverified | 110 keys | – | – | – | – | Approximate |
| Razer BlackWidow Elite | Implemented, unverified | Wired | `1532:0228` | Unverified | 109 keys | – | – | – | – | Approximate |
| Razer BlackWidow V3 | Implemented, unverified | Wired | `1532:024E` | Unverified | 105 keys | – | – | – | – | Approximate |
| Razer BlackWidow V3 Mini (Wired) | Implemented, unverified | Wired | `1532:0258` | Unverified | 67 keys | – | – | – | – | Approximate |
| Razer BlackWidow V3 Mini (Wireless) | Implemented, unverified | Receiver | `1532:0271` | Unverified | 67 keys | – | – | – | – | Approximate |
| Razer BlackWidow V3 Pro (Wired) | Implemented, unverified | Wired | `1532:025A` | Unverified | 109 keys | – | – | – | – | Approximate |
| Razer BlackWidow V3 Pro (Wireless) | Implemented, unverified | Receiver | `1532:025C` | Unverified | 109 keys | – | – | – | – | Approximate |
| Razer BlackWidow V3 TKL | Implemented, unverified | Wired | `1532:0A24` | Unverified | 87 keys | – | – | – | – | Approximate |
| Razer BlackWidow V4 | Implemented, unverified | Wired | `1532:0287` | Unverified | 132 keys | – | – | – | – | Approximate |
| Razer BlackWidow V4 75% (Wired) | Implemented, unverified | Wired | `1532:02A5` | Unverified | 97 keys | – | – | – | – | Approximate |
| Razer BlackWidow V4 Low Profile TKL (Wired) | Implemented, unverified | Wired | `1532:02D4` | Unverified | 87 keys | – | – | – | – | Approximate |
| Razer BlackWidow V4 Low Profile TKL (Wireless) | Implemented, unverified | Receiver | `1532:02D2` | Unverified | 87 keys | – | – | – | – | Approximate |
| Razer BlackWidow V4 Pro | Implemented, unverified | Wired | `1532:028D` | Unverified | 152 keys | – | – | – | – | Approximate |
| Razer BlackWidow V4 Pro 75% (Wired) | Implemented, unverified | Wired | `1532:02B3` | Unverified | 97 keys | – | – | – | – | Approximate |
| Razer BlackWidow V4 Pro 75% (Wireless) | Implemented, unverified | Receiver | `1532:02B4` | Unverified | 97 keys | – | – | – | – | Approximate |
| Razer BlackWidow V4 TKL (Wired) | Implemented, unverified | Wired | `1532:02D7` | Unverified | 87 keys | – | – | – | – | Approximate |
| Razer BlackWidow V4 TKL (Wireless) | Implemented, unverified | Receiver | `1532:02D5` | Unverified | 87 keys | – | – | – | – | Approximate |
| Razer BlackWidow V4 X | Implemented, unverified | Wired | `1532:0293` | Unverified | 110 keys | – | – | – | – | Approximate |
| Razer BlackWidow X Chroma | Implemented, unverified | Wired | `1532:0216` | Unverified | 105 keys | – | – | – | – | Approximate |
| Razer BlackWidow X Chroma Tournament Edition | Implemented, unverified | Wired | `1532:021A` | Unverified | 88 keys | – | – | – | – | Approximate |
| Razer Cynosa Chroma | Implemented, unverified | Wired | `1532:022A` | Unverified | 105 keys | – | – | – | – | Approximate |
| Razer Cynosa Lite | Implemented, unverified | Wired | `1532:023F` | Unverified | 1 keys | – | – | – | – | Approximate |
| Razer Cynosa V2 | Implemented, unverified | Wired | `1532:025E` | Unverified | 110 keys | – | – | – | – | Approximate |
| Razer DeathStalker Chroma | Implemented, unverified | Wired | `1532:0204` | Unverified | 12 keys | – | – | – | – | Approximate |
| Razer DeathStalker V2 | Implemented, unverified | Wired | `1532:0295` | Unverified | 104 keys | – | – | – | – | Approximate |
| Razer DeathStalker V2 Pro (Wired) | Implemented, unverified | Wired | `1532:0292` | Unverified | 104 keys | – | – | – | – | Approximate |
| Razer DeathStalker V2 Pro (Wireless) | Implemented, unverified | Receiver | `1532:0290` | Unverified | 104 keys | – | – | – | – | Approximate |
| Razer DeathStalker V2 Pro TKL (Wired) | Implemented, unverified | Wired | `1532:0298` | Unverified | 87 keys | – | – | – | – | Approximate |
| Razer DeathStalker V2 Pro TKL (Wireless) | Implemented, unverified | Receiver | `1532:0296` | Unverified | 87 keys | – | – | – | – | Approximate |
| Razer Huntsman | Implemented, unverified | Wired | `1532:0227` | Unverified | 104 keys | – | – | – | – | Approximate |
| Razer Huntsman Elite | Implemented, unverified | Wired | `1532:0226` | Unverified | 174 keys | – | – | – | – | Approximate |
| Razer Huntsman Mini | Implemented, unverified | Wired | `1532:0257` | Unverified | 61 keys | – | – | – | – | Approximate |
| Razer Huntsman Mini Analog | Implemented, unverified | Wired | `1532:0282` | Unverified | 61 keys | – | – | – | – | Approximate |
| Razer Huntsman Tournament Edition | Implemented, unverified | Wired | `1532:0243` | Unverified | 87 keys | – | – | – | – | Approximate |
| Razer Huntsman V2 | Implemented, unverified | Wired | `1532:026C` | Unverified | 108 keys | – | – | – | – | Approximate |
| Razer Huntsman V2 Analog | Implemented, unverified | Wired | `1532:0266` | Unverified | 174 keys | – | – | – | – | Approximate |
| Razer Huntsman V2 TKL | Implemented, unverified | Wired | `1532:026B` | Unverified | 87 keys | – | – | – | – | Approximate |
| Razer Huntsman V3 Pro | Implemented, unverified | Wired | `1532:02A6` | Unverified | 106 keys | – | – | – | – | Approximate |
| Razer Huntsman V3 Pro TKL White | Implemented, unverified | Wired | `1532:02A7` | Unverified | 90 keys | – | – | – | – | Approximate |
| Razer Ornata Chroma | Implemented, unverified | Wired | `1532:021E` | Unverified | 104 keys | – | – | – | – | Approximate |
| Razer Ornata Chroma V2 | Implemented, unverified | Wired | `1532:025D` | Unverified | 108 keys | – | – | – | – | Approximate |
| Razer Ornata V3 | Implemented, unverified | Wired | `1532:028F` | Unverified | 10 keys | – | – | – | – | Approximate |
| Razer Ornata V3 TKL | Implemented, unverified | Wired | `1532:02A3` | Unverified | 8 keys | – | – | – | – | Approximate |
| Razer Ornata V3 X | Implemented, unverified | Wired | `1532:0294` | Unverified | 1 keys | – | – | – | – | Approximate |
| Razer Ornata V3 X Rev2 | Implemented, unverified | Wired | `1532:02A2` | Unverified | 1 keys | – | – | – | – | Approximate |
| Razer Ornata V3 rev2 | Implemented, unverified | Wired | `1532:02A1` | Unverified | 10 keys | – | – | – | – | Approximate |
| Razer Tartarus Pro | Implemented, unverified | Wired | `1532:0244` | Unverified | 21 keys | – | – | – | – | Approximate |
| Razer Tartarus V2 | Implemented, unverified | Wired | `1532:022B` | Unverified | 21 keys | – | – | – | – | Approximate |
| Razer BlackWidow Chroma Overwatch | Partial support | Wired | `1532:0211` | Unverified | 132 keys | – | – | – | – | Approximate |
| Razer Huntsman V3 HE Magnetic Mini | Partial support | Wired | `1532:02E4` | Unverified | 132 keys | – | – | – | – | Approximate |
| AULA F108 | Detection only | Wired, Receiver | `258A:010C` `3554:FA09` | Not yet | 108 keys | – | – | – | – | Checked against references |
| AULA F108 Pro | Detection only | Wired | `0C45:800A` | Not yet | 104 keys | – | – | – | – | Checked against references |
| AULA F75 Max | Detection only | Wired | `0C45:800A` | Not yet | 80 keys | – | – | – | – | Checked against references |
| AULA F87 | Detection only | Wired, Receiver | `258A:010C` `3554:FA09` | Not yet | 87 keys | – | – | – | – | Checked against references |
| AULA F87 Pro | Detection only | Wired, Receiver | `258A:010C` `3554:FA09` | Not yet | 87 keys | – | – | – | – | Checked against references |
| AULA F98 Pro | Detection only | Wired | `0C45:800A` | Not yet | 95 keys | – | – | – | – | Checked against references |
| AULA F99 | Detection only | Wired, Receiver | `258A:010C` `3554:FA09` | Not yet | 99 keys | – | – | – | – | Approximate |
| AULA F99 Pro | Detection only | Wired, Receiver | `258A:010C` `3554:FA09` | Not yet | 99 keys | – | – | – | – | Approximate |
| AULA H108 | Detection only | Wired, Receiver | `258A:010C` `3554:FA09` | Not yet | 108 keys | – | – | – | – | Checked against references |
| AULA S75 Pro | Detection only | Wired, Receiver | `0C45:800A` `0C45:FEFE` | Not yet | 80 keys | – | – | – | – | Checked against references |

### Keyboards: limitations

- **AULA F75**: Lighting control over the cable only. The wired USB id 258A:010C is a generic Sinowealth id: the keyboard is confirmed by a read-only identity query before anything is sent.
- **ASUS TUF Gaming A14 keyboard (FA401)**: White backlight only, four physical levels: no colours and no per-key control.
- **Razer BlackWidow 2019**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow Chroma**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow Chroma Tournament Edition**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow Chroma V2**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow Elite**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V3**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Keys that OpenRGB's map gives no LED (Alt, Space) are drawn unlit. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V3 Mini (Wired)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Keys that OpenRGB's map gives no LED (Menu) are drawn unlit. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V3 Mini (Wireless)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Keys that OpenRGB's map gives no LED (Menu) are drawn unlit. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V3 Pro (Wired)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V3 Pro (Wireless)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V3 TKL**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V4**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ. Firmware revisions put the control report on different interfaces; Peripheral Studio tries each one OpenRGB lists.
- **Razer BlackWidow V4 75% (Wired)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Keys that OpenRGB's map gives no LED (Menu) are drawn unlit. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V4 Low Profile TKL (Wired)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V4 Low Profile TKL (Wireless)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V4 Pro**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ. Firmware revisions put the control report on different interfaces; Peripheral Studio tries each one OpenRGB lists.
- **Razer BlackWidow V4 Pro 75% (Wired)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Keys that OpenRGB's map gives no LED (Menu) are drawn unlit. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V4 Pro 75% (Wireless)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Keys that OpenRGB's map gives no LED (Menu) are drawn unlit. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V4 TKL (Wired)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V4 TKL (Wireless)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow V4 X**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow X Chroma**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow X Chroma Tournament Edition**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Cynosa Chroma**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Cynosa Lite**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Cynosa V2**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer DeathStalker Chroma**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer DeathStalker V2**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer DeathStalker V2 Pro (Wired)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer DeathStalker V2 Pro (Wireless)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer DeathStalker V2 Pro TKL (Wired)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Keys that OpenRGB's map gives no LED (Pause, PrtSc, ScrLk) are drawn unlit. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer DeathStalker V2 Pro TKL (Wireless)**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Keys that OpenRGB's map gives no LED (Pause, PrtSc, ScrLk) are drawn unlit. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Huntsman**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Huntsman Elite**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Huntsman Mini**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Huntsman Mini Analog**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Huntsman Tournament Edition**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Huntsman V2**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Huntsman V2 Analog**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Huntsman V2 TKL**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Huntsman V3 Pro**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Keys that OpenRGB's map gives no LED (→) are drawn unlit. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Huntsman V3 Pro TKL White**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Keys that OpenRGB's map gives no LED (Pause, PrtSc, ScrLk) are drawn unlit. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Ornata Chroma**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Ornata Chroma V2**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. Key positions follow the standard ANSI arrangement and OpenRGB's map of which LED each key uses; the drawing has not been checked against photos of this model. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Ornata V3**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Ornata V3 TKL**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Ornata V3 X**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Ornata V3 X Rev2**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Ornata V3 rev2**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. This keyboard is lit in wide zones; the drawing divides the board evenly from left to right, which has not been checked against the real zone boundaries. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Tartarus Pro**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. The keypad is drawn as a grid of its lit positions, not as its real shape. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Tartarus V2**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. The keypad is drawn as a grid of its lit positions, not as its real shape. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer BlackWidow Chroma Overwatch**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. OpenRGB has no key map for this model, so its lit positions are drawn as a plain grid in frame order. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **Razer Huntsman V3 HE Magnetic Mini**: Not yet tested on this keyboard: Peripheral Studio sends it nothing until you turn on Sync for it. OpenRGB has no key map for this model, so its lit positions are drawn as a plain grid in frame order. Only the US ANSI arrangement is drawn; ISO and other regional boards light the same positions but some key labels differ.
- **AULA F108**: Uses the same configuration protocol family as the AULA F75 (feature report 6) and the same USB ids. Peripheral Studio tells it apart by the model id in the keyboard's read-only identity reply, but its per-key LED map has not been verified, so nothing is sent to it yet. Lighting is not controlled yet. This model shares the F75's report format, but its lighting settings block is laid out differently: the official app finds the effect fields by searching for a marker and model-specific arithmetic, and no public source documents those offsets or a verified per-key write for it. Peripheral Studio will not guess them, because a wrong write would change the keyboard's stored settings. Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project).
- **AULA F108 Pro**: Recognised by its USB ids and product string only. It uses a SONiX controller with 64-byte reports; the public research has encoders for parts of it but no verified way to send them (the read and write page counts disagree), so Peripheral Studio sends it nothing. Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project).
- **AULA F75 Max**: The F75 Max uses a SONiX controller and a 64-byte report protocol, not the F75's: Peripheral Studio recognises and draws it but sends it nothing. Only the wired connection is recognised. Its 2.4 GHz dongle reports an Apple keyboard id (05AC:024F) and is deliberately not matched. Only the ANSI layout is drawn; an ISO version has not been documented.
- **AULA F87**: Uses the same configuration protocol family as the AULA F75 (feature report 6) and the same USB ids. Peripheral Studio tells it apart by the model id in the keyboard's read-only identity reply, but its per-key LED map has not been verified, so nothing is sent to it yet. Lighting is not controlled yet. This model shares the F75's report format, but its lighting settings block is laid out differently: the official app finds the effect fields by searching for a marker and model-specific arithmetic, and no public source documents those offsets or a verified per-key write for it. Peripheral Studio will not guess them, because a wrong write would change the keyboard's stored settings. Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project).
- **AULA F87 Pro**: Uses the same configuration protocol family as the AULA F75 (feature report 6) and the same USB ids. Peripheral Studio tells it apart by the model id in the keyboard's read-only identity reply, but its per-key LED map has not been verified, so nothing is sent to it yet. Lighting is not controlled yet. This model shares the F75's report format, but its lighting settings block is laid out differently: the official app finds the effect fields by searching for a marker and model-specific arithmetic, and no public source documents those offsets or a verified per-key write for it. Peripheral Studio will not guess them, because a wrong write would change the keyboard's stored settings. Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project).
- **AULA F98 Pro**: Recognised by its USB ids and product string only. It uses a SONiX controller with 64-byte reports; the public research has encoders for parts of it but no verified way to send them (the read and write page counts disagree), so Peripheral Studio sends it nothing. Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project).
- **AULA F99**: Uses the same configuration protocol family as the AULA F75 (feature report 6) and the same USB ids. Peripheral Studio tells it apart by the model id in the keyboard's read-only identity reply, but its per-key LED map has not been verified, so nothing is sent to it yet. Lighting is not controlled yet. This model shares the F75's report format, but its lighting settings block is laid out differently: the official app finds the effect fields by searching for a marker and model-specific arithmetic, and no public source documents those offsets or a verified per-key write for it. Peripheral Studio will not guess them, because a wrong write would change the keyboard's stored settings. The drawing follows the key arrangement in OpenRGB's AULA F99 layout (facts only); key sizes are standard and not measured from photos. The knob is not drawn because its position is not documented.
- **AULA F99 Pro**: Uses the same configuration protocol family as the AULA F75 (feature report 6) and the same USB ids. Peripheral Studio tells it apart by the model id in the keyboard's read-only identity reply, but its per-key LED map has not been verified, so nothing is sent to it yet. Lighting is not controlled yet. This model shares the F75's report format, but its lighting settings block is laid out differently: the official app finds the effect fields by searching for a marker and model-specific arithmetic, and no public source documents those offsets or a verified per-key write for it. Peripheral Studio will not guess them, because a wrong write would change the keyboard's stored settings. The drawing follows the key arrangement in OpenRGB's AULA F99 layout (facts only); key sizes are standard and not measured from photos. The knob is not drawn because its position is not documented.
- **AULA H108**: Uses the same configuration protocol family as the AULA F75 (feature report 6) and the same USB ids. Peripheral Studio tells it apart by the model id in the keyboard's read-only identity reply, but its per-key LED map has not been verified, so nothing is sent to it yet. Lighting is not controlled yet. This model shares the F75's report format, but its lighting settings block is laid out differently: the official app finds the effect fields by searching for a marker and model-specific arithmetic, and no public source documents those offsets or a verified per-key write for it. Peripheral Studio will not guess them, because a wrong write would change the keyboard's stored settings. Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project).
- **AULA S75 Pro**: Recognised by its USB ids and product string only. It uses a SONiX controller with 64-byte reports; the public research has encoders for parts of it but no verified way to send them (the read and write page counts disagree), so Peripheral Studio sends it nothing. Key positions and sizes come from the official AULA app's layout file for this model (recorded by the MIT-licensed aula-studio project).

## Mice

| Device | Status | Connections | USB ids | Lighting | Zones / keys | DPI | Polling | Battery | Remap | Drawing |
|---|---|---|---|---|---|---|---|---|---|---|
| Razer Naga Pro | Verified | Wired, Receiver | `1532:008F` `1532:0090` | Verified | None | Not yet | Not yet | Unverified | Not yet | Checked against references |
| Razer Abyssus Elite (D.Va Edition) | Implemented, unverified | Wired | `1532:006A` | Unverified | 1 (Logo) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Abyssus Essential | Implemented, unverified | Wired | `1532:006B` | Unverified | 1 (Logo) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Atheris | Implemented, unverified | Receiver | `1532:0062` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Basilisk | Implemented, unverified | Wired | `1532:0064` | Unverified | 2 (Logo, Scroll wheel) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Basilisk Essential | Implemented, unverified | Wired | `1532:0065` | Unverified | 1 (Logo) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Basilisk Ultimate | Implemented, unverified | Wired, Receiver | `1532:0086` `1532:0088` | Unverified | 14 (Scroll wheel, Logo, Left strip 1, Left strip 2, Left strip 3, Left strip 4, Left strip 5, Left strip 6, Left strip 7, Left strip 8, Right strip 1, Right strip 2, Right strip 3, Right strip 4) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Basilisk V2 | Implemented, unverified | Wired | `1532:0085` | Unverified | 2 (Scroll wheel, Logo) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Basilisk V3 | Implemented, unverified | Wired | `1532:0099` | Unverified | 11 (Logo, Scroll wheel, Underglow 1, Underglow 2, Underglow 3, Underglow 4, Underglow 5, Underglow 6, Underglow 7, Underglow 8, Underglow 9) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Basilisk V3 Pro | Implemented, unverified | Wired, Receiver, Bluetooth | `1532:00AA` `1532:00AB` `1532:00AC` | Unverified | 13 (Scroll wheel, Logo, Underglow 1, Underglow 2, Underglow 3, Underglow 4, Underglow 5, Underglow 6, Underglow 7, Underglow 8, Underglow 9, Underglow 10, Underglow 11) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Basilisk V3 Pro 35K | Implemented, unverified | Wired, Receiver | `1532:00CC` `1532:00CD` | Unverified | 13 (Logo, Scroll wheel, Underglow 1, Underglow 2, Underglow 3, Underglow 4, Underglow 5, Underglow 6, Underglow 7, Underglow 8, Underglow 9, Underglow 10, Underglow 11) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Basilisk V3 X HyperSpeed | Implemented, unverified | Receiver | `1532:00B9` | Unverified | 1 (Scroll wheel) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Basilisk V4 Pro | Implemented, unverified | Wired, Receiver | `1532:00E2` `1532:00E3` | Unverified | 7 (Logo, Scroll wheel, Underglow 1, Underglow 2, Underglow 3, Underglow 4, Underglow 5) | – | – | – | Not yet | Approximate |
| Razer Basilisk X HyperSpeed | Implemented, unverified | Receiver | `1532:0083` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Cobra | Implemented, unverified | Wired | `1532:00A3` | Unverified | 1 (Logo) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Cobra Pro | Implemented, unverified | Wired, Receiver | `1532:00AF` `1532:00B0` | Unverified | 11 (Logo, Scroll wheel, Underglow 1, Underglow 2, Underglow 3, Underglow 4, Underglow 5, Underglow 6, Underglow 7, Underglow 8, Underglow 9) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer DeathAdder Chroma | Implemented, unverified | Wired | `1532:0043` | Unverified | 2 (Logo, Scroll wheel) | Unverified | Unverified | – | Not yet | Approximate |
| Razer DeathAdder Elite | Implemented, unverified | Wired | `1532:005C` | Unverified | 2 (Logo, Scroll wheel) | Unverified | Unverified | – | Not yet | Approximate |
| Razer DeathAdder Essential | Implemented, unverified | Wired | `1532:006E` | Unverified | 2 (Logo, Scroll wheel) | Unverified | Unverified | – | Not yet | Approximate |
| Razer DeathAdder Essential (2021) | Implemented, unverified | Wired | `1532:0098` | Unverified | 2 (Logo, Scroll wheel) | Unverified | Unverified | – | Not yet | Approximate |
| Razer DeathAdder Essential (White Edition) | Implemented, unverified | Wired | `1532:0071` | Unverified | 2 (Logo, Scroll wheel) | Unverified | Unverified | – | Not yet | Approximate |
| Razer DeathAdder V2 Lite | Implemented, unverified | Wired | `1532:00A1` | Unverified | 1 (Logo) | Unverified | Unverified | – | Not yet | Approximate |
| Razer DeathAdder V2 Mini | Implemented, unverified | Wired | `1532:008C` | Unverified | 1 (Logo) | Unverified | Unverified | – | Not yet | Approximate |
| Razer DeathAdder V2 Pro | Implemented, unverified | Wired, Receiver | `1532:007C` `1532:007D` | Unverified | 1 (Logo) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer DeathAdder V2 X HyperSpeed | Implemented, unverified | Receiver | `1532:009C` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer DeathAdder V3 | Implemented, unverified | Wired | `1532:00B2` | No (hardware) | None | Unverified | Unverified | – | Not yet | Approximate |
| Razer DeathAdder V3 HyperSpeed | Implemented, unverified | Wired, Receiver | `1532:00C4` `1532:00C5` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer DeathAdder V3 Pro | Implemented, unverified | Wired, Receiver | `1532:00B6` `1532:00B7` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer DeathAdder V3 Pro | Implemented, unverified | Wired, Receiver | `1532:00C2` `1532:00C3` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer DeathAdder V4 Pro | Implemented, unverified | Wired, Receiver | `1532:00BE` `1532:00BF` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Diamondback Chroma | Implemented, unverified | Wired | `1532:004C` | Unverified | 21 (Underglow 1, Underglow 2, Underglow 3, Underglow 4, Underglow 5, Underglow 6, Underglow 7, Underglow 8, Underglow 9, Underglow 10, Underglow 11, Underglow 12, Underglow 13, Underglow 14, Underglow 15, Underglow 16, Underglow 17, Underglow 18, Underglow 19, Logo, Scroll wheel) | Unverified | – | – | Not yet | Approximate |
| Razer Lancehead | Implemented, unverified | Wired, Receiver | `1532:0059` `1532:005A` | Unverified | 16 (Right strip 1, Right strip 2, Right strip 3, Right strip 4, Right strip 5, Right strip 6, Right strip 7, Left strip 1, Left strip 2, Left strip 3, Left strip 4, Left strip 5, Left strip 6, Left strip 7, Logo, Scroll wheel) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Lancehead Tournament Edition | Implemented, unverified | Wired | `1532:0060` | Unverified | 16 (Scroll wheel, Logo, Right strip 1, Right strip 2, Right strip 3, Right strip 4, Right strip 5, Right strip 6, Right strip 7, Left strip 1, Left strip 2, Left strip 3, Left strip 4, Left strip 5, Left strip 6, Left strip 7) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Lancehead Wireless | Implemented, unverified | Wired, Receiver | `1532:0070` `1532:006F` | Unverified | 16 (Right strip 1, Right strip 2, Right strip 3, Right strip 4, Right strip 5, Right strip 6, Right strip 7, Left strip 1, Left strip 2, Left strip 3, Left strip 4, Left strip 5, Left strip 6, Left strip 7, Logo, Scroll wheel) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Mamba | Implemented, unverified | Wired, Receiver | `1532:0044` `1532:0045` | Unverified | 15 (Chroma Zone 1, Chroma Zone 2, Chroma Zone 3, Chroma Zone 4, Chroma Zone 5, Chroma Zone 6, Chroma Zone 7, Chroma Zone 8, Chroma Zone 9, Chroma Zone 10, Chroma Zone 11, Chroma Zone 12, Chroma Zone 13, Chroma Zone 14, Chroma Zone 15) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Mamba 2012 | Implemented, unverified | Wired, Receiver | `1532:0024` `1532:0025` | Unverified | 1 (Scroll wheel) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Mamba Elite | Implemented, unverified | Wired | `1532:006C` | Unverified | 20 (Scroll wheel, Logo, Left strip 1, Left strip 2, Left strip 3, Left strip 4, Left strip 5, Left strip 6, Left strip 7, Left strip 8, Left strip 9, Right strip 1, Right strip 2, Right strip 3, Right strip 4, Right strip 5, Right strip 6, Right strip 7, Right strip 8, Right strip 9) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Mamba Hyperflux | Implemented, unverified | Wired | `1532:0069` | Unverified | 2 (Scroll wheel, Logo) | – | – | – | Not yet | Approximate |
| Razer Mamba Tournament Edition | Implemented, unverified | Wired | `1532:0046` | Unverified | 16 (Left strip 1, Left strip 2, Left strip 3, Left strip 4, Left strip 5, Left strip 6, Left strip 7, Right strip 1, Right strip 2, Right strip 3, Right strip 4, Right strip 5, Right strip 6, Right strip 7, Logo, Scroll wheel) | Unverified | – | – | Not yet | Approximate |
| Razer Naga Classic | Implemented, unverified | Wired | `1532:0093` | Unverified | 3 (Logo, Scroll wheel, Side panel) | – | – | – | Not yet | Approximate |
| Razer Naga Epic Chroma | Implemented, unverified | Wired, Receiver | `1532:003E` `1532:003F` | Unverified | 2 (Scroll wheel, Side panel) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Naga Hex V2 | Implemented, unverified | Wired | `1532:0050` | Unverified | 3 (Logo, Scroll wheel, Side panel) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Naga Left-Handed Edition 2020 | Implemented, unverified | Wired | `1532:008D` | Unverified | 3 (Logo, Scroll wheel, Side panel) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Naga Pro V3 | Implemented, unverified | Wired, Receiver | `1532:00E7` `1532:00E8` | Unverified | 3 (Logo, Scroll wheel, Side panel) | – | – | – | Not yet | Approximate |
| Razer Naga Trinity | Implemented, unverified | Wired | `1532:0067` | Unverified | 3 (Scroll wheel, Logo, Side panel) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Naga V2 HyperSpeed | Implemented, unverified | Receiver | `1532:00B4` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Naga X | Implemented, unverified | Wired | `1532:0096` | Unverified | 2 (Scroll wheel, Left strip 1) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Orochi V2 | Implemented, unverified | Receiver, Bluetooth | `1532:0094` `1532:0095` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Orochi V2 2026 | Implemented, unverified | Receiver | `1532:00E0` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Pro Click | Implemented, unverified | Wired, Receiver | `1532:0080` `1532:0077` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Pro Click Mini | Implemented, unverified | Receiver | `1532:009A` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Viper | Implemented, unverified | Wired | `1532:0078` | Unverified | 1 (Logo) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Viper 8KHz | Implemented, unverified | Wired | `1532:0091` | Unverified | 1 (Logo) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Viper Mini | Implemented, unverified | Wired | `1532:008A` | Unverified | 1 (Logo) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Viper Mini Signature Edition | Implemented, unverified | Wired, Receiver | `1532:009E` `1532:009F` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Viper Ultimate | Implemented, unverified | Wired, Receiver | `1532:007A` `1532:007B` | Unverified | 1 (Logo) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Viper V2 Pro | Implemented, unverified | Wired, Receiver | `1532:00A5` `1532:00A6` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Viper V3 HyperSpeed | Implemented, unverified | Receiver | `1532:00B8` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Viper V3 Pro | Implemented, unverified | Wired, Receiver | `1532:00C0` `1532:00C1` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Viper V3 Pro SE | Implemented, unverified | Wired, Receiver | `1532:00DE` `1532:00DF` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Viper V4 Pro | Implemented, unverified | Wired, Receiver | `1532:00E5` `1532:00E6` | No (hardware) | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Abyssus 1800 | Partial support | Wired | `1532:0020` | Not yet | None | Not yet | Unverified | – | Not yet | Approximate |
| Razer Abyssus 2000 | Partial support | Wired | `1532:005E` | Not yet | None | Unverified | Unverified | – | Not yet | Approximate |
| Razer Abyssus 2014 | Partial support | Wired | `1532:0042` | Not yet | None | – | Unverified | – | Not yet | Approximate |
| Razer Abyssus V2 | Partial support | Wired | `1532:005B` | Not yet | None | Unverified | Unverified | – | Not yet | Approximate |
| Razer Basilisk Mobile | Partial support | Wired, Receiver | `1532:00D3` `1532:00D4` | Not yet | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Basilisk V3 35K | Partial support | Wired | `1532:00CB` | Unverified | 11 (Logo, Scroll wheel, Underglow 1, Underglow 2, Underglow 3, Underglow 4, Underglow 5, Underglow 6, Underglow 7, Underglow 8, Underglow 9) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Basilisk V3 Pro 35K Phantom Green Edition | Partial support | Wired, Receiver, Bluetooth | `1532:00D6` `1532:00D7` `1532:00D8` | Unverified | 12 (Scroll wheel, Underglow 1, Underglow 2, Underglow 3, Underglow 4, Underglow 5, Underglow 6, Underglow 7, Underglow 8, Underglow 9, Underglow 10, Underglow 11) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Cobra HyperSpeed | Partial support | Wired, Receiver | `1532:00DA` `1532:00DB` | Not yet | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer DeathAdder 1800 | Partial support | Wired | `1532:0038` | Not yet | None | Not yet | Unverified | – | Not yet | Approximate |
| Razer DeathAdder 2000 | Partial support | Wired | `1532:004F` `1532:005F` | Not yet | None | Unverified | Unverified | – | Not yet | Approximate |
| Razer DeathAdder 2013 | Partial support | Wired | `1532:0037` | Not yet | None | Not yet | Unverified | – | Not yet | Approximate |
| Razer DeathAdder 3500 | Partial support | Wired | `1532:0054` | Not yet | None | Unverified | Unverified | – | Not yet | Approximate |
| Razer DeathAdder V2 | Partial support | Wired | `1532:0084` | Unverified | 2 (Scroll wheel, Logo) | Unverified | Unverified | – | Not yet | Approximate |
| Razer HyperPolling Wireless Dongle | Partial support | Receiver | `1532:00B3` | Not yet | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Imperator 2012 | Partial support | Wired | `1532:002F` | Not yet | None | Unverified | Unverified | – | Not yet | Approximate |
| Razer Mamba Wireless | Partial support | Wired, Receiver | `1532:0073` `1532:0072` | Unverified | 2 (Scroll wheel, Logo) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Naga | Partial support | Wired | `1532:0015` | Not yet | None | Not yet | Unverified | – | Not yet | Approximate |
| Razer Naga 2012 | Partial support | Wired | `1532:002E` | Not yet | None | Not yet | Unverified | – | Not yet | Approximate |
| Razer Naga 2014 | Partial support | Wired | `1532:0040` | Not yet | None | Unverified | Unverified | – | Not yet | Approximate |
| Razer Naga Chroma | Partial support | Wired | `1532:0053` | Unverified | 3 (Scroll wheel, Logo, Side panel) | Unverified | Unverified | – | Not yet | Approximate |
| Razer Naga Epic | Partial support | Wired | `1532:001F` | Not yet | None | Not yet | Unverified | Unverified | Not yet | Approximate |
| Razer Naga Hex | Partial support | Wired | `1532:0041` | Not yet | None | Not yet | Unverified | – | Not yet | Approximate |
| Razer Naga Hex (Red) | Partial support | Wired | `1532:0036` | Not yet | None | Not yet | Unverified | – | Not yet | Approximate |
| Razer Naga V2 Pro | Partial support | Wired, Receiver | `1532:00A7` `1532:00A8` | Unverified | 2 (Logo, Side panel) | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Orochi | Partial support | Wired | `1532:0048` | Not yet | None | Unverified | Unverified | – | Not yet | Approximate |
| Razer Orochi 2013 | Partial support | Wired | `1532:0039` | Not yet | None | Unverified | Unverified | – | Not yet | Approximate |
| Razer Ouroboros | Partial support | Wired | `1532:0032` | Not yet | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Pro Click V2 | Partial support | Wired, Receiver | `1532:00D0` `1532:00D1` | Not yet | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Pro Click V2 Vertical Edition | Partial support | Wired, Receiver | `1532:00C7` `1532:00C8` | Not yet | None | Unverified | Unverified | Unverified | Not yet | Approximate |
| Razer Taipan | Partial support | Wired | `1532:0034` | Not yet | None | Unverified | Unverified | – | Not yet | Approximate |
| Razer DeathAdder 3.5G | Detection only | Wired | `1532:0016` `1532:0029` | Not yet | None | – | – | – | – | Approximate |
| Razer Orochi 2011 | Detection only | Wired | `1532:0013` | Not yet | None | – | – | – | – | Approximate |

### Mice: limitations

- **Razer Naga Pro**: Only the 12-button side plate is lit; the 2- and 6-button plates have no lighting. No lighting over Bluetooth.
- **Razer Abyssus Elite (D.Va Edition)**: Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model. Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Abyssus Essential**: Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model. Button remapping and macros are not implemented yet.
- **Razer Atheris**: Button remapping and macros are not implemented yet.
- **Razer Basilisk**: Button remapping and macros are not implemented yet.
- **Razer Basilisk Essential**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Basilisk Ultimate**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Button remapping and macros are not implemented yet.
- **Razer Basilisk V2**: The sources disagree on the transaction id (0x3F or 0X1F); the read-only identity check tries both. Button remapping and macros are not implemented yet.
- **Razer Basilisk V3**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Button remapping and macros are not implemented yet.
- **Razer Basilisk V3 Pro**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Lighting and settings over Bluetooth are untested. Button remapping and macros are not implemented yet.
- **Razer Basilisk V3 Pro 35K**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Button remapping and macros are not implemented yet.
- **Razer Basilisk V3 X HyperSpeed**: Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model. Button remapping and macros are not implemented yet.
- **Razer Basilisk V4 Pro**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Basilisk X HyperSpeed**: Button remapping and macros are not implemented yet.
- **Razer Cobra**: Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model. Button remapping and macros are not implemented yet.
- **Razer Cobra Pro**: Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model. The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Button remapping and macros are not implemented yet.
- **Razer DeathAdder Chroma**: The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both. Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer DeathAdder Elite**: Button remapping and macros are not implemented yet.
- **Razer DeathAdder Essential**: Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model. Button remapping and macros are not implemented yet.
- **Razer DeathAdder Essential (2021)**: Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model. The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both. Button remapping and macros are not implemented yet.
- **Razer DeathAdder Essential (White Edition)**: Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model. Button remapping and macros are not implemented yet.
- **Razer DeathAdder V2 Lite**: Which frame position drives which LED is taken from the order OpenRazer lists them in: check each zone with Identify lighting zones. Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer DeathAdder V2 Mini**: The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both. Button remapping and macros are not implemented yet.
- **Razer DeathAdder V2 Pro**: Button remapping and macros are not implemented yet.
- **Razer DeathAdder V2 X HyperSpeed**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer DeathAdder V3**: Button remapping and macros are not implemented yet.
- **Razer DeathAdder V3 HyperSpeed**: Button remapping and macros are not implemented yet.
- **Razer DeathAdder V3 Pro**: Button remapping and macros are not implemented yet.
- **Razer DeathAdder V3 Pro**: Button remapping and macros are not implemented yet.
- **Razer DeathAdder V4 Pro**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Diamondback Chroma**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. The sources disagree on the transaction id (0x3F or 0XFF); the read-only identity check tries both. Button remapping and macros are not implemented yet.
- **Razer Lancehead**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Button remapping and macros are not implemented yet.
- **Razer Lancehead Tournament Edition**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Button remapping and macros are not implemented yet.
- **Razer Lancehead Wireless**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Button remapping and macros are not implemented yet.
- **Razer Mamba**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. The sources disagree on the transaction id (0x3F or 0X80); the read-only identity check tries both. Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Mamba 2012**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Mamba Elite**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Button remapping and macros are not implemented yet.
- **Razer Mamba Hyperflux**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Mamba Tournament Edition**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. The sources disagree on the transaction id (0x3F or 0XFF); the read-only identity check tries both. Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Naga Classic**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Naga Epic Chroma**: The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both. Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Naga Hex V2**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Naga Left-Handed Edition 2020**: Button remapping and macros are not implemented yet.
- **Razer Naga Pro V3**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Naga Trinity**: Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model. The sources disagree on the transaction id (0x3F or 0X1F); the read-only identity check tries both. Button remapping and macros are not implemented yet.
- **Razer Naga V2 HyperSpeed**: Button remapping and macros are not implemented yet.
- **Razer Naga X**: Which frame position drives which LED is taken from the order OpenRazer lists them in: check each zone with Identify lighting zones. The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Button remapping and macros are not implemented yet.
- **Razer Orochi V2**: Lighting and settings over Bluetooth are untested. Button remapping and macros are not implemented yet.
- **Razer Orochi V2 2026**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Pro Click**: Button remapping and macros are not implemented yet.
- **Razer Pro Click Mini**: Button remapping and macros are not implemented yet.
- **Razer Viper**: Button remapping and macros are not implemented yet.
- **Razer Viper 8KHz**: Per-LED frames follow OpenRGB; OpenRazer only offers whole-zone effects for this model. Button remapping and macros are not implemented yet.
- **Razer Viper Mini**: Button remapping and macros are not implemented yet.
- **Razer Viper Mini Signature Edition**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Viper Ultimate**: Button remapping and macros are not implemented yet.
- **Razer Viper V2 Pro**: Button remapping and macros are not implemented yet.
- **Razer Viper V3 HyperSpeed**: Button remapping and macros are not implemented yet.
- **Razer Viper V3 Pro**: Button remapping and macros are not implemented yet.
- **Razer Viper V3 Pro SE**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Viper V4 Pro**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Abyssus 1800**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Abyssus 2000**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Abyssus 2014**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Abyssus V2**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Basilisk Mobile**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Basilisk V3 35K**: OpenRazer and OpenRGB disagree on this model's LED count (13 or 11); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones. The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Button remapping and macros are not implemented yet.
- **Razer Basilisk V3 Pro 35K Phantom Green Edition**: OpenRazer and OpenRGB disagree on this model's LED count (12 or 13); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones. The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. Lighting and settings over Bluetooth are untested. Button remapping and macros are not implemented yet.
- **Razer Cobra HyperSpeed**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer DeathAdder 1800**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer DeathAdder 2000**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer DeathAdder 2013**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer DeathAdder 3500**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer DeathAdder V2**: OpenRazer and OpenRGB disagree on this model's LED count (1 or 2); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones. The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both. Button remapping and macros are not implemented yet.
- **Razer HyperPolling Wireless Dongle**: Button remapping and macros are not implemented yet. This is the wireless receiver. It passes settings to the mouse paired with it, which Peripheral Studio cannot identify, so the drawing is a generic mouse.
- **Razer Imperator 2012**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Mamba Wireless**: OpenRazer and OpenRGB disagree on this model's LED count (16 or 2); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones. Button remapping and macros are not implemented yet.
- **Razer Naga**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Naga 2012**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Naga 2014**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Naga Chroma**: OpenRazer and OpenRGB use different frame commands for this model (extended or standard_one_row); Peripheral Studio follows OpenRGB. Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Naga Epic**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Naga Hex**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Naga Hex (Red)**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Naga V2 Pro**: OpenRazer and OpenRGB disagree on this model's LED count (3 or 2); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones. Button remapping and macros are not implemented yet.
- **Razer Orochi**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Orochi 2013**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Ouroboros**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Pro Click V2**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Pro Click V2 Vertical Edition**: Button remapping and macros are not implemented yet. The drawing is a generic outline: this model's dimensions have not been researched yet.
- **Razer Taipan**: Button remapping and macros are not implemented yet.
- **Razer DeathAdder 3.5G**: The drawing is a generic outline: this model's dimensions have not been researched yet. No documented protocol for this model: recognised and drawn only, nothing is sent to it.
- **Razer Orochi 2011**: The drawing is a generic outline: this model's dimensions have not been researched yet. No documented protocol for this model: recognised and drawn only, nothing is sent to it.

## Mousepads

| Device | Status | Connections | USB ids | Lighting | Zones / keys | DPI | Polling | Battery | Remap | Drawing |
|---|---|---|---|---|---|---|---|---|---|---|
| Razer Firefly | Implemented, unverified | Wired | `1532:0C00` | Unverified | 15 (Edge LED 1, Edge LED 2, Edge LED 3, Edge LED 4, Edge LED 5, Edge LED 6, Edge LED 7, Edge LED 8, Edge LED 9, Edge LED 10, Edge LED 11, Edge LED 12, Edge LED 13, Edge LED 14, Edge LED 15) | – | – | – | – | Approximate |
| Razer Firefly V2 | Implemented, unverified | Wired | `1532:0C04` | Unverified | 19 (Edge LED 1, Edge LED 2, Edge LED 3, Edge LED 4, Edge LED 5, Edge LED 6, Edge LED 7, Edge LED 8, Edge LED 9, Edge LED 10, Edge LED 11, Edge LED 12, Edge LED 13, Edge LED 14, Edge LED 15, Edge LED 16, Edge LED 17, Edge LED 18, Edge LED 19) | – | – | – | – | Approximate |
| Razer Firefly V2 Pro | Implemented, unverified | Wired | `1532:0C08` | Unverified | 17 (Edge LED 1, Edge LED 2, Edge LED 3, Edge LED 4, Edge LED 5, Edge LED 6, Edge LED 7, Edge LED 8, Edge LED 9, Edge LED 10, Edge LED 11, Edge LED 12, Edge LED 13, Edge LED 14, Edge LED 15, Edge LED 16, Edge LED 17) | – | – | – | – | Approximate |
| Razer Goliathus | Implemented, unverified | Wired | `1532:0C01` | Unverified | 1 (Edge lighting) | – | – | – | – | Approximate |
| Razer Goliathus Chroma 3XL | Implemented, unverified | Wired | `1532:0C06` | Unverified | 1 (Edge lighting) | – | – | – | – | Approximate |
| Razer Goliathus Extended | Implemented, unverified | Wired | `1532:0C02` | Unverified | 1 (Edge lighting) | – | – | – | – | Approximate |
| Razer Strider Chroma | Implemented, unverified | Wired | `1532:0C05` | Unverified | 19 (Edge LED 1, Edge LED 2, Edge LED 3, Edge LED 4, Edge LED 5, Edge LED 6, Edge LED 7, Edge LED 8, Edge LED 9, Edge LED 10, Edge LED 11, Edge LED 12, Edge LED 13, Edge LED 14, Edge LED 15, Edge LED 16, Edge LED 17, Edge LED 18, Edge LED 19) | – | – | – | – | Approximate |
| Razer Firefly Hyperflux | Partial support | Wired | `1532:0068` | Unverified | 14 (Edge LED 1, Edge LED 2, Edge LED 3, Edge LED 4, Edge LED 5, Edge LED 6, Edge LED 7, Edge LED 8, Edge LED 9, Edge LED 10, Edge LED 11, Edge LED 12, Edge LED 13, Edge LED 14) | – | – | – | – | Approximate |

### Mousepads: limitations

- **Razer Firefly**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. The sources disagree on the transaction id (0x3F or 0XFF); the read-only identity check tries both. The drawing uses a generic size: this mousepad's dimensions have not been researched yet.
- **Razer Firefly V2**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones.
- **Razer Firefly V2 Pro**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both.
- **Razer Goliathus**: The drawing uses a generic size: this mousepad's dimensions have not been researched yet.
- **Razer Goliathus Chroma 3XL**: The sources disagree on the transaction id (0x1F or 0X3F); the read-only identity check tries both.
- **Razer Goliathus Extended**: The drawing uses a generic size: this mousepad's dimensions have not been researched yet.
- **Razer Strider Chroma**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. The drawing uses a generic size: this mousepad's dimensions have not been researched yet.
- **Razer Firefly Hyperflux**: OpenRazer and OpenRGB disagree on this model's LED count (17 or 14); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones. The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. The drawing uses a generic size: this mousepad's dimensions have not been researched yet.

## Accessories

| Device | Status | Connections | USB ids | Lighting | Zones / keys | DPI | Polling | Battery | Remap | Drawing |
|---|---|---|---|---|---|---|---|---|---|---|
| Razer Mouse Bungee V3 Chroma | Implemented, unverified | Wired | `1532:0F1D` | Unverified | 8 (Base LED 1, Base LED 2, Base LED 3, Base LED 4, Base LED 5, Base LED 6, Base LED 7, Base LED 8) | – | – | – | – | Approximate |
| Razer Mouse Dock | Implemented, unverified | Wired | `1532:007E` | Unverified | 1 (Base lighting) | – | – | – | – | Approximate |
| Razer Mouse Dock V2 Pro | Implemented, unverified | Receiver | `1532:00F1` | Unverified | 8 (Base LED 1, Base LED 2, Base LED 3, Base LED 4, Base LED 5, Base LED 6, Base LED 7, Base LED 8) | – | – | – | – | Approximate |
| Razer Mouse Dock Pro | Partial support | Receiver | `1532:00A4` | Unverified | 9 (Base LED 1, Base LED 2, Base LED 3, Base LED 4, Base LED 5, Base LED 6, Base LED 7, Base LED 8, Base LED 9) | – | – | – | – | Approximate |

### Accessories: limitations

- **Razer Mouse Bungee V3 Chroma**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. The drawing is a generic round base: this accessory's dimensions have not been researched yet, and its LED positions are spread evenly.
- **Razer Mouse Dock**: The drawing is a generic round base: this accessory's dimensions have not been researched yet, and its LED positions are spread evenly.
- **Razer Mouse Dock V2 Pro**: The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. The drawing is a generic round base: this accessory's dimensions have not been researched yet, and its LED positions are spread evenly.
- **Razer Mouse Dock Pro**: OpenRazer and OpenRGB disagree on this model's LED count (8 or 9); Peripheral Studio follows OpenRGB's zone list. Check every zone with Identify lighting zones. The position and running direction of the individual LEDs are estimated from photos: check them with Identify lighting zones. The drawing is a generic round base: this accessory's dimensions have not been researched yet, and its LED positions are spread evenly.

## Operating systems

Windows 10 and 11 are the primary platforms. On Linux (beta) the same devices are reached through hidraw with the udev rules in `packaging/linux`; nothing on Linux has been verified on hardware yet.

## Adding a device

A device is one JSON file in `crates/ps-devices/devices/` (format: `docs/device-definitions.md`). A definition can only use a protocol family Peripheral Studio already implements; anything else stays detection only.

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
