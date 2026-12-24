//! Lighting controllers built into laptops. One USB id covers many laptop models here, so nothing
//! is assumed from it: the controller itself is asked what it is before anything is lit.
//!
//! | Controller | What it tells | Live colours |
//! |---|---|---|
//! | Lenovo Spectrum (048D, 960-byte reports) | every light and its place in a grid | `D0` start, `A1` colours, `D0` stop |
//! | MSI per-key (1038:113A, 524-byte reports) | nothing; the drawing is one measured model | keys to host mode, `0D 00 02`, `0C` colours |
//! | Dell G / Alienware (187C:0550/0551, 33-byte reports) | its platform number | `03 27` colour for a list of zones |
//!
//! Never sent, because they store something or change the laptop's own profile: Lenovo `C8`, `C9`,
//! `CB`, `CE`, `A6`; MSI `09`; Dell `03 21`. The list of what may be sent is in [`allowed`] and
//! checked for every report. Built from public documentation; not yet tested on a laptop.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ps_core::{Art, Collection, DeviceKind, Error, KeyPos, Layout, Result};
use ps_hid::HidIo;

use crate::{FrameResult, LightingDriver};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Spectrum,
    MsiPerKey,
    DellElc,
}

impl Kind {
    pub fn vendor(self) -> &'static str {
        match self {
            Self::Spectrum => "Lenovo",
            Self::MsiPerKey => "MSI",
            Self::DellElc => "Dell",
        }
    }

    fn slug(self) -> &'static str {
        match self {
            Self::Spectrum => "lenovo",
            Self::MsiPerKey => "msi",
            Self::DellElc => "dell",
        }
    }

    /// Feature report id and its size without the id.
    fn report(self) -> (u8, usize) {
        match self {
            Self::Spectrum => (7, 959),
            Self::MsiPerKey => (0x0C, 523),
            Self::DellElc => (0, 33),
        }
    }

    /// What the owner should know before turning it on.
    pub fn notice(self) -> &'static str {
        match self {
            Self::Spectrum => "Close Lenovo Vantage and Legion Space first: only one program can control these lights.",
            Self::MsiPerKey => "This keyboard has no command to return to its earlier effect. After Sync is turned off, it returns when you open SteelSeries GG or restart the laptop. The drawing is of a 17-inch MSI GS76 and GE76; other models have some keys in other places.",
            Self::DellElc => "This controller has no command to return to its earlier colours. After Sync is turned off, they return when you open Alienware Command Center or restart the laptop. It accepts only a few changes per second, so fast effects look stepped.",
        }
    }
}

/// The interface of a laptop lighting controller this module may be able to drive.
pub fn find(cols: &[Collection]) -> Option<(Kind, &Collection)> {
    cols.iter().find_map(|c| {
        let k = match (c.vid, c.pid) {
            (0x048D, p) if (0xC100..=0xCFFF).contains(&p) && c.usage_page == 0xFF89 && c.usage == 7 => Kind::Spectrum,
            (0x1038, 0x113A) if c.interface == 0 && c.usage_page >= 0xFF00 => Kind::MsiPerKey,
            (0x187C, 0x0550 | 0x0551) if c.usage_page >= 0xFF00 => Kind::DellElc,
            _ => return None,
        };
        Some((k, c))
    })
}

pub fn adapter_id(k: Kind, vid: u16, pid: u16) -> String {
    format!("laptop-{}-{vid:04x}-{pid:04x}", k.slug())
}

pub fn is_adapter(a: &str) -> bool {
    crate::experimental() && [Kind::Spectrum, Kind::MsiPerKey, Kind::DellElc].iter().any(|k| a.strip_prefix("laptop-").and_then(|r| r.strip_prefix(k.slug())).is_some_and(|r| r.len() == 10))
}

