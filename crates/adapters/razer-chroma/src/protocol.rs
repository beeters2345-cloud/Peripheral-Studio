//! Razer's 90-byte control report for mice and mousepads: pure encoders, decoders and the
//! allow-list. No I/O.
//!
//! Written for Peripheral Studio (Apache-2.0). Command numbers and argument layouts are protocol
//! facts recorded from OpenRazer (GPL-2.0) and OpenRGB (GPL-2.0) in
//! `research/devices/razer-protocol.md`; no code from either project was copied. The extended
//! frame and mode switch match Synapse's captured traffic on the Naga Pro
//! (`research/razer-naga-pro.md`), the only family verified on hardware so far.
//!
//! | byte | field |
//! |---|---|
//! | 0 | status (0 new; replies 1 busy, 2 ok, 3 failure, 4 timeout, 5 not supported) |
//! | 1 | transaction id |
//! | 2–3 | remaining packets (0) |
//! | 4 | protocol type (0) |
//! | 5 | data size |
//! | 6 | command class |
//! | 7 | command id (bit 7 = read) |
//! | 8–87 | arguments |
//! | 88 | XOR of bytes 2–87 |
//! | 89 | reserved |

pub const REPORT_LEN: usize = 90;
pub const ARGS: usize = 80;

/// Volatile (lost at power off).
pub const NOSTORE: u8 = 0x00;
/// Stored in the device's memory.
pub const VARSTORE: u8 = 0x01;

/// Most LEDs one frame row can carry: 5 header bytes + 3 per LED within 80 argument bytes.
pub const MAX_ROW_LEDS: usize = 25;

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

/// Which group a command belongs to (for per-group transaction ids).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Firmware,
    Battery,
    Dpi,
    Polling,
    Lighting,
}

impl Group {
    pub fn key(self) -> &'static str {
        match self {
            Group::Firmware => "firmware",
            Group::Battery => "battery",
            Group::Dpi => "dpi",
            Group::Polling => "polling",
            Group::Lighting => "lighting",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub class: u8,
    pub id: u8,
    pub size: u8,
    pub args: Vec<u8>,
    pub group: Group,
}

impl Command {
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

    pub fn is_read(&self) -> bool {
        self.id & 0x80 != 0
    }

