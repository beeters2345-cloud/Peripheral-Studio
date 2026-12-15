//! A simulated Naga Pro for tests: answers the allow-listed commands like the real mouse is
//! expected to (OpenRazer behaviour), and records every report it receives.

use ps_core::{Error, Result};

use crate::device::Io;
use crate::protocol::{self as p, REPORT_LEN};

#[derive(Debug, Clone)]
pub struct SimNaga {
    pub received: Vec<[u8; REPORT_LEN]>,
    pub firmware: (u8, u8),
    pub brightness: u8,
    pub battery: u8,
    pub charging: bool,
    pub custom_mode: bool,
    pub leds: [[u8; 3]; p::LEDS],
    /// Replies with "busy" this many times before answering.
    pub busy: u32,
    /// Fails the next transaction with a transport error.
    pub unplugged: bool,
    reply: [u8; REPORT_LEN],
}

impl Default for SimNaga {
    fn default() -> Self {
        Self { received: Vec::new(), firmware: (1, 4), brightness: 0x23, battery: 255, charging: false, custom_mode: false, leds: [[0; 3]; p::LEDS], busy: 0, unplugged: false, reply: [0; REPORT_LEN] }
    }
}

impl Io for SimNaga {
    fn set_feature(&mut self, report: &[u8]) -> Result<()> {
        if self.unplugged {
            return Err(Error::Hid("device not connected".into()));
        }
        if report.len() != REPORT_LEN + 1 || report[0] != 0 {
            return Err(Error::Hid(format!("bad report length {}", report.len())));
        }
        let mut r = [0u8; REPORT_LEN];
        r.copy_from_slice(&report[1..]);
        self.received.push(r);
        let mut reply = r;
        reply[0] = if p::crc(&r) != r[88] { 3 } else { 2 };
        let args = &r[8..88];
        match (r[6], r[7]) {
            (0x0F, 0x02) => self.custom_mode = args[2] == 0x08,
            (0x0F, 0x03) => {
                let (first, last) = (args[3] as usize, args[4] as usize);
                for (i, led) in (first..=last.min(p::LEDS - 1)).enumerate() {
                    self.leds[led].copy_from_slice(&args[5 + 3 * i..8 + 3 * i]);
                }
            }
            (0x0F, 0x84) => reply[8 + 2] = self.brightness,
            (0x00, 0x81) => {
                reply[8] = self.firmware.0;
                reply[9] = self.firmware.1;
            }
            (0x07, 0x80) => reply[9] = self.battery,
            (0x07, 0x84) => reply[9] = self.charging as u8,
            _ => reply[0] = 5,
        }
        reply[88] = p::crc(&reply);
        self.reply = reply;
        Ok(())
    }

    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        if self.unplugged {
            return Err(Error::Hid("device not connected".into()));
        }
        let mut r = self.reply;
        if self.busy > 0 {
            self.busy -= 1;
            r[0] = 1;
        }
        buf[0] = 0;
        let n = (buf.len() - 1).min(REPORT_LEN);
        buf[1..1 + n].copy_from_slice(&r[..n]);
        Ok(n + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{FrameResult, Naga, Timing};

    #[test]
    fn identity_and_reads_work_against_the_simulator() {
        let mut n = Naga::new(SimNaga::default(), Timing::instant());
        assert_eq!(n.firmware().unwrap(), "v1.04");
        assert_eq!(n.brightness().unwrap(), 0x23);
        assert_eq!(n.battery().unwrap(), (100, false));
        // Reads never change the lighting mode.
        assert!(!n.into_io().custom_mode);
    }

    #[test]
    fn live_frames_enter_custom_mode_once_and_deduplicate() {
        let mut n = Naga::new(SimNaga::default(), Timing::instant());
        assert_eq!(n.frame([[255, 0, 0], [0, 255, 0], [0, 0, 255]]).unwrap(), FrameResult::Sent);
        assert_eq!(n.frame([[255, 0, 0], [0, 255, 0], [0, 0, 255]]).unwrap(), FrameResult::Unchanged);
        assert_eq!(n.frame([[1, 2, 3], [0, 255, 0], [0, 0, 255]]).unwrap(), FrameResult::Sent);
        let sim = n.into_io();
        assert!(sim.custom_mode);
        assert_eq!(sim.leds, [[1, 2, 3], [0, 255, 0], [0, 0, 255]]);
        let modes = sim.received.iter().filter(|r| r[6] == 0x0F && r[7] == 0x02).count();
        assert_eq!(modes, 1, "one mode switch, then frames only");
        // Nothing stored: no VARSTORE command, no brightness write.
        assert!(sim.received.iter().all(|r| !(r[6] == 0x0F && r[7] == 0x04)));
        assert!(sim.received.iter().filter(|r| r[7] == 0x02).all(|r| r[8] == p::NOSTORE));
    }

    #[test]
    fn frame_rate_is_limited() {
        let t = Timing { frame_interval: std::time::Duration::from_secs(5), ..Timing::instant() };
        let mut n = Naga::new(SimNaga::default(), t);
        assert_eq!(n.frame([[9; 3]; 3]).unwrap(), FrameResult::Sent);
        assert_eq!(n.frame([[8; 3]; 3]).unwrap(), FrameResult::TooSoon);
        assert_eq!(n.into_io().received.len(), 2, "mode switch + one frame");
    }

    #[test]
    fn busy_replies_are_retried_and_errors_reset_live_mode() {
        let mut n = Naga::new(SimNaga { busy: 2, ..Default::default() }, Timing::instant());
        assert_eq!(n.firmware().unwrap(), "v1.04");
        let mut n = Naga::new(SimNaga::default(), Timing::instant());
        n.frame([[1; 3]; 3]).unwrap();
        let mut sim = n.into_io();
        sim.unplugged = true;
        let mut n = Naga::new(sim, Timing::instant());
        assert!(n.frame([[2; 3]; 3]).is_err());
        assert!(!n.is_live());
    }

    #[test]
    fn disallowed_commands_never_reach_the_transport() {
        let mut n = Naga::new(SimNaga::default(), Timing::instant());
        assert!(n.transact(&p::set_brightness(255)).is_err());
        assert!(n.into_io().received.is_empty());
    }
}