/// Every report this module can send. Everything else is refused before it reaches the laptop.
fn allowed(k: Kind, b: &[u8]) -> bool {
    match k {
        Kind::Spectrum => b.len() == 960 && b[0] == 7 && matches!(b[1], 0xD1 | 0xC4 | 0xC5 | 0xCA | 0xD0 | 0xA1),
        Kind::MsiPerKey => (b.len() == 524 && matches!(b[0], 0x0E | 0x0C)) || (b.len() == 64 && b[..3] == [0x0D, 0, 2]),
        Kind::DellElc => b.len() == 34 && b[0] == 0 && b[1] == 3 && (b[2] == 0x27 || (b[2] == 0x20 && matches!(b[3], 0 | 2))),
    }
}

/// Bytes of each feature report in a report descriptor, without the report id.
fn feature_sizes(d: &[u8]) -> Option<BTreeMap<u8, usize>> {
    let (mut size, mut count, mut id) = (0u32, 0u32, 0u8);
    let mut stack = Vec::new();
    let mut bits: BTreeMap<u8, usize> = BTreeMap::new();
    let mut i = 0;
    while i < d.len() {
        let b = d[i];
        if b == 0xFE {
            i += 3 + usize::from(*d.get(i + 1)?);
            continue;
        }
        let n = [0, 1, 2, 4][usize::from(b & 3)];
        let v = d.get(i + 1..i + 1 + n)?.iter().rev().fold(0u32, |a, x| a << 8 | u32::from(*x));
        i += 1 + n;
        match b & 0xFC {
            0x74 => size = v,
            0x94 => count = v,
            0x84 => id = v as u8,
            0xA4 => stack.push((size, count, id)),
            0xB4 => (size, count, id) = stack.pop()?,
            0xB0 => {
                let t = bits.entry(id).or_default();
                *t = t.checked_add(usize::try_from(size.checked_mul(count)?).ok()?)?;
            }
            _ => {}
        }
    }
    Some(bits.into_iter().map(|(k, v)| (k, v / 8)).collect())
}

/// What the controller said about itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Description {
    pub kind: Kind,
    pub layout: Layout,
    /// Light code of each slot of the drawing.
    codes: Vec<u16>,
    /// Lenovo: the active profile, which the start and stop commands name.
    profile: u8,
}

impl Description {
    pub fn device_kind(&self) -> DeviceKind {
        if self.layout.keys.len() > 20 { DeviceKind::Keyboard } else { DeviceKind::Other }
    }
}

struct Channel {
    kind: Kind,
    io: Box<dyn HidIo>,
}

impl Channel {
    fn send(&mut self, b: &[u8]) -> Result<()> {
        if !allowed(self.kind, b) {
            return Err(Error::Hid("a command that is not on the laptop allow-list was stopped".into()));
        }
        if self.kind == Kind::MsiPerKey && b.len() == 64 { self.io.write(b) } else { self.io.set_feature(b) }
    }

    fn spectrum(&mut self, op: u8, body: &[u8]) -> Result<()> {
        let mut b = vec![0u8; 960];
        b[..4].copy_from_slice(&[7, op, 0xC0, 3]);
        b[4..4 + body.len()].copy_from_slice(body);
        self.send(&b)
    }

    /// A question to the Lenovo controller and its answer.
    fn ask(&mut self, op: u8, body: &[u8]) -> Result<Vec<u8>> {
        self.spectrum(op, body)?;
        let mut b = vec![0u8; 960];
        b[0] = 7;
        let n = self.io.get_feature(&mut b)?;
        if n < 64 || b[1] != op {
            return Err(Error::Hid("the keyboard's answer does not match the question".into()));
        }
        Ok(b)
    }

    fn dell(&mut self, body: &[u8]) -> Result<Vec<u8>> {
        let mut b = vec![0u8; 34];
        b[1] = 3;
        b[2..2 + body.len()].copy_from_slice(body);
        self.send(&b)?;
        // The controller stops working when it is asked too quickly.
        pause(60);
        let mut a = vec![0u8; 34];
        if self.io.get_feature(&mut a)? < 8 || a[1] != 3 {
            return Err(Error::Hid("the lighting controller stopped answering".into()));
        }
        Ok(a)
    }
}

