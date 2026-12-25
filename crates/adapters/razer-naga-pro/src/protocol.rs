//! Razer control reports for the Naga Pro (pure encoders and decoders, no I/O).
//!
//! Sources, in order of weight:
//! 1. Synapse 4.0.896's own traffic to this mouse, captured on 2026-12-11
//!    (`research/hid/2026-12-11_synapse_chroma_naga_writes.json`): the mode switch `0F/02`,
//!    live frames `0F/03`, brightness `0F/04`, report layout and checksum.
//! 2. OpenRazer (GPL-2.0, facts only, no code copied): the transaction id `0x1F` it uses for this
//!    mouse, and the read-only queries (firmware `00/81`, brightness `0F/84`, battery `07/80`,
//!    charging `07/84`). These reads are not in the capture and await a hardware check.
//!
//! Report (90 bytes, sent as HID feature report 0 on interface 0):
//!
//! | byte | field |
//! |---|---|
//! | 0 | status (0 = new command; replies: 1 busy, 2 ok, 3 failure, 4 timeout, 5 not supported) |
//! | 1 | transaction id |
//! | 2–3 | remaining packets (u16 BE, 0) |
//! | 4 | protocol type (0) |
//! | 5 | data size |
//! | 6 | command class |
//! | 7 | command id |
//! | 8–87 | arguments |
//! | 88 | XOR of bytes 2–87 |
//! | 89 | reserved |

pub const REPORT_LEN: usize = 90;
pub const ARGS: usize = 80;

/// OpenRazer's transaction id for the Naga Pro (Synapse uses an incrementing id; the mouse
/// accepted both in the respective tools). Awaiting a hardware check with this app.
pub const TRANSACTION_ID: u8 = 0x1F;

/// Number of LEDs in the custom frame: scroll wheel, logo, side panel (12-button plate).
pub const LEDS: usize = 3;
pub const LED_WHEEL: usize = 0;
pub const LED_LOGO: usize = 1;
pub const LED_SIDE: usize = 2;

/// Synapse's frame interval on this mouse (46 ms, about 21.7 frames per second). Used over the
/// HyperSpeed receiver, where nothing faster has been verified.
pub const FRAME_INTERVAL_MS: u64 = 46;
/// Frame interval over the cable (about 43 frames per second). Measured on the owner's wired Naga
/// Pro (firmware v2.02): it acknowledged every frame at 33, 23 and 16 ms with no busy replies or
/// errors, and at 46 ms a slow Spectrum showed visible colour steps; 23 ms looked smooth.
pub const WIRED_FRAME_INTERVAL_MS: u64 = 23;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    New,
    Busy,
    Ok,
    Failure,
    Timeout,
    NotSupported,
    Unknown(u8),
}

impl From<u8> for Status {
    fn from(v: u8) -> Self {
        match v {
            0 => Status::New,
            1 => Status::Busy,
            2 => Status::Ok,
            3 => Status::Failure,
            4 => Status::Timeout,
            5 => Status::NotSupported,
            x => Status::Unknown(x),
        }
    }
}

/// One command: class, id, argument bytes (the data size is the argument count unless given).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub class: u8,
    pub id: u8,
    pub size: u8,
    pub args: Vec<u8>,
}

impl Command {
    /// The full 90-byte report.
    pub fn encode(&self, tid: u8) -> [u8; REPORT_LEN] {
        let mut r = [0u8; REPORT_LEN];
        r[1] = tid;
        r[5] = self.size;
        r[6] = self.class;
        r[7] = self.id;
        for (i, b) in self.args.iter().take(ARGS).enumerate() {
            r[8 + i] = *b;
        }
        r[88] = crc(&r);
        r
    }

    /// Commands allowed in the current build. Everything else is refused before it reaches the
    /// transport (no DPI, polling, button, sleep or other writes in the lighting stage).
    pub fn allowed(&self) -> bool {
        matches!(
            (self.class, self.id),
            (0x0F, 0x02) // custom-frame mode, NOSTORE (volatile) only: checked below
                | (0x0F, 0x03) // live frame (volatile)
                | (0x0F, 0x84) // read brightness
                | (0x00, 0x81) // read firmware version
                | (0x00, 0x82) // read serial number
                | (0x07, 0x80) // read battery level
                | (0x07, 0x84) // read charging state
        ) && !(self.class == 0x0F && self.id == 0x02 && self.args.first() != Some(&NOSTORE))
    }
}

/// Variable storage: NOSTORE = volatile (lost at power off); VARSTORE = stored by the mouse.
pub const NOSTORE: u8 = 0x00;
pub const VARSTORE: u8 = 0x01;

/// XOR of bytes 2..=87.
pub fn crc(r: &[u8; REPORT_LEN]) -> u8 {
    r[2..88].iter().fold(0, |a, b| a ^ b)
}

/// Switches the lighting to custom-frame mode, volatile: `0F/02 00 00 08 00 00 00` (captured).
pub fn custom_frame_mode() -> Command {
    Command { class: 0x0F, id: 0x02, size: 6, args: vec![NOSTORE, 0x00, 0x08, 0, 0, 0] }
}

/// One live frame: `0F/03 00 00 [row 0] [first 0] [last 2] + 3 × RGB` (captured; data size 14).
pub fn frame(colors: &[[u8; 3]; LEDS]) -> Command {
    let mut args = vec![0x00, 0x00, 0x00, 0x00, (LEDS - 1) as u8];
    for c in colors {
        args.extend_from_slice(c);
    }
    Command { class: 0x0F, id: 0x03, size: (5 + 3 * LEDS) as u8, args }
}

