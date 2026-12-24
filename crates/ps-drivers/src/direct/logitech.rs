//! Logitech HID++ 2.0 lighting: colour zones (features 8070 and 8071) and per-key frames (8080
//! and 8081). Feature numbers are looked up on the device, never assumed.
//! Facts: Solaar, OpenRGB (LogitechController) and SignalRGB's plugins. Feature 8100 (onboard
//! memory) is never opened, and colours are written to volatile memory only.

use ps_core::{Error, Result};
use ps_devices::DirectParams;

use super::{ANY, Guard, Px, Rule, Wire, out};

const LONG: u8 = 0x11;
/// Marks our requests so replies to other software are not mistaken for ours.
const SW: u8 = 0x0A;

/// Every HID++ request goes through [`call`], which only ever addresses the root feature and a
/// lighting feature found through it.
const RULES: &[Rule] = &[out(20, &[LONG as i16, 0xFF, ANY, ANY]), out(64, &[0x12, 0xFF, ANY, ANY, 0])];

/// Sends function `f` of feature `idx` and returns the reply's parameters.
fn call(io: &mut Guard, idx: u8, f: u8, args: &[u8]) -> Result<Vec<u8>> {
    let tag = f << 4 | SW;
    let mut r = vec![LONG, 0xFF, idx, tag];
    r.extend(args);
    io.write(20, &r)?;
    // Movement and battery notifications share the pipe; skip them.
    for _ in 0..12 {
        match io.read(100)? {
            Some(a) if a.len() >= 5 && a[2] == idx && a[3] == tag => return Ok(a[4..].to_vec()),
            Some(a) if a.len() >= 6 && matches!(a[2], 0xFF | 0x8F) && a[3] == idx && a[4] == tag => {
                return Err(Error::Reply(format!("HID++ error {:02X}", a[5])));
            }
            Some(_) => {}
            None => break,
        }
    }
    Err(Error::Reply("the device did not answer (asleep or out of range?)".into()))
}

/// Index of a feature page, 0 when the device lacks it.
fn feature(io: &mut Guard, page: u16) -> Result<u8> {
    let [hi, lo] = page.to_be_bytes();
    Ok(call(io, 0, 0, &[hi, lo])?.first().copied().unwrap_or(0))
}

fn need(io: &mut Guard, page: u16) -> Result<u8> {
    match feature(io, page)? {
        0 => Err(Error::Unsupported(format!("the device has no HID++ feature {page:04X}"))),
        i => Ok(i),
    }
}

struct Zone {
    index: u8,
    /// What the device says the zone is: 1 primary, 2 logo, 3 left, 4 right, 5 combined, 6… .
    location: u16,
    fixed: u8,
}

/// Mice, headsets and zone keyboards. LED numbers are the location codes the device reports for
/// its zones, or with option `by_index` the zone numbers.
pub struct Zones {
    by_index: bool,
    drawn: Vec<u16>,
    feature: u8,
    v2: bool,
    zones: Vec<Zone>,
}

impl Zones {
    pub fn new(p: &DirectParams, drawn: Vec<u16>) -> Self {
        Self { drawn, by_index: p.opt("by_index", 0) != 0, feature: 0, v2: false, zones: Vec::new() }
    }
}

impl Wire for Zones {
    fn rules(&self) -> &'static [Rule] {
        RULES
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        self.zones.clear();
        self.feature = feature(io, 0x8071)?;
        self.v2 = self.feature != 0;
        if !self.v2 {
            self.feature = need(io, 0x8070)?;
        }
        let f = self.feature;
        let count = if self.v2 { call(io, f, 0, &[0xFF, 0xFF, 0])?.get(2).copied() } else { call(io, f, 0, &[])?.first().copied() };
        for i in 0..count.unwrap_or(0).min(16) {
            // The 8071 answer has one more leading byte.
            let (r, o) = if self.v2 { (call(io, f, 0, &[i, 0xFF, 0])?, 1) } else { (call(io, f, 1, &[i, 0xFF, 0])?, 0) };
            let location = u16::from_be_bytes([r[1 + o], r[2 + o]]);
            for fx in 0..r[3 + o].min(32) {
                let e = call(io, f, if self.v2 { 0 } else { 2 }, &[i, fx, 0])?;
                // Effect type 1 is one fixed colour.
                if e[2] == 0 && e[3] == 1 {
                    self.zones.push(Zone { index: i, location, fixed: fx });
                    break;
                }
            }
        }
        if self.zones.is_empty() {
            return Err(Error::Unsupported("the device lists no zone with a fixed colour".into()));
        }
        if self.v2 { call(io, f, 5, &[1, 3, 5])? } else { call(io, f, 8, &[1, 1])? };
        Ok(())
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        for z in &self.zones {
            // The G213 also lists the whole keyboard as zone 0; writing it would undo the others.
            if self.by_index && !self.drawn.contains(&u16::from(z.index)) {
                continue;
            }
            let slot = if self.by_index { usize::from(z.index) } else { usize::from(z.location) };
            // A zone the drawing does not have follows the first drawn light.
            let [r, g, b] = c.get(slot).or_else(|| c.iter().find(|p| **p != [0; 3])).copied().unwrap_or([0; 3]);
            // Last byte: where it is kept. 8070 uses 0 and 8071 uses 1 for volatile memory.
            let args = [z.index, z.fixed, r, g, b, 0, 0, 0, 0, 0, 0, 0, u8::from(self.v2)];
            call(io, self.feature, if self.v2 { 1 } else { 3 }, &args)?;
        }
        Ok(())
    }
    fn release(&mut self, io: &mut Guard) -> Result<()> {
        match (self.feature, self.v2) {
            (0, _) => {}
            (f, true) => drop(call(io, f, 5, &[1, 0, 0])?),
            (f, false) => drop(call(io, f, 8, &[0, 0])?),
        }
        Ok(())
    }
}