fn pause(ms: u64) {
    if cfg!(not(test)) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

fn light(id: String, label: &str, x: f32, y: f32, w: f32, h: f32, slot: usize) -> KeyPos {
    KeyPos { id, label: label.into(), x, y, w, h, led: Some(slot as u16), shape: "key".into() }
}

fn drawing(keys: Vec<KeyPos>, kind: &str, accuracy: &str) -> Layout {
    let w = keys.iter().map(|k| k.x + k.w).fold(0.0, f32::max);
    let h = keys.iter().map(|k| k.y + k.h).fold(0.0, f32::max);
    Layout {
        width: w,
        height: h,
        led_slots: keys.len() as u16,
        keys,
        art: Some(Art { kind: kind.into(), outline: format!("M0 0H{w:.2}V{h:.2}H0Z"), parts: Vec::new(), accuracy: accuracy.into() }),
        variants: Vec::new(),
        variant: String::new(),
    }
}

/// Asks the controller what it is. Changes nothing.
fn read(ch: &mut Channel) -> Result<Description> {
    match ch.kind {
        Kind::Spectrum => read_spectrum(ch),
        Kind::MsiPerKey => {
            let keys = MSI_KEYS.iter().enumerate().map(|(i, &(usage, x, y, w, h))| {
                let (id, label) = if usage == 240 { ("Fn", "Fn") } else { crate::lamparray::key_name(usage).unwrap_or(("Key", "")) };
                let u = |v: u16| f32::from(v) / 100.0;
                light(id.into(), label, u(x), u(y), u(w), u(h), i)
            });
            Ok(Description { kind: ch.kind, layout: drawing(keys.collect(), "keyboard", "estimated"), codes: MSI_KEYS.iter().map(|k| u16::from(k.0)).collect(), profile: 0 })
        }
        Kind::DellElc => {
            let a = ch.dell(&[0x20, 2])?;
            let platform = u16::from_be_bytes([a[4], a[5]]);
            let first = match platform {
                0x0C01 | 0x0E03 => 0x00,
                0x0E07 | 0x0E0A => 0x10,
                _ => return Err(Error::Unsupported(format!("the lights of this laptop (platform {platform:04X}) are not documented yet"))),
            };
            let keys = ["Left", "Middle", "Right", "Numpad"].iter().enumerate().map(|(i, n)| light(format!("Zone{}", i + 1), n, i as f32 * 4.0, 0.0, 3.8, 5.0, i));
            Ok(Description { kind: ch.kind, layout: drawing(keys.collect(), "mousepad", "estimated"), codes: (first..first + 4).collect(), profile: 0 })
        }
    }
}

fn read_spectrum(ch: &mut Channel) -> Result<Description> {
    let bad = |m: &str| Error::Hid(format!("the keyboard's description of its lights is not usable: {m}"));
    if ch.ask(0xD1, &[])?[4] != 0 {
        return Err(Error::Unsupported("the keyboard says it does not take part in this kind of lighting".into()));
    }
    let a = ch.ask(0xC4, &[7])?;
    let (rows, cols) = (a[5], usize::from(a[6]));
    if !(1..=16).contains(&rows) || !(1..=32).contains(&cols) {
        return Err(bad(&format!("a grid of {rows} by {cols}")));
    }
    let profile = ch.ask(0xCA, &[])?[4];
    let (mut keys, mut codes): (Vec<KeyPos>, Vec<u16>) = Default::default();
    // The last page holds lights outside the grid, such as the lid logo.
    let pages = (0..rows).map(|r| (7u8, r)).chain([(8, 0)]);
    for (y, (set, index)) in pages.enumerate() {
        let a = ch.ask(0xC5, &[set, index])?;
        let mut before = None;
        for x in 0..cols {
            let at = 6 + 3 * x;
            let code = u16::from_le_bytes([a[at + 1], a[at + 2]]);
            if code != 0 && before == Some(code) {
                // One light behind several grid places: a wide key.
                keys.last_mut().expect("the place before it").w += 1.0;
            } else if code != 0 && !codes.contains(&code) {
                keys.push(light(format!("Light{}", codes.len() + 1), "", x as f32, y as f32, 0.94, 0.94, codes.len()));
                codes.push(code);
            } else {
                before = None;
                continue;
            }
            before = Some(code);
        }
    }
    if codes.is_empty() || codes.len() > (960 - 4) / 5 {
        return Err(bad(&format!("{} lights", codes.len())));
    }
    Ok(Description { kind: Kind::Spectrum, layout: drawing(keys, "keyboard", "estimated"), codes, profile })
}

fn open_channel(cols: &[Collection]) -> Result<Channel> {
    let (kind, c) = find(cols).ok_or_else(|| Error::Hid("the lighting interface was not found".into()))?;
    let io = ps_hid::open(c)?;
    check_size(kind, &io.report_descriptor()?)?;
    Ok(Channel { kind, io: Box::new(io) })
}

/// Controllers with other report sizes speak another protocol (Lenovo's four-zone keyboards).
fn check_size(kind: Kind, descriptor: &[u8]) -> Result<()> {
    let (id, len) = kind.report();
    match feature_sizes(descriptor).and_then(|m| m.get(&id).copied()) {
        Some(n) if n == len => Ok(()),
        _ => Err(Error::Unsupported("this laptop's lighting controller is of another kind".into())),
    }
}

pub fn describe(cols: &[Collection]) -> Result<Description> {
    read(&mut open_channel(cols)?)
}

pub fn open(cols: &[Collection]) -> Result<Laptop> {
    let mut ch = open_channel(cols)?;
    let d = read(&mut ch)?;
    Ok(Laptop { ch, d, last: None })
}

pub struct Laptop {
    ch: Channel,
    d: Description,
    last: Option<(Instant, Vec<[u8; 3]>)>,
}

impl Laptop {
    fn start(&mut self) -> Result<()> {
        match self.d.kind {
            Kind::Spectrum => self.ch.spectrum(0xD0, &[1, self.d.profile]),
            Kind::MsiPerKey => {
                for keys in MSI_REGIONS {
                    let mut b = vec![0u8; 524];
                    b[0] = 0x0E;
                    b[2] = keys.len() as u8;
                    for (i, k) in keys.iter().enumerate() {
                        let at = 4 + 12 * i;
                        // Colour comes from the computer for as long as it sends it.
                        b[at + 9] = 2;
                        b[at + 11] = *k;
                    }
                    b[522..].copy_from_slice(&[0x08, 0x39]);
                    self.ch.send(&b)?;
                    pause(30);
                }
                let mut b = vec![0u8; 64];
                b[..3].copy_from_slice(&[0x0D, 0, 2]);
                self.ch.send(&b)
            }
            Kind::DellElc => Ok(()),
        }
    }

    fn show(&mut self, c: &[[u8; 3]]) -> Result<()> {
        let lit: Vec<(u16, [u8; 3])> = self.d.codes.iter().enumerate().map(|(i, code)| (*code, c.get(i).copied().unwrap_or_default())).collect();
        match self.d.kind {
            Kind::Spectrum => {
                let body: Vec<u8> = lit.iter().flat_map(|(k, [r, g, b])| [k.to_le_bytes()[0], k.to_le_bytes()[1], *r, *g, *b]).collect();
                self.ch.spectrum(0xA1, &body)
            }
            Kind::MsiPerKey => {
                // More than 57 keys in one report are not shown.
                for part in lit.chunks(57) {
                    let mut b = vec![0xFFu8; 524];
                    b[..4].copy_from_slice(&[0x0C, 0, part.len() as u8, 0]);
                    for (i, (k, [r, g, bl])) in part.iter().enumerate() {
                        b[4 + 4 * i..8 + 4 * i].copy_from_slice(&[*k as u8, *r, *g, *bl]);
                    }
                    self.ch.send(&b)?;
                }
                Ok(())
            }
            Kind::DellElc => {
                let mut same: BTreeMap<[u8; 3], Vec<u8>> = BTreeMap::new();
                for (k, c) in lit {
                    same.entry(c).or_default().push(k as u8);
                }
                for ([r, g, b], zones) in same {
                    let mut body = vec![0x27, r, g, b, 0, zones.len() as u8];
                    body.extend(zones);
                    self.ch.dell(&body)?;
                }
                Ok(())
            }
        }
    }
}

impl LightingDriver for Laptop {
    fn frame(&mut self, colours: &[[u8; 3]]) -> Result<FrameResult> {
        let interval = Duration::from_millis(if self.d.kind == Kind::DellElc { 250 } else { 33 });
        match &self.last {
            Some((_, c)) if c == colours => return Ok(FrameResult::Unchanged),
            Some((t, _)) if t.elapsed() < interval => return Ok(FrameResult::TooSoon),
            Some(_) => {}
            None => {
                // Marked before the first command, so a failure half-way is still handed back.
                self.last = Some((Instant::now(), Vec::new()));
                self.start()?;
            }
        }
        self.show(colours)?;
        self.last = Some((Instant::now(), colours.to_vec()));
        Ok(FrameResult::Sent)
    }

    fn live_message(&self) -> &'static str {
        "Live lighting on the laptop's own controller (experimental)."
    }

    fn release(&mut self) -> Result<()> {
        if self.last.take().is_some() && self.d.kind == Kind::Spectrum { self.ch.spectrum(0xD0, &[2, self.d.profile]) } else { Ok(()) }
    }
}

