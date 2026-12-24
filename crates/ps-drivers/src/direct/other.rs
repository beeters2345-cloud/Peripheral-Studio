//! Roccat, Cooler Master and EVGA devices.
//! Facts: OpenRGB's controllers of the same names and SignalRGB's plugins.

use ps_core::Result;

use super::{ANY, Guard, Px, Rule, Wire, feat, out};

const ROCCAT: &[Rule] = &[feat(6, &[0x0E, 0x06, 0x01, ANY, 0x00, 0xFF]), feat(46, &[0x0D, 0x2E]), feat(122, &[0x0D, 0x7A]), feat(11, &[0x0D, 0x0B])];

fn roccat_control(io: &mut Guard, on: bool) -> Result<()> {
    io.feature(6, &[0x0E, 0x06, 0x01, u8::from(on), 0, 0xFF])?;
    // The mouse reports 1 at byte 1 of report 4 when it is ready again.
    for _ in 0..5 {
        if io.get_feature(0x04, 4).is_ok_and(|r| r.get(1) == Some(&1)) {
            break;
        }
        io.pause(10);
    }
    Ok(())
}

/// Burst Pro and Kone Pro: colours in light order.
pub struct RoccatStrip {
    pub count: usize,
}

impl Wire for RoccatStrip {
    fn rules(&self) -> &'static [Rule] {
        ROCCAT
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        roccat_control(io, true)
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = vec![0x0D, 0x0B];
        r.extend(c.iter().take(self.count.min(3)).flatten());
        io.feature(11, &r)
    }
    fn release(&mut self, io: &mut Guard) -> Result<()> {
        roccat_control(io, false)
    }
}

/// Kone Aimo: 11 lights, four bytes each.
pub struct KoneAimo;

impl Wire for KoneAimo {
    fn rules(&self) -> &'static [Rule] {
        ROCCAT
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        roccat_control(io, true)
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = vec![0x0D, 0x2E];
        for px in c.iter().take(11) {
            r.extend(px);
            r.push(0);
        }
        io.feature(46, &r)
    }
    fn release(&mut self, io: &mut Guard) -> Result<()> {
        roccat_control(io, false)
    }
}

/// Kone XP: 20 lights, six bytes each.
pub struct KoneXp;

impl Wire for KoneXp {
    fn rules(&self) -> &'static [Rule] {
        ROCCAT
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        roccat_control(io, true)
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = vec![0x0D, 0x7A];
        for px in c.iter().take(20) {
            r.extend(px);
            r.extend([0xFF; 3]);
        }
        io.feature(122, &r)
    }
    fn release(&mut self, io: &mut Guard) -> Result<()> {
        roccat_control(io, false)
    }
}

/// Cooler Master MM711: wheel and logo. Not saved (the save command is forbidden).
pub struct Mm711;

impl Wire for Mm711 {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(65, &[0, 0x41, 0x80, 0]), out(65, &[0, 0x51, 0xA8, 0, 0]), out(65, &[0, 0x51, 0x28, 0, 0, 0xB0, 0])];
        R
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        io.write(65, &[0, 0x41, 0x80])?;
        io.read(20)?;
        io.write(65, &[0, 0x51, 0x28, 0, 0, 0xB0])?;
        io.read(20)?;
        Ok(())
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = vec![0, 0x51, 0xA8, 0, 0];
        r.extend(c.iter().take(2).flatten());
        io.write(65, &r)?;
        io.read(5)?;
        Ok(())
    }
}

/// EVGA Z15 and Z20: one large report, brightness and colour per key.
pub struct Evga;

impl Wire for Evga {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[feat(792, &[0x06, 0xEA, 0x02, 0x01, 0, 0, 0, ANY])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = vec![0u8; 792];
        r[..4].copy_from_slice(&[0x06, 0xEA, 0x02, 0x01]);
        for (rec, px) in r[8..].chunks_exact_mut(4).zip(c) {
            rec[0] = 0xFF;
            rec[1..].copy_from_slice(px);
        }
        r[7] = r[8..].iter().fold(0u8, |s, b| s.wrapping_sub(*b));
        io.feature(792, &r)
    }
}
