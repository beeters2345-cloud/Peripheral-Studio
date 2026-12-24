//! ASUS Aura USB keyboards, mice, the Throne stand, the Balteus mat and the Aura Terminal.
//! Facts: OpenRGB (AsusAuraUSBController) and SignalRGB's plugins; G-Helper for the 14-key limit.

use ps_core::Result;
use ps_devices::DirectParams;

use super::{ANY, Guard, Px, Rule, Wire, out};

/// Per-key frame: `C0 81 {n}` with records of key code and colour. The last byte of a full
/// packet is lost on some boards, so 14 records are sent instead of 15.
pub struct Keys {
    pub leds: Vec<u16>,
}

const PER_PACKET: usize = 14;

impl Wire for Keys {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(65, &[0, 0xC0, 0x81, ANY, 0])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        for chunk in self.leds.chunks(PER_PACKET) {
            let mut r = vec![0, 0xC0, 0x81, chunk.len() as u8, 0];
            for l in chunk {
                r.push(*l as u8);
                r.extend(c[usize::from(*l)]);
            }
            io.write(65, &r)?;
            io.read(5)?;
        }
        Ok(())
    }
}

/// Static colour per zone (0 logo, 1 wheel, 2 underglow). Applied at once, not saved.
pub struct Mouse {
    leds: Vec<u16>,
    brightness: u8,
    /// Gladius II PNK LTD has one more byte before the colour.
    gap: bool,
    sent: Vec<Option<Px>>,
}

impl Mouse {
    pub fn new(leds: Vec<u16>, p: &DirectParams) -> Self {
        Self { sent: vec![None; leds.len()], leds, brightness: p.opt("brightness", 4) as u8, gap: p.opt("gap", 0) != 0 }
    }
}

impl Wire for Mouse {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(65, &[0, 0x51, 0x28, ANY, 0, 0])];
        R
    }
    fn begin(&mut self, _io: &mut Guard) -> Result<()> {
        self.sent.fill(None);
        Ok(())
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        // Every zone again when nothing changed: that is the two-second refresh.
        let refresh = self.leds.iter().zip(&self.sent).all(|(l, s)| *s == Some(c[usize::from(*l)]));
        for (i, l) in self.leds.iter().enumerate() {
            let px = c[usize::from(*l)];
            if !refresh && self.sent[i] == Some(px) {
                continue;
            }
            let mut r = vec![0, 0x51, 0x28, *l as u8, 0, 0, self.brightness];
            if self.gap {
                r.push(0);
            }
            r.extend(px);
            io.write(65, &r)?;
            io.read(5)?;
            self.sent[i] = Some(px);
        }
        Ok(())
    }
}

/// Newer mice with a direct frame: `51 29 {n} 00 {first}`, five lights per packet.
pub struct MouseDirect {
    pub count: usize,
}

impl Wire for MouseDirect {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(65, &[0, 0x51, 0x29, ANY, 0])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        for (i, chunk) in c[..self.count].chunks(5).enumerate() {
            let mut r = vec![0, 0x51, 0x29, chunk.len() as u8, 0, (i * 5) as u8];
            r.extend(chunk.iter().flatten());
            io.write(65, &r)?;
            io.read(5)?;
        }
        Ok(())
    }
}

fn records(head: &[u8], c: &[Px]) -> Vec<u8> {
    let mut r = head.to_vec();
    for px in c {
        r.push(0);
        r.extend(px);
    }
    r
}

/// ROG Throne: 18 lights in two packets (15 and 3).
pub struct Stand;

impl Wire for Stand {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(65, &[0, 0xC0, 0x81, ANY, 0, 0])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        io.write(65, &records(&[0, 0xC0, 0x81, 0, 0], &c[..15.min(c.len())]))?;
        io.write(65, &records(&[0, 0xC0, 0x81, 1, 0], c.get(15..).unwrap_or(&[])))
    }
}

/// ROG Balteus: 15 lights in one packet, report id EE.
pub struct Mat;

impl Wire for Mat {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(65, &[0xEE, 0xC0, 0x81, 0, 0, 0])];
        R
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        io.write(65, &records(&[0xEE, 0xC0, 0x81, 0, 0], &c[..15.min(c.len())]))
    }
}

/// ROG Aura Terminal: only its own logo (channel 4). What hangs on its strip ports is unknown.
pub struct Terminal;

impl Wire for Terminal {
    fn rules(&self) -> &'static [Rule] {
        const R: &[Rule] = &[out(65, &[0xEC, 0x3B, ANY, 0, 0xFF]), out(65, &[0xEC, 0x40, 0x04, 0, 1]), out(65, &[0xEC, 0x40, 0x84, 0, 0])];
        R
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        (0..5).try_for_each(|i| io.write(65, &[0xEC, 0x3B, i, 0, 0xFF]))
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        let [r, g, b] = c[0];
        io.write(65, &[0xEC, 0x40, 0x04, 0, 1, r, g, b])?;
        io.write(65, &[0xEC, 0x40, 0x84])
    }
}