impl Drop for Laptop {
    fn drop(&mut self) {
        let _ = LightingDriver::release(self);
    }
}

/// Light codes the MSI controller knows, by region: letters, Enter, modifiers, number pad.
const MSI_REGIONS: [&[u8]; 4] = [
    &[4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 58, 59, 60, 61, 62, 63],
    &[40, 49, 50, 100, 135, 136, 137, 138, 139, 144, 145],
    &[41, 42, 43, 44, 45, 46, 47, 48, 51, 52, 53, 54, 55, 56, 57, 101, 224, 225, 226, 227, 228, 229, 230, 240],
    &[64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99],
];

/// Keys of the 17-inch MSI keyboard: light code, then x, y, width and height in hundredths of a
/// key. Measured on a photo by the klc-light project (MIT, see THIRD_PARTY_NOTICES.md). The power
/// key is left out: its light follows F1.
#[rustfmt::skip]
const MSI_KEYS: [(u8, u16, u16, u16, u16); 101] = [
    (4, 197, 285, 76, 82), (5, 650, 390, 76, 82), (6, 449, 390, 78, 82), (7, 396, 285, 78, 82), (8, 365, 182, 78, 84), (9, 495, 285, 78, 82), (10, 597, 285, 76, 82),
    (11, 696, 285, 76, 82), (12, 866, 182, 78, 84), (13, 795, 285, 76, 82), (14, 895, 285, 76, 82), (15, 994, 285, 80, 82), (16, 851, 390, 76, 82), (17, 750, 390, 76, 82),
    (18, 966, 182, 76, 84), (19, 1067, 182, 75, 84), (20, 166, 182, 76, 84), (21, 467, 182, 76, 84), (22, 296, 285, 76, 82), (23, 566, 182, 76, 84), (24, 767, 182, 76, 84),
    (25, 549, 390, 78, 82), (26, 266, 182, 78, 84), (27, 350, 390, 76, 82), (28, 665, 182, 78, 84), (29, 250, 390, 76, 82), (30, 147, 76, 76, 84), (31, 245, 76, 76, 84),
    (32, 348, 76, 76, 84), (33, 446, 76, 76, 84), (34, 545, 76, 76, 84), (35, 646, 76, 76, 84), (36, 746, 76, 76, 84), (37, 845, 76, 76, 84), (38, 946, 76, 78, 84),
    (39, 1048, 76, 76, 84), (40, 1300, 285, 216, 82), (41, 0, 0, 71, 55), (42, 1352, 76, 163, 84), (43, 0, 182, 147, 84), (44, 411, 495, 511, 86), (45, 1147, 76, 80, 84),
    (46, 1249, 76, 80, 84), (47, 1170, 182, 76, 84), (48, 1268, 182, 76, 84), (49, 1371, 182, 145, 84), (51, 1096, 285, 76, 82), (52, 1199, 285, 76, 82), (53, 0, 76, 124, 84),
    (54, 946, 390, 82, 82), (55, 1048, 390, 84, 82), (56, 1147, 390, 82, 82), (57, 0, 285, 176, 82), (58, 99, 0, 76, 55), (59, 195, 0, 76, 55), (60, 291, 0, 76, 55),
    (61, 382, 0, 76, 55), (62, 484, 0, 75, 55), (63, 577, 0, 73, 55), (64, 669, 0, 76, 55), (65, 765, 0, 76, 55), (66, 860, 0, 76, 55), (67, 960, 0, 73, 55),
    (68, 1055, 0, 73, 55), (69, 1147, 0, 73, 55), (70, 1558, 0, 63, 55), (71, 1252, 0, 71, 55), (73, 1348, 0, 73, 55), (75, 1648, 0, 67, 55), (76, 1444, 0, 73, 55),
    (78, 1740, 0, 67, 55), (79, 1543, 495, 73, 86), (80, 1335, 495, 71, 86), (81, 1438, 495, 76, 86), (82, 1434, 390, 80, 82), (83, 1558, 76, 63, 84), (84, 1648, 76, 67, 84),
    (85, 1740, 76, 67, 84), (86, 1832, 76, 65, 84), (87, 1832, 182, 65, 185), (88, 1832, 390, 65, 191), (89, 1558, 390, 63, 82), (90, 1648, 390, 67, 82), (91, 1740, 390, 67, 82),
    (92, 1558, 285, 63, 82), (93, 1648, 285, 67, 82), (94, 1740, 285, 67, 82), (95, 1558, 182, 63, 84), (96, 1648, 182, 67, 84), (97, 1740, 182, 67, 84), (98, 1648, 495, 59, 86),
    (99, 1740, 495, 63, 86), (100, 1036, 495, 73, 86), (224, 0, 495, 172, 86), (225, 0, 390, 229, 82), (226, 291, 495, 98, 86), (227, 187, 495, 86, 86), (228, 1233, 495, 73, 86),
    (229, 1249, 390, 163, 82), (230, 931, 495, 82, 86), (240, 1134, 495, 75, 86),
];

