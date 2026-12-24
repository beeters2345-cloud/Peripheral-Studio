//! SteelSeries mice and keyboards.
//! Facts: OpenRGB (SteelSeriesController), rivalcfg's documentation and SignalRGB's plugins.
//! Nothing here saves: the save commands are on the permanent forbidden list.

use ps_core::Result;

use super::{ANY, Guard, Px, Rule, Wire, feat, out};

/// Aerox 3, 5 and 9 on the cable: one packet per zone, zone chosen by a bit.
pub struct Aerox {
    pub leds: Vec<u16>,
}

impl Wire for Aerox {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(65, &[0, 0x21, ANY])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        for l in self.leds.iter().map(|l| usize::from(*l)).filter(|l| *l < 3) {
            let mut r = [0u8; 12];
            r[1] = 0x21;
            r[2] = 1 << l;
            r[3 + 3 * l..6 + 3 * l].copy_from_slice(&c[l]);
            io.write(65, &r)?;
        }
        Ok(())
    }
}

/// Rival 5: ten lights in one feature report.
pub struct Rival5;

impl Wire for Rival5 {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[feat(65, &[0, 0x21, 0xFF, 0x03])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = vec![0, 0x21, 0xFF, 0x03];
        r.extend(c.iter().take(10).flatten());
        io.feature(65, &r)
    }
}

/// Rival 3: zones 1 to 4 (LED numbers 0 to 3), full brightness.
pub struct Rival3 {
    pub leds: Vec<u16>,
}

impl Wire for Rival3 {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(8, &[0, 0x05, 0, ANY])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        for l in &self.leds {
            let [r, g, b] = c[usize::from(*l)];
            io.write(8, &[0, 0x05, 0, *l as u8 + 1, r, g, b, 0x64])?;
        }
        Ok(())
    }
}

/// Rival 100, 106 and 110: one light.
pub struct Rival100;

impl Wire for Rival100 {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(10, &[0, 0x05, 0])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let [r, g, b] = c[0];
        io.write(10, &[0, 0x05, 0, r, g, b])
    }
}

/// Rival 300: logo and wheel.
pub struct Rival300 {
    pub leds: Vec<u16>,
}

impl Wire for Rival300 {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(10, &[0, 0x08, ANY])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        for l in &self.leds {
            let [r, g, b] = c[usize::from(*l)];
            io.write(10, &[0, 0x08, *l as u8 + 1, r, g, b])?;
        }
        Ok(())
    }
}

/// Sensei 310 and Ten, Rival 310: logo (0) and wheel (1), as a one-colour effect.
pub struct Sensei {
    pub leds: Vec<u16>,
}

impl Wire for Sensei {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(66, &[0, 0x5B, 0, ANY])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        for l in &self.leds {
            let mut r = [0u8; 66];
            r[1] = 0x5B;
            r[3] = *l as u8;
            r[1 + 0x13] = 1;
            r[1 + 0x1B] = 1;
            r[1 + 0x1C..1 + 0x1F].copy_from_slice(&c[usize::from(*l)]);
            r[1 + 0x1F..1 + 0x22].copy_from_slice(&c[usize::from(*l)]);
            io.write(66, &r)?;
        }
        Ok(())
    }
}

/// Apex 3 TKL: eight areas in one packet.
pub struct Apex3;

impl Wire for Apex3 {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(65, &[0, 0x21, 0xFF])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = vec![0, 0x21, 0xFF];
        r.extend(c.iter().take(8).flatten());
        io.write(65, &r)
    }
}

/// Apex M750: per-key frame of 128 positions.
pub struct ApexM750;

impl Wire for ApexM750 {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[
            feat(513, &[0, 0, 0, 0, 0x01, 0, 0x85, 0]),
            feat(513, &[0, 0, 0, 0, 0x03, 0x01, 0, 0xFF, 0]),
            feat(513, &[0, 0, 0, 0x01, 0x8E, 0x01, 0x03, 0x06, 0x16]),
        ];
        R
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        io.feature(513, &[0, 0, 0, 0, 0x01, 0, 0x85])?;
        io.feature(513, &[0, 0, 0, 0, 0x03, 0x01, 0, 0xFF])?;
        io.feature(513, &[0, 0, 0, 0, 0x01, 0, 0x85])
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = vec![0, 0, 0, 0x01, 0x8E, 0x01, 0x03, 0x06, 0x16];
        r.extend(c.iter().take(128).flatten());
        io.feature(513, &r)
    }
}