/// Stored brightness 0–255: `0F/04 01 00 [b]` (captured). Writes the mouse's memory: only on an
/// explicit user request, never for animation, and not on this build's allow-list.
pub fn set_brightness(level: u8) -> Command {
    Command { class: 0x0F, id: 0x04, size: 3, args: vec![VARSTORE, 0x00, level] }
}

/// Reads the stored brightness (`0F/84`, OpenRazer). Reply: args[2].
pub fn get_brightness() -> Command {
    Command { class: 0x0F, id: 0x84, size: 3, args: vec![VARSTORE, 0x00, 0x00] }
}

/// Reads the firmware version (`00/81`, OpenRazer). Reply: args[0] major, args[1] minor.
pub fn get_firmware() -> Command {
    Command { class: 0x00, id: 0x81, size: 2, args: vec![0, 0] }
}

/// The unit's serial number (`00/82`, documented by OpenRazer): up to 22 ASCII characters. Read
/// only to recognise one device on several connections.
pub fn get_serial() -> Command {
    Command { class: 0x00, id: 0x82, size: 0x16, args: Vec::new() }
}

pub fn parse_serial(args: &[u8]) -> Option<String> {
    let s: String = args.iter().take(22).take_while(|b| **b != 0).map(|b| char::from(*b)).collect();
    (!s.is_empty() && s.chars().all(|c| c.is_ascii_graphic())).then_some(s)
}

/// Battery level (`07/80`, OpenRazer). Reply: args[1] 0–255.
pub fn get_battery() -> Command {
    Command { class: 0x07, id: 0x80, size: 2, args: vec![0, 0] }
}

/// Charging state (`07/84`, OpenRazer). Reply: args[1] 0/1.
pub fn get_charging() -> Command {
    Command { class: 0x07, id: 0x84, size: 2, args: vec![0, 0] }
}

/// A decoded reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: Status,
    pub tid: u8,
    pub class: u8,
    pub id: u8,
    pub args: Vec<u8>,
    pub crc_ok: bool,
}

pub fn decode(r: &[u8]) -> Option<Reply> {
    if r.len() < REPORT_LEN {
        return None;
    }
    let mut a = [0u8; REPORT_LEN];
    a.copy_from_slice(&r[..REPORT_LEN]);
    Some(Reply { status: Status::from(a[0]), tid: a[1], class: a[6], id: a[7], args: a[8..88].to_vec(), crc_ok: crc(&a) == a[88] })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }

    #[test]
    fn encodes_the_captured_mode_switch() {
        // Captured: cls 0x0f id 0x02 size 6 args "00 00 08 00 00 00" (crc_ok).
        let c = custom_frame_mode();
        assert_eq!((c.class, c.id, c.size), (0x0F, 0x02, 6));
        assert_eq!(c.args, hex("00 00 08 00 00 00"));
        let r = c.encode(0x0F);
        assert_eq!(r[1], 0x0F);
        assert_eq!(r[88], crc(&r));
        // XOR of size, class, id and args: 06 ^ 0F ^ 02 ^ 08.
        assert_eq!(r[88], 0x06 ^ 0x0F ^ 0x02 ^ 0x08);
    }

    #[test]
    fn encodes_the_captured_brightness_values() {
        // Captured: brightness 50 % → "01 00 7f", 14 % → "01 00 23".
        assert_eq!(set_brightness(0x7F).args, hex("01 00 7f"));
        assert_eq!(set_brightness(0x23).args, hex("01 00 23"));
        assert_eq!(set_brightness(0x23).size, 3);
    }

    #[test]
    fn frame_layout_matches_the_capture() {
        let c = frame(&[[1, 2, 3], [4, 5, 6], [7, 8, 9]]);
        assert_eq!((c.class, c.id, c.size), (0x0F, 0x03, 14));
        assert_eq!(c.args, vec![0, 0, 0, 0, 2, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        let r = c.encode(TRANSACTION_ID);
        assert_eq!(r.len(), 90);
        assert_eq!(&r[8..22], &c.args[..]);
        assert!(r[22..88].iter().all(|b| *b == 0));
    }

    #[test]
    fn allow_list_refuses_writes_outside_lighting() {
        assert!(custom_frame_mode().allowed());
        assert!(frame(&[[0; 3]; 3]).allowed());
        assert!(get_brightness().allowed() && get_firmware().allowed() && get_battery().allowed());
        // Stored brightness, DPI, polling, button bindings: refused in this build.
        assert!(!set_brightness(255).allowed());
        assert!(!Command { class: 0x04, id: 0x06, size: 38, args: vec![] }.allowed());
        assert!(!Command { class: 0x00, id: 0x0E, size: 2, args: vec![1, 1] }.allowed());
        assert!(!Command { class: 0x02, id: 0x0C, size: 10, args: vec![] }.allowed());
        // The mode switch with VARSTORE (stored) is refused: only the volatile form is allowed.
        let mut stored = custom_frame_mode();
        stored.args[0] = VARSTORE;
        assert!(!stored.allowed());
    }

    #[test]
    fn decodes_replies_and_checks_the_checksum() {
        let mut r = get_firmware().encode(TRANSACTION_ID);
        r[0] = 2;
        r[8] = 1;
        r[9] = 4;
        r[88] = crc(&r);
        let d = decode(&r).unwrap();
        assert_eq!(d.status, Status::Ok);
        assert!(d.crc_ok);
        assert_eq!(&d.args[..2], &[1, 4]);
        r[88] ^= 0xFF;
        assert!(!decode(&r).unwrap().crc_ok);
        assert!(decode(&r[..10]).is_none());
    }
}