#[cfg(test)]
mod tests {
    use super::*;
    use ps_hid::mock::{Mock, Sent};

    /// A pretend controller that answers questions like the documentation says.
    struct Pretend {
        log: Mock,
        kind: Kind,
        asked: Vec<u8>,
        platform: u16,
        silent: bool,
    }

    impl HidIo for Pretend {
        fn set_feature(&mut self, b: &[u8]) -> Result<()> {
            self.asked = b.to_vec();
            self.log.set_feature(b)
        }
        fn get_feature(&mut self, b: &mut [u8]) -> Result<usize> {
            let q = &self.asked;
            if self.silent {
                b.fill(0);
                return Ok(b.len());
            }
            b[..4].copy_from_slice(&q[..4]);
            match (self.kind, q[1], q[2]) {
                (Kind::Spectrum, 0xC4, _) => b[4..7].copy_from_slice(&[7, 2, 5]),
                (Kind::Spectrum, 0xCA, _) => b[4] = 3,
                (Kind::Spectrum, 0xC5, _) => {
                    // Row 0: 1 1 0 2 3; row 1: 4 5 5 5 0; outside the grid: 0x5DD.
                    let row: [u16; 5] = match (q[4], q[5]) {
                        (7, 0) => [1, 1, 0, 2, 3],
                        (7, _) => [4, 5, 5, 5, 0],
                        _ => [0x5DD, 0, 0, 0, 0],
                    };
                    for (i, c) in row.iter().enumerate() {
                        b[6 + 3 * i] = i as u8;
                        b[7 + 3 * i..9 + 3 * i].copy_from_slice(&c.to_le_bytes());
                    }
                }
                (Kind::DellElc, 3, 0x20) => b[4..7].copy_from_slice(&[(self.platform >> 8) as u8, self.platform as u8, 9]),
                _ => {}
            }
            Ok(b.len())
        }
        fn write(&mut self, b: &[u8]) -> Result<()> {
            self.log.write(b)
        }
        fn read(&mut self, _: &mut [u8], _: Duration) -> Result<usize> {
            Ok(0)
        }
    }

