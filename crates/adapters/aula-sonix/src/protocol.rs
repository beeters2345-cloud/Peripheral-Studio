//! The F75 Max's real-time lighting frame (SONiX controller, 64-byte feature reports, report id 0,
//! on the 0xFF13 configuration collection).
//!
//! Facts from the MIT-licensed VitalyArt/Aula-F75-Max-Driver @ 325d3815 (AulaDevice.swift
//! `beginLiveLighting` / `sendLiveFrame`, F75MaxLighting.swift `realtimeFrame`), which drives
//! music- and CPU-reactive lighting on the keyboard with exactly this sequence:
//!
//! ```text
//! begin:  04 18 · 04 28 [8]=1 · clock page · 04 02        (then 200 ms)
//! frame:  04 20 [8]=8 · 8 pages of [LED, R, G, B] records · 04 02
//! ```
//!
//! Only these four commands exist in this crate. The stored-lighting (`04 13`), per-key table
//! (`04 23`), apply (`04 F0`), keymap, macro, display and reset commands are deliberately absent.

pub const LEN: usize = 64;
/// Records per frame: 8 pages × 64 bytes / 4 bytes per LED.
pub const FRAME_PAGES: u8 = 8;
pub const MAX_LEDS: usize = FRAME_PAGES as usize * LEN / 4;

pub mod op {
    pub const BEGIN: u8 = 0x18;
    pub const CLOCK: u8 = 0x28;
    pub const FRAME: u8 = 0x20;
    pub const END: u8 = 0x02;
}

/// Commands this crate may send (byte 1 of a `04 xx` packet).
pub const ALLOWED: &[u8] = &[op::BEGIN, op::CLOCK, op::FRAME, op::END];

pub fn command(opcode: u8, pages: u8) -> [u8; LEN] {
    let mut p = [0u8; LEN];
    p[0] = 0x04;
    p[1] = opcode;
    p[8] = pages;
    p
}

/// Local time for the clock page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    /// 0 = Sunday.
    pub weekday: u8,
}

/// `00 01 5A yy mm dd hh mi ss 00 wd … AA 55` (the driver's `beginLiveLighting`).
pub fn clock_page(c: Clock) -> [u8; LEN] {
    let mut p = [0u8; LEN];
    p[..11].copy_from_slice(&[
        0,
        1,
        0x5A,
        c.year.saturating_sub(2000).min(255) as u8,
        c.month,
        c.day,
        c.hour,
        c.minute,
        c.second,
        0,
        c.weekday,
    ]);
    p[62] = 0xAA;
    p[63] = 0x55;
    p
}

/// The 512-byte frame body: one `[LED, R, G, B]` record per listed LED, in order, zero padded.
pub fn frame_body(records: &[(u8, [u8; 3])]) -> [u8; FRAME_PAGES as usize * LEN] {
    let mut b = [0u8; FRAME_PAGES as usize * LEN];
    for (i, (led, [r, g, bl])) in records.iter().take(MAX_LEDS).enumerate() {
        b[4 * i..4 * i + 4].copy_from_slice(&[*led, *r, *g, *bl]);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_and_pages_match_the_reference_driver() {
        assert_eq!(&command(op::FRAME, 8)[..9], &[0x04, 0x20, 0, 0, 0, 0, 0, 0, 8]);
        assert_eq!(&command(op::CLOCK, 1)[..9], &[0x04, 0x28, 0, 0, 0, 0, 0, 0, 1]);
        let c = clock_page(Clock { year: 2026, month: 12, day: 18, hour: 13, minute: 5, second: 9, weekday: 5 });
        assert_eq!(&c[..11], &[0, 1, 0x5A, 26, 12, 18, 13, 5, 9, 0, 5]);
        assert_eq!(&c[62..], &[0xAA, 0x55]);
        let f = frame_body(&[(1, [255, 0, 0]), (103, [0, 0, 255])]);
        assert_eq!(&f[..8], &[1, 255, 0, 0, 103, 0, 0, 255]);
        assert!(f[8..].iter().all(|b| *b == 0));
    }

    #[test]
    fn no_stored_settings_command_exists() {
        for stored in [0x13, 0x23, 0xF0, 0x11, 0x15, 0x17, 0x19, 0x27, 0x72] {
            assert!(!ALLOWED.contains(&stored), "0x{stored:02X} must not be sendable");
        }
    }
}
