//! A simulated Razer device for tests: answers every allowed command, records what it received,
//! keeps a frame buffer, DPI and polling rate, and can be told to stay busy or fail.

use std::sync::{Arc, Mutex};

use ps_core::{Error, Result};

use crate::device::Io;
use crate::protocol::{self as p, REPORT_LEN};

#[derive(Debug, Default)]
pub struct State {
    pub received: Vec<[u8; REPORT_LEN]>,
    pub frame: Vec<[u8; 3]>,
    pub custom_mode: bool,
    pub dpi: (u16, u16),
    pub poll_code: u8,
    pub battery_raw: u8,
    pub charging: bool,
    /// The only transaction id the device answers to.
    pub tid: u8,
    pub busy_replies: u32,
    pub unplugged: bool,
    /// LEDs per frame row; 0 means the whole frame is one row.
    pub cols: usize,
    /// Per-LED devices: colour, on and static state by LED id.
    pub led_rgb: std::collections::BTreeMap<u8, [u8; 3]>,
    pub led_on: std::collections::BTreeSet<u8>,
    pub led_static: std::collections::BTreeSet<u8>,
    pending: Option<[u8; REPORT_LEN]>,
}

#[derive(Clone)]
pub struct SimDevice(pub Arc<Mutex<State>>);

impl SimDevice {
    pub fn new(tid: u8, leds: usize) -> Self {
        SimDevice(Arc::new(Mutex::new(State { tid, frame: vec![[0; 3]; leds], dpi: (800, 800), poll_code: 0x01, battery_raw: 128, ..Default::default() })))
    }

    pub fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap()
    }
}

impl Io for SimDevice {
    fn set_feature(&mut self, report: &[u8]) -> Result<()> {
        let mut s = self.0.lock().unwrap();
        if s.unplugged {
            return Err(Error::Hid("device disconnected".into()));
        }
        let mut r = [0u8; REPORT_LEN];
        r.copy_from_slice(&report[1..=REPORT_LEN]);
        s.received.push(r);
        let mut reply = r;
        let args = &r[8..88];
        let ok = r[1] == s.tid && p::crc(&r) == r[88];
        reply[0] = if ok { 2 } else { 4 };
        if ok {
            match (r[6], r[7]) {
                (0x00, 0x81) => {
                    reply[8] = 1;
                    reply[9] = 3;
                }
                (0x07, 0x80) => reply[9] = s.battery_raw,
                (0x07, 0x84) => reply[9] = s.charging as u8,
                (0x04, 0x85) => {
                    reply[9..11].copy_from_slice(&s.dpi.0.to_be_bytes());
                    reply[11..13].copy_from_slice(&s.dpi.1.to_be_bytes());
                }
                (0x04, 0x05) => s.dpi = (u16::from_be_bytes([args[1], args[2]]), u16::from_be_bytes([args[3], args[4]])),
                (0x00, 0x85) => reply[8] = s.poll_code,
                (0x00, 0x05) => s.poll_code = args[0],
                (0x00, 0xC0) => reply[9] = s.poll_code,
                (0x00, 0x40) => s.poll_code = args[1],
                (0x0F, 0x03) | (0x03, 0x0B) | (0x03, 0x0C) => {
                    let (first, last, rgb) = match r[7] {
                        0x0C => (args[0], args[1], &args[2..]),
                        0x0B => (args[2], args[3], &args[4..]),
                        _ => (args[3], args[4], &args[5..]),
                    };
                    let row = match r[7] {
                        0x0C => 0,
                        0x0B => args[1],
                        _ => args[2],
                    } as usize;
                    let width = if s.cols > 0 { s.cols } else { s.frame.len() };
                    for (i, led) in (first..=last).enumerate() {
                        let idx = row * width + led as usize;
                        if idx < s.frame.len() {
                            s.frame[idx] = [rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2]];
                        }
                    }
                }
                (0x0F, 0x02) | (0x03, 0x0A) => s.custom_mode = true,
                (0x03, 0x01) => {
                    s.led_rgb.insert(args[1], [args[2], args[3], args[4]]);
                }
                (0x03, 0x00) => {
                    s.led_on.insert(args[1]);
                }
                (0x03, 0x02) => {
                    s.led_static.insert(args[1]);
                }
                _ => reply[0] = 5,
            }
        }
        reply[88] = p::crc(&reply);
        s.pending = Some(reply);
        Ok(())
    }

    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        let mut s = self.0.lock().unwrap();
        if s.unplugged {
            return Err(Error::Hid("device disconnected".into()));
        }
        let mut reply = s.pending.ok_or_else(|| Error::Hid("nothing to read".into()))?;
        if s.busy_replies > 0 {
            s.busy_replies -= 1;
            reply[0] = 1;
        }
        buf[1..=REPORT_LEN].copy_from_slice(&reply);
        Ok(REPORT_LEN + 1)
    }
}