    fn open_pretend(kind: Kind, platform: u16) -> (Mock, Result<Laptop>) {
        let log = Mock::new();
        let mut ch = Channel { kind, io: Box::new(Pretend { log: log.clone(), kind, asked: vec![0; 960], platform, silent: false }) };
        let d = read(&mut ch);
        (log, d.map(|d| Laptop { ch, d, last: None }))
    }

    #[test]
    fn lenovo_draws_itself_streams_and_hands_back() {
        let (log, l) = open_pretend(Kind::Spectrum, 0);
        let mut l = l.unwrap();
        assert!(log.take().iter().all(|s| matches!(s.bytes()[1], 0xD1 | 0xC4 | 0xC5 | 0xCA)), "describing changes nothing");
        assert_eq!(l.d.codes, [1, 2, 3, 4, 5, 0x5DD]);
        let k = &l.d.layout.keys;
        assert_eq!((k[0].w, k[4].x, k[4].w, k[5].y), (1.94, 1.0, 2.94, 2.0), "a light behind several places is one wide key");
        let c: Vec<[u8; 3]> = (1..=6).map(|i| [i, 20, 30]).collect();
        assert_eq!(l.frame(&c).unwrap(), FrameResult::Sent);
        let s = log.take();
        assert_eq!((s.len(), &s[0].bytes()[..6]), (2, &[7u8, 0xD0, 0xC0, 3, 1, 3][..]));
        assert_eq!(&s[1].bytes()[..14], &[7, 0xA1, 0xC0, 3, 1, 0, 1, 20, 30, 2, 0, 2, 20, 30]);
        assert_eq!(&s[1].bytes()[29..34], &[0xDD, 5, 6, 20, 30]);
        assert!(s[1].bytes()[34..].iter().all(|b| *b == 0));
        assert_eq!(l.frame(&c).unwrap(), FrameResult::Unchanged);
        assert_eq!(l.frame(&[[0; 3]; 6]).unwrap(), FrameResult::TooSoon);
        drop(l);
        let s = log.take();
        assert_eq!((s.len(), &s[0].bytes()[..6]), (1, &[7u8, 0xD0, 0xC0, 3, 2, 3][..]));
    }

