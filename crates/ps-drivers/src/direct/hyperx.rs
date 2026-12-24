//! HyperX: the `04 F2` colour frame, the older report 07, and mice.
//! Facts: OpenRGB (HyperXKeyboardController, HyperXMouseController) and SignalRGB's plugins.

use ps_core::Result;

use super::{ANY, Guard, Px, Rule, Wire, feat};

/// `04 F2` start packet, then 16 records of `81 R G B` per packet.
pub struct Frame {
    pub packets: usize,
    /// Packet count the start report announces (byte 9).
    pub start: u8,
}

impl Wire for Frame {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[feat(65, &[0, 0x04, 0xF2, 0, 0, 0, 0, 0, 0]), feat(65, &[0, 0x81])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        io.feature(65, &[0, 0x04, 0xF2, 0, 0, 0, 0, 0, 0, self.start])?;
        for p in 0..self.packets {
            let mut r = vec![0];
            for i in p * 16..p * 16 + 16 {
                r.push(0x81);
                r.extend(c.get(i).copied().unwrap_or([0; 3]));
            }
            io.feature(65, &r)?;
        }
        Ok(())
    }
}

/// Pulsefire Haste: one light.
pub struct Haste;

impl Wire for Haste {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[feat(65, &[0, 0x04, 0xF2, 0, 0, 0, 0, 0, 0x02, 0]), feat(65, &[0, 0x81, ANY, ANY, ANY, 0, 0, 0, 0x02, 0])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let [r, g, b] = c[0];
        io.feature(65, &[0, 0x04, 0xF2, 0, 0, 0, 0, 0, 0x02])?;
        io.feature(65, &[0, 0x81, r, g, b, 0, 0, 0, 0x02])
    }
}

/// Alloy FPS RGB and Alloy Elite RGB: one 264-byte report per colour, one byte per key.
/// The Elite's light bar (LEDs 256 to 277) has its own report.
pub struct Report07 {
    pub bar: bool,
}

pub const BAR: usize = 256;
const BAR_RED: [u8; 22] = [0x08, 0x48, 0x88, 0x09, 0x89, 0x0A, 0x8A, 0x0B, 0x8B, 0x0C, 0x8C, 0x0D, 0x8D, 0x0E, 0x8F, 0x8E, 0x0F, 0x4F, 0x92, 0x13, 0x93, 0x12];
const BAR_GREEN: [u8; 22] = [0x29, 0x28, 0x78, 0x19, 0x79, 0x1A, 0x7A, 0x1B, 0x7B, 0x1C, 0x7C, 0x1D, 0x7D, 0x1E, 0x6E, 0x7E, 0x1F, 0x6F, 0x82, 0x23, 0x83, 0x22];
const BAR_BLUE: [u8; 22] = [0x39, 0x38, 0x68, 0x3A, 0x69, 0x2A, 0x6A, 0x2B, 0x6B, 0x2C, 0x6C, 0x2D, 0x6D, 0x2E, 0x5E, 0x5D, 0x2F, 0x5F, 0x72, 0x33, 0x73, 0x32];

impl Wire for Report07 {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[feat(264, &[0x07, 0x16, ANY, 0xA0])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        for ch in 0..3 {
            let mut r = vec![0u8; 264];
            r[..4].copy_from_slice(&[0x07, 0x16, ch as u8 + 1, 0xA0]);
            for (b, px) in r[4..260].iter_mut().zip(c) {
                *b = px[ch];
            }
            io.feature(264, &r)?;
            io.pause(5);
        }
        if self.bar {
            let mut r = vec![0u8; 264];
            r[..4].copy_from_slice(&[0x07, 0x16, 0x04, 0xA0]);
            for (i, px) in c.iter().skip(BAR).take(22).enumerate() {
                for (t, v) in [BAR_RED, BAR_GREEN, BAR_BLUE].iter().zip(px) {
                    r[usize::from(t[i])] = *v;
                }
            }
            io.feature(264, &r)?;
            io.pause(5);
        }
        Ok(())
    }
}

/// Pulsefire FPS Pro, Core (one light) and Raid (two): `07 0A` and the colours, A0 at byte 8.
pub struct MouseColour {
    pub zones: usize,
}

impl Wire for MouseColour {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[feat(264, &[0x07, 0x0A, ANY, ANY, ANY, ANY, ANY, ANY, 0xA0, 0])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = [0x07, 0x0A, 0, 0, 0, 0, 0, 0, 0xA0];
        for (i, px) in c.iter().take(self.zones).enumerate() {
            r[2 + 3 * i..5 + 3 * i].copy_from_slice(px);
        }
        io.feature(264, &r)
    }
}

/// Pulsefire Surge: a 32-light ring in planes and the logo.
pub struct Surge;

impl Wire for Surge {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[feat(264, &[0x07, 0x14, 0, 0xA0])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let mut r = vec![0u8; 264];
        r[..4].copy_from_slice(&[0x07, 0x14, 0, 0xA0]);
        for (i, px) in c.iter().take(32).enumerate() {
            for ch in 0..3 {
                r[0x08 + 0x20 * ch + i] = px[ch];
            }
        }
        if let Some(logo) = c.get(32) {
            r[0x6C..0x6F].copy_from_slice(logo);
        }
        io.feature(264, &r)
    }
}