    /// The commands this adapter may send. Everything else is refused before the transport:
    /// no firmware updates, no device-mode changes, no factory resets, no stored lighting.
    ///
    /// * Lighting mode switches must be volatile (NOSTORE).
    /// * DPI and polling writes are allowed (stored by the device, as Synapse does) but are only
    ///   ever sent on an explicit user action, never by an effect or at start-up.
    pub fn allowed(&self) -> bool {
        let a0 = self.args.first().copied();
        match (self.class, self.id) {
            // Reads
            (0x00, 0x81) | (0x00, 0x82) | (0x07, 0x80) | (0x07, 0x84) | (0x04, 0x85) | (0x00, 0x85) | (0x00, 0xC0) => true,
            // Volatile frames
            (0x0F, 0x03) | (0x03, 0x0B) | (0x03, 0x0C) => true,
            // Per-LED state, colour and effect (older mice): only NOSTORE, only "on" and "static".
            (0x03, 0x00) => a0 == Some(NOSTORE) && self.args.get(2) == Some(&1),
            (0x03, 0x01) => a0 == Some(NOSTORE),
            (0x03, 0x02) => a0 == Some(NOSTORE) && self.args.get(2) == Some(&0),
            // Extended effect: only "custom frame", only NOSTORE.
            (0x0F, 0x02) => a0 == Some(NOSTORE) && self.args.get(2) == Some(&0x08),
            // Standard effect: only "custom frame" (05), only NOSTORE.
            (0x03, 0x0A) => a0 == Some(0x05) && self.args.get(1) == Some(&NOSTORE),
            // DPI and polling (explicit user actions only).
            (0x04, 0x05) | (0x00, 0x05) | (0x00, 0x40) => true,
            _ => false,
        }
    }
}

pub fn crc(r: &[u8; REPORT_LEN]) -> u8 {
    r[2..88].iter().fold(0, |a, b| a ^ b)
}

pub fn get_firmware() -> Command {
    Command { class: 0x00, id: 0x81, size: 2, args: vec![0, 0], group: Group::Firmware }
}

/// The unit's serial number (`00/82`, documented by OpenRazer): up to 22 ASCII characters. Read
/// only to recognise one device on several connections.
pub fn get_serial() -> Command {
    Command { class: 0x00, id: 0x82, size: 0x16, args: Vec::new(), group: Group::Firmware }
}

pub fn parse_serial(args: &[u8]) -> Option<String> {
    let s: String = args.iter().take(22).take_while(|b| **b != 0).map(|b| char::from(*b)).collect();
    (!s.is_empty() && s.chars().all(|c| c.is_ascii_graphic())).then_some(s)
}

pub fn get_battery() -> Command {
    Command { class: 0x07, id: 0x80, size: 2, args: vec![0, 0], group: Group::Battery }
}

pub fn get_charging() -> Command {
    Command { class: 0x07, id: 0x84, size: 2, args: vec![0, 0], group: Group::Battery }
}

/// Extended custom-frame row: `0F/03 00 00 row first last RGB…` (size 5 + 3n).
pub fn extended_row(row: u8, first: u8, colors: &[[u8; 3]]) -> Command {
    let n = colors.len().clamp(1, MAX_ROW_LEDS);
    let mut args = vec![0, 0, row, first, first + n as u8 - 1];
    for c in &colors[..n] {
        args.extend_from_slice(c);
    }
    Command { class: 0x0F, id: 0x03, size: (5 + 3 * n) as u8, args, group: Group::Lighting }
}

/// Switches to the custom frame, volatile: `0F/02 00 00 08 00 00 00`.
pub fn extended_custom_mode() -> Command {
    Command { class: 0x0F, id: 0x02, size: 6, args: vec![NOSTORE, 0, 0x08, 0, 0, 0], group: Group::Lighting }
}

/// Standard custom-frame row: `03/0B FF row first last RGB…` (size 4 + 3n).
pub fn standard_row(row: u8, first: u8, colors: &[[u8; 3]]) -> Command {
    let n = colors.len().clamp(1, MAX_ROW_LEDS);
    let mut args = vec![0xFF, row, first, first + n as u8 - 1];
    for c in &colors[..n] {
        args.extend_from_slice(c);
    }
    Command { class: 0x03, id: 0x0B, size: (4 + 3 * n) as u8, args, group: Group::Lighting }
}

/// One-row frame (older mice, original Firefly): `03/0C first last RGB…` (size 2 + 3n).
pub fn one_row(first: u8, colors: &[[u8; 3]]) -> Command {
    let n = colors.len().clamp(1, MAX_ROW_LEDS);
    let mut args = vec![first, first + n as u8 - 1];
    for c in &colors[..n] {
        args.extend_from_slice(c);
    }
    Command { class: 0x03, id: 0x0C, size: (2 + 3 * n) as u8, args, group: Group::Lighting }
}

/// One LED's colour, volatile: `03/01 00 led R G B` (size 5). Older mice without a custom frame
/// (OpenRGB's per-LED "custom" devices: DeathAdder Chroma, Naga Epic Chroma, Mamba 2012).
pub fn led_rgb(led: u8, c: [u8; 3]) -> Command {
    Command { class: 0x03, id: 0x01, size: 5, args: vec![NOSTORE, led, c[0], c[1], c[2]], group: Group::Lighting }
}

/// Switches one LED on, volatile: `03/00 00 led 01` (size 3).
pub fn led_on(led: u8) -> Command {
    Command { class: 0x03, id: 0x00, size: 3, args: vec![NOSTORE, led, 1], group: Group::Lighting }
}

/// Sets one LED to show its colour steadily (effect 0, static), volatile: `03/02 00 led 00`.
pub fn led_static(led: u8) -> Command {
    Command { class: 0x03, id: 0x02, size: 3, args: vec![NOSTORE, led, 0], group: Group::Lighting }
}

/// Switches a standard-matrix device to its custom frame, volatile: `03/0A 05 00`.
pub fn standard_custom_mode() -> Command {
    Command { class: 0x03, id: 0x0A, size: 2, args: vec![0x05, NOSTORE], group: Group::Lighting }
}

/// Reads the current DPI: `04/85`, reply `[storage, X hi, X lo, Y hi, Y lo, 0, 0]`.
pub fn get_dpi() -> Command {
    Command { class: 0x04, id: 0x85, size: 7, args: vec![NOSTORE, 0, 0, 0, 0, 0, 0], group: Group::Dpi }
}

/// Sets the DPI (big-endian X and Y), stored by the mouse like Synapse does.
pub fn set_dpi(x: u16, y: u16) -> Command {
    let [xh, xl] = x.to_be_bytes();
    let [yh, yl] = y.to_be_bytes();
    Command { class: 0x04, id: 0x05, size: 7, args: vec![VARSTORE, xh, xl, yh, yl, 0, 0], group: Group::Dpi }
}

pub fn parse_dpi(args: &[u8]) -> Option<(u16, u16)> {
    let x = u16::from_be_bytes([*args.get(1)?, *args.get(2)?]);
    let y = u16::from_be_bytes([*args.get(3)?, *args.get(4)?]);
    (x > 0 && y > 0).then_some((x, y))
}

/// Classic polling-rate code (00/05, 00/85).
pub fn poll_code(hz: u32) -> Option<u8> {
    match hz {
        1000 => Some(0x01),
        500 => Some(0x02),
        125 => Some(0x08),
        _ => None,
    }
}

pub fn poll_hz(code: u8) -> Option<u32> {
    match code {
        0x01 => Some(1000),
        0x02 => Some(500),
        0x08 => Some(125),
        _ => None,
    }
}

/// HyperPolling code (00/40, 00/C0).
pub fn hyper_code(hz: u32) -> Option<u8> {
    match hz {
        8000 => Some(0x01),
        4000 => Some(0x02),
        2000 => Some(0x04),
        1000 => Some(0x08),
        500 => Some(0x10),
        250 => Some(0x20),
        125 => Some(0x40),
        _ => None,
    }
}

pub fn hyper_hz(code: u8) -> Option<u32> {
    [8000, 4000, 2000, 1000, 500, 250, 125].into_iter().find(|hz| hyper_code(*hz) == Some(code))
}

pub fn get_polling() -> Command {
    Command { class: 0x00, id: 0x85, size: 1, args: vec![0], group: Group::Polling }
}

pub fn set_polling(code: u8) -> Command {
    Command { class: 0x00, id: 0x05, size: 1, args: vec![code], group: Group::Polling }
}

pub fn get_hyperpolling() -> Command {
    Command { class: 0x00, id: 0xC0, size: 1, args: vec![0], group: Group::Polling }
}

/// HyperPolling set; OpenRazer sends it twice, with arg0 0 and then 1.
pub fn set_hyperpolling(part: u8, code: u8) -> Command {
    Command { class: 0x00, id: 0x40, size: 2, args: vec![part, code], group: Group::Polling }
}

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