    #[test]
    fn msi_goes_to_host_mode_once_and_never_saves() {
        let (log, l) = open_pretend(Kind::MsiPerKey, 0);
        let mut l = l.unwrap();
        assert!(log.take().is_empty(), "recognising it sends nothing");
        let n = l.d.codes.len();
        assert!(n > 90 && l.d.codes.iter().all(|c| MSI_REGIONS.iter().any(|r| r.contains(&(*c as u8)))));
        let mut c = vec![[9, 8, 7]; n];
        l.frame(&c).unwrap();
        let s = log.take();
        assert_eq!(s.iter().map(|s| (s.bytes()[0], s.bytes().len())).collect::<Vec<_>>(), [(0x0E, 524), (0x0E, 524), (0x0E, 524), (0x0E, 524), (0x0D, 64), (0x0C, 524), (0x0C, 524)]);
        assert!(matches!(s[4], Sent::Output(_)), "the reset is an output report");
        assert_eq!((s[0].bytes()[2], s[1].bytes()[2], s[2].bytes()[2], s[3].bytes()[2]), (42, 11, 24, 36));
        assert_eq!(&s[5].bytes()[..8], &[0x0C, 0, 57, 0, l.d.codes[0] as u8, 9, 8, 7]);
        assert_eq!(usize::from(s[6].bytes()[2]), n - 57);
        c[0] = [0; 3];
        l.last.as_mut().unwrap().0 -= Duration::from_secs(1);
        l.frame(&c).unwrap();
        assert!(log.take().iter().all(|s| s.bytes()[0] == 0x0C));
        drop(l);
        assert!(log.take().is_empty());
    }

