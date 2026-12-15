//! Simulated ATK ACPI driver for tests: answers DSTS/DEVS for the keyboard backlight like the
//! firmware is expected to, and records every call.

use ps_core::{Error, Result};

use crate::acpi::{Acpi, METHOD_DEVS, METHOD_DSTS, PRESENCE, TUF_KB_BRIGHTNESS, TUF_KB_MODE2};

#[derive(Debug, Clone)]
pub struct SimAcpi {
    pub level: u8,
    pub present: bool,
    /// Values written with DEVS.
    pub sets: Vec<u32>,
    pub gets: u32,
    pub fail: bool,
    /// Lighting-mode payloads written to the mode device (`[cmd, mode, r, g, b, speed]`).
    pub modes: Vec<[u8; 6]>,
}

impl SimAcpi {
    pub fn new(level: u8) -> Self {
        Self { level, present: true, sets: Vec::new(), gets: 0, fail: false, modes: Vec::new() }
    }
}

impl Acpi for SimAcpi {
    fn call(&mut self, method: u32, args: &[u8]) -> Result<u32> {
        if self.fail {
            return Err(Error::Hid("ATK driver error".into()));
        }
        if method == METHOD_DEVS && args.len() == 10 && args[..4] == TUF_KB_MODE2.to_le_bytes() {
            self.modes.push(args[4..10].try_into().expect("six bytes"));
            return Ok(1);
        }
        if args.len() != 8 {
            return Err(Error::Hid("bad argument length".into()));
        }
        let dev = u32::from_le_bytes([args[0], args[1], args[2], args[3]]);
        let val = u32::from_le_bytes([args[4], args[5], args[6], args[7]]);
        if dev != TUF_KB_BRIGHTNESS {
            return Ok(0xFFFF_FFFE); // "unsupported device" as ASUS firmware answers
        }
        match method {
            METHOD_DSTS => {
                self.gets += 1;
                Ok(if self.present { PRESENCE | u32::from(self.level) } else { 0 })
            }
            METHOD_DEVS => {
                self.sets.push(val);
                if val & 0x80 != 0 {
                    self.level = (val & 0x7F).min(3) as u8;
                }
                Ok(1)
            }
            _ => Err(Error::Hid("unknown method".into())),
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lighting_mode_is_set_temporarily_and_only_once() {
        use crate::acpi::{Mode, Speed};
        let mut b = crate::Backlight::new(SimAcpi::new(3));
        assert!(b.ensure_mode(Mode::Breathe, Speed::Slow).unwrap());
        assert!(!b.ensure_mode(Mode::Breathe, Speed::Slow).unwrap(), "same mode: nothing sent");
        assert!(b.ensure_mode(Mode::Static, Speed::Normal).unwrap());
        let sim = b.into_inner();
        // B3 = set (never B4, save to BIOS); white; Linux/G-Helper mode and speed numbers.
        assert_eq!(sim.modes, vec![[0xB3, 1, 0xFF, 0xFF, 0xFF, 0xE1], [0xB3, 0, 0xFF, 0xFF, 0xFF, 0xEB]]);
        assert!(sim.sets.is_empty(), "the level is untouched");
    }
}