    #[test]
    fn extended_frame_matches_the_captured_naga_pro_frame() {
        // Synapse on the Naga Pro: 0F/03 size 0x0E, args 00 00 00 00 02 + 3 × RGB.
        let c = extended_row(0, 0, &[[1, 2, 3], [4, 5, 6], [7, 8, 9]]);
        assert_eq!((c.class, c.id, c.size), (0x0F, 0x03, 0x0E));
        assert_eq!(c.args, vec![0, 0, 0, 0, 2, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        let r = c.encode(0x1F);
        assert_eq!(r[1], 0x1F);
        assert_eq!(r[88], crc(&r));
    }

    #[test]
    fn custom_mode_switches_are_volatile_and_allowed() {
        assert!(extended_custom_mode().allowed());
        assert_eq!(extended_custom_mode().args, vec![0, 0, 8, 0, 0, 0]);
        assert!(standard_custom_mode().allowed());
        let stored = Command { args: vec![VARSTORE, 0, 8, 0, 0, 0], ..extended_custom_mode() };
        assert!(!stored.allowed(), "stored lighting is refused");
        let static_effect = Command { args: vec![NOSTORE, 0, 0x01, 0, 0, 1, 255, 0, 0], size: 9, ..extended_custom_mode() };
        assert!(!static_effect.allowed(), "only the custom-frame effect passes");
    }

    #[test]
    fn dangerous_commands_are_refused() {
        // device mode (00/04), factory reset/bootloader-class guesses, stored brightness (0F/04).
        for (class, id) in [(0x00, 0x04), (0x00, 0x03), (0x0F, 0x04), (0x03, 0x03), (0x07, 0x03), (0x07, 0x01), (0x04, 0x06), (0x00, 0x02)] {
            let c = Command { class, id, size: 2, args: vec![0, 0], group: Group::Lighting };
            assert!(!c.allowed(), "{class:02X}/{id:02X} must be refused");
        }
    }

    #[test]
    fn standard_and_one_row_frames() {
        let s = standard_row(0, 0, &[[9, 8, 7], [1, 1, 1]]);
        assert_eq!((s.class, s.id, s.size), (0x03, 0x0B, 10));
        assert_eq!(&s.args[..4], &[0xFF, 0, 0, 1]);
        let o = one_row(0, &[[1, 2, 3]; 15]);
        assert_eq!((o.class, o.id, o.size), (0x03, 0x0C, 47));
        assert_eq!(&o.args[..2], &[0, 14]);
    }

    #[test]
    fn rows_never_overflow_the_report() {
        let c = extended_row(0, 0, &[[1, 1, 1]; 40]);
        assert_eq!(c.args.len(), 5 + 3 * MAX_ROW_LEDS);
        assert!(c.args.len() <= ARGS);
    }

    #[test]
    fn dpi_round_trip_is_big_endian() {
        let c = set_dpi(1600, 800);
        assert_eq!(c.args, vec![VARSTORE, 0x06, 0x40, 0x03, 0x20, 0, 0]);
        assert_eq!(parse_dpi(&c.args), Some((1600, 800)));
        assert_eq!(parse_dpi(&[0; 7]), None);
    }

    #[test]
    fn polling_codes() {
        for hz in [125, 500, 1000] {
            assert_eq!(poll_hz(poll_code(hz).unwrap()), Some(hz));
        }
        for hz in [125, 250, 500, 1000, 2000, 4000, 8000] {
            assert_eq!(hyper_hz(hyper_code(hz).unwrap()), Some(hz));
        }
        assert_eq!(poll_code(250), None);
    }

    #[test]
    fn decode_checks_length_and_crc() {
        let mut r = get_firmware().encode(0x3F);
        r[0] = 2;
        r[8] = 1;
        r[9] = 5;
        r[88] = crc(&r);
        let d = decode(&r).unwrap();
        assert_eq!((d.status, d.class, d.id, d.args[0], d.args[1], d.crc_ok), (Status::Ok, 0, 0x81, 1, 5, true));
        assert!(decode(&r[..10]).is_none());
    }
}