    #[test]
    fn dell_needs_a_known_platform_and_groups_equal_colours() {
        assert!(matches!(open_pretend(Kind::DellElc, 0x0999).1, Err(Error::Unsupported(_))));
        let (log, l) = open_pretend(Kind::DellElc, 0x0E07);
        let mut l = l.unwrap();
        assert_eq!(l.d.codes, [0x10, 0x11, 0x12, 0x13]);
        assert_eq!(log.take().len(), 1);
        l.frame(&[[1, 1, 1], [2, 2, 2], [1, 1, 1], [1, 1, 1]]).unwrap();
        let s = log.take();
        assert_eq!(s.len(), 2);
        assert_eq!(&s[0].bytes()[..12], &[0, 3, 0x27, 1, 1, 1, 0, 3, 0x10, 0x12, 0x13, 0]);
        assert_eq!(&s[1].bytes()[..10], &[0, 3, 0x27, 2, 2, 2, 0, 1, 0x11, 0]);
    }

    #[test]
    fn a_silent_controller_is_an_error() {
        for kind in [Kind::Spectrum, Kind::DellElc] {
            let mut ch = Channel { kind, io: Box::new(Pretend { log: Mock::new(), kind, asked: vec![0; 960], platform: 0, silent: true }) };
            assert!(read(&mut ch).is_err());
        }
    }

    #[test]
    fn commands_that_store_are_stopped_and_other_controllers_refused() {
        for (k, len, head) in [(Kind::Spectrum, 960, [7u8, 0xCB, 0xC0]), (Kind::Spectrum, 960, [7, 0xC8, 0xC0]), (Kind::Spectrum, 960, [7, 0xC9, 0xC0]), (Kind::Spectrum, 960, [7, 0xCE, 0xC0]), (Kind::MsiPerKey, 64, [9, 0, 0]), (Kind::MsiPerKey, 524, [0x0B, 0, 0]), (Kind::DellElc, 34, [0, 3, 0x21]), (Kind::DellElc, 34, [0, 3, 0x26])] {
            let mut b = vec![0u8; len];
            b[..3].copy_from_slice(&head);
            assert!(!allowed(k, &b), "{k:?} {head:X?}");
        }
        // Report 7 with 959 bytes is Spectrum; 32 bytes is a four-zone keyboard.
        let d = |n: u16| { let [l, h] = n.to_le_bytes(); vec![0x06, 0x89, 0xFF, 0x09, 7, 0xA1, 1, 0x85, 7, 0x75, 8, 0x96, l, h, 0xB1, 2, 0xC0] };
        assert!(check_size(Kind::Spectrum, &d(959)).is_ok());
        assert!(check_size(Kind::Spectrum, &d(32)).is_err());
        assert!(check_size(Kind::Spectrum, &[0x95]).is_err());
    }
}