/// G413, G513, G910 and Pro keyboards. LEDs below 256 are key codes; other groups start at 256
/// (media keys), 288 (G keys), 320 (logo) and 352 (indicators).
pub struct PerKey {
    pub leds: Vec<u16>,
    pub feature: u8,
}

/// First LED number of each group and the group's code on the wire.
const GROUPS: [(u16, u8); 5] = [(0, 0x01), (256, 0x02), (288, 0x04), (320, 0x10), (352, 0x40)];

fn group(led: u16) -> (u16, u8) {
    GROUPS.into_iter().rev().find(|(first, _)| led >= *first).unwrap_or(GROUPS[0])
}

impl Wire for PerKey {
    fn rules(&self) -> &'static [Rule] {
        RULES
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        self.feature = need(io, 0x8080)?;
        Ok(())
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        for (first, code) in GROUPS {
            let mine: Vec<u16> = self.leds.iter().copied().filter(|l| group(*l).1 == code).collect();
            let (id, len, per) = if code == 0x01 { (0x12, 64, 14) } else { (LONG, 20, 3) };
            for chunk in mine.chunks(per) {
                let mut r = vec![id, 0xFF, self.feature, 0x30 | SW, 0, code, 0, chunk.len() as u8];
                for l in chunk {
                    r.push((l - first) as u8);
                    r.extend(c[usize::from(*l)]);
                }
                io.write(len, &r)?;
                io.pause(1);
            }
        }
        call(io, self.feature, 5, &[]).map(drop)
    }
}

/// G815, G813, G915 and TKL on the cable. LED numbers are the feature's own light numbers.
pub struct PerKeyV2 {
    pub leds: Vec<u16>,
    pub feature: u8,
}

impl Wire for PerKeyV2 {
    fn rules(&self) -> &'static [Rule] {
        RULES
    }
    fn begin(&mut self, io: &mut Guard) -> Result<()> {
        self.feature = need(io, 0x8081)?;
        // Both effect zones (keys and logo) step back so the per-key colours show.
        let fx = need(io, 0x8071)?;
        for zone in 0..2 {
            let mut a = [0u8; 13];
            a[0] = zone;
            a[12] = 1;
            call(io, fx, 1, &a)?;
        }
        Ok(())
    }
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()> {
        // Lights with the same colour share a packet: function 6 takes one colour and up to 13
        // lights, function 1 takes four lights with their own colours.
        let mut by_colour: std::collections::BTreeMap<Px, Vec<u8>> = Default::default();
        for l in &self.leds {
            by_colour.entry(c[usize::from(*l)]).or_default().push(*l as u8);
        }
        let mut single = Vec::new();
        for (px, lights) in by_colour {
            for chunk in lights.chunks(13) {
                if chunk.len() <= 4 {
                    single.extend(chunk.iter().map(|l| [*l, px[0], px[1], px[2]]));
                    continue;
                }
                let mut a = px.to_vec();
                a.extend(chunk);
                // FF ends a short list.
                if a.len() < 16 {
                    a.push(0xFF);
                }
                call(io, self.feature, 6, &a)?;
            }
        }
        for chunk in single.chunks(4) {
            let mut a: Vec<u8> = chunk.iter().flatten().copied().collect();
            if a.len() < 16 {
                a.push(0xFF);
            }
            call(io, self.feature, 1, &a)?;
        }
        call(io, self.feature, 7, &[]).map(drop)
    }
}
