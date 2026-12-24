//! HID LampArray, the public lighting standard behind Windows Dynamic Lighting (HID Usage Tables,
//! usage page 0x59). A device that follows it describes its own lights: how many there are, where
//! each one sits and which key it belongs to. So one driver serves every brand, and the drawing
//! comes from the device instead of a database.
//!
//! Safety: reports are found by their usages in the device's own descriptor and must have the
//! standard sizes, otherwise the device is left alone. The driver writes only the lamp query, the
//! control switch and colour updates; the standard has no command that stores anything.
//! Not yet tested on a real device.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use ps_core::{Art, Collection, DeviceKind, Error, KeyPos, Layout, Result};
use ps_hid::HidIo;

use crate::{FrameResult, LightingDriver, Options};

pub const PAGE: u16 = 0x59;
/// More lamps than any known device has; protects against a broken answer.
const MAX_LAMPS: u16 = 384;

/// Adapter id of one model: LampArray devices have no definition, so the USB ids name them.
pub fn adapter_id(vid: u16, pid: u16) -> String {
    format!("lamparray-{vid:04x}-{pid:04x}")
}

pub fn is_adapter(a: &str) -> bool {
    crate::experimental() && a.strip_prefix("lamparray-").is_some_and(|x| x.len() == 9)
}

/// A report's id and the bytes after it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Report {
    id: u8,
    len: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reports {
    attributes: Report,
    request: Report,
    response: Report,
    multi: Report,
    control: Report,
}

/// Finds the LampArray reports in a report descriptor. `None` when one is missing or has a size
/// the standard does not have.
pub fn reports(descriptor: &[u8]) -> Option<Reports> {
    let (mut page, mut size, mut count, mut id) = (0u32, 0u32, 0u32, 0u8);
    let mut stack: Vec<(u32, u32, u32, u8)> = Vec::new();
    let mut usage: Option<u32> = None;
    // The LampArray report collection each main item is in; nested collections keep the outer one.
    let mut within: Vec<u32> = Vec::new();
    let mut bits: BTreeMap<(u32, u8), usize> = BTreeMap::new();
    let mut i = 0;
    while i < descriptor.len() {
        let b = descriptor[i];
        if b == 0xFE {
            i += 3 + usize::from(*descriptor.get(i + 1)?);
            continue;
        }
        let n = [0, 1, 2, 4][usize::from(b & 3)];
        let v = descriptor.get(i + 1..i + 1 + n)?.iter().rev().fold(0u32, |a, x| a << 8 | u32::from(*x));
        i += 1 + n;
        match b & 0xFC {
            0x04 => page = v,
            0x74 => size = v,
            0x94 => count = v,
            0x84 => id = v as u8,
            0xA4 => stack.push((page, size, count, id)),
            0xB4 => (page, size, count, id) = stack.pop()?,
            // The first usage names a collection.
            0x08 => usage = usage.or(Some(if n == 4 { v } else { page << 16 | v })),
            0xA0 => {
                let outer = within.last().copied().unwrap_or(0);
                let u = usage.take().filter(|u| matches!(u, 0x59_0002 | 0x59_0020 | 0x59_0022 | 0x59_0050 | 0x59_0070));
                within.push(u.map_or(outer, |u| u & 0xFFFF));
            }
            0xC0 => {
                within.pop()?;
                usage = None;
            }
            0xB0 => {
                // `checked`: a broken descriptor must not overflow.
                let add = usize::try_from(size.checked_mul(count)?).ok()?;
                if let Some(u) = within.last().filter(|u| **u != 0) {
                    let t = bits.entry((*u, id)).or_default();
                    *t = t.checked_add(add)?;
                }
                usage = None;
            }
            0x80 | 0x90 => usage = None,
            _ => {}
        }
    }
    let find = |u: u32| {
        let mut m = bits.iter().filter(|((x, _), _)| *x == u);
        let ((_, id), b) = m.next()?;
        (m.next().is_none() && b % 8 == 0 && *id != 0).then_some(Report { id: *id, len: b / 8 })
    };
    let r = Reports { attributes: find(0x02)?, request: find(0x20)?, response: find(0x22)?, multi: find(0x50)?, control: find(0x70)? };
    // Count and flags, then two bytes of lamp id and four of colour for each lamp.
    let per = r.multi.len.checked_sub(2)?;
    (r.attributes.len == 22 && r.request.len == 2 && matches!(r.response.len, 28 | 29) && per >= 6 && per % 6 == 0 && per / 6 <= 32 && r.control.len == 1).then_some(r)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lamp {
    pub id: u16,
    /// Position in micrometres.
    pub x: u32,
    pub y: u32,
    /// Purpose flags: 0x08 is a status light.
    pub purposes: u32,
    pub programmable: bool,
    /// HID usage of the key it lights (keyboard page), 0 for none.
    pub key: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description {
    /// 1 keyboard, 2 mouse, 7 case, 8 wearable, 11 headset …
    pub kind: u32,
    pub width: u32,
    pub height: u32,
    pub interval_us: u32,
    pub lamps: Vec<Lamp>,
}

fn u32le(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// Reads a feature report; the first read after a write may fail for a moment.
fn get(io: &mut dyn HidIo, r: Report) -> Result<Vec<u8>> {
    let mut last = Error::Hid("the device gave a short answer".into());
    for attempt in 0..3 {
        if attempt > 0 && cfg!(not(test)) {
            std::thread::sleep(Duration::from_millis(50));
        }
        let mut b = vec![0u8; r.len + 1];
        b[0] = r.id;
        match io.get_feature(&mut b) {
            Ok(n) if n >= r.len && b[0] == r.id => return Ok(b[1..].to_vec()),
            Ok(_) => {}
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Asks the device to describe its lights. Changes nothing.
pub fn read(io: &mut dyn HidIo, r: &Reports) -> Result<Description> {
    let bad = |m: &str| Error::Hid(format!("the device's description of its lights is not usable: {m}"));
    let a = get(io, r.attributes)?;
    let count = u16::from_le_bytes([a[0], a[1]]);
    if count == 0 || count > MAX_LAMPS {
        return Err(bad(&format!("{count} lights")));
    }
    let mut d = Description { width: u32le(&a[2..]), height: u32le(&a[6..]), kind: u32le(&a[14..]), interval_us: u32le(&a[18..]), lamps: Vec::new() };
    for id in 0..count {
        // The device moves to the next lamp by itself; asking each time keeps the ids certain.
        let [lo, hi] = id.to_le_bytes();
        io.set_feature(&[r.request.id, lo, hi])?;
        let l = get(io, r.response)?;
        if u16::from_le_bytes([l[0], l[1]]) != id {
            return Err(bad("the answers are out of order"));
        }
        let (x, y) = (u32le(&l[2..]), u32le(&l[6..]));
        if x > 2_000_000 || y > 2_000_000 {
            return Err(bad("a light is metres away"));
        }
        d.lamps.push(Lamp { id, x, y, purposes: u32le(&l[18..]), programmable: l[26] != 0, key: l[27] });
    }
    if !d.lamps.iter().any(|l| l.programmable) {
        return Err(bad("no light accepts a colour"));
    }
    Ok(d)
}

/// HID keyboard usages with the key ids the editors and reactive effects use.
pub(crate) fn key_name(usage: u8) -> Option<(&'static str, &'static str)> {
    const LETTERS: [&str; 26] = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z"];
    const DIGITS: [&str; 10] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"];
    const F: [&str; 12] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];
    const PAD: [(&str, &str); 17] = [
        ("NumLock", "Num"), ("NumDivide", "/"), ("NumMultiply", "*"), ("NumMinus", "-"), ("NumPlus", "+"), ("NumEnter", "Enter"), ("Num1", "1"), ("Num2", "2"),
        ("Num3", "3"), ("Num4", "4"), ("Num5", "5"), ("Num6", "6"), ("Num7", "7"), ("Num8", "8"), ("Num9", "9"), ("Num0", "0"), ("NumDecimal", "."),
    ];
    let same = |s: &'static str| (s, s);
    Some(match usage {
        0x04..=0x1D => same(LETTERS[usize::from(usage - 0x04)]),
        0x1E..=0x27 => same(DIGITS[usize::from(usage - 0x1E)]),
        0x3A..=0x45 => same(F[usize::from(usage - 0x3A)]),
        0x53..=0x63 => PAD[usize::from(usage - 0x53)],
        0x28 => same("Enter"),
        0x29 => ("Esc", "Esc"),
        0x2A => ("Backspace", "Back"),
        0x2B => same("Tab"),
        0x2C => same("Space"),
        0x2D => ("Minus", "-"),
        0x2E => ("Equal", "="),
        0x2F => ("LBracket", "["),
        0x30 => ("RBracket", "]"),
        0x31 => ("Backslash", "\\"),
        0x32 => ("IsoHash", "#"),
        0x33 => ("Semicolon", ";"),
        0x34 => ("Quote", "'"),
        0x35 => ("Grave", "`"),
        0x36 => ("Comma", ","),
        0x37 => ("Period", "."),
        0x38 => ("Slash", "/"),
        0x39 => ("CapsLock", "Caps"),
        0x46 => ("PrintScreen", "PrtSc"),
        0x47 => ("ScrollLock", "ScrLk"),
        0x48 => same("Pause"),
        0x49 => ("Insert", "Ins"),
        0x4A => same("Home"),
        0x4B => ("PgUp", "PgUp"),
        0x4C => ("Delete", "Del"),
        0x4D => same("End"),
        0x4E => ("PgDn", "PgDn"),
        0x4F => ("Right", "→"),
        0x50 => ("Left", "←"),
        0x51 => ("Down", "↓"),
        0x52 => ("Up", "↑"),
        0x64 => ("IsoBackslash", "\\"),
        0x65 => same("Menu"),
        0xE0 => ("LCtrl", "Ctrl"),
        0xE1 => ("LShift", "Shift"),
        0xE2 => ("LAlt", "Alt"),
        0xE3 => ("LWin", "Win"),
        0xE4 => ("RCtrl", "Ctrl"),
        0xE5 => ("RShift", "Shift"),
        0xE6 => ("RAlt", "Alt"),
        0xE7 => ("RWin", "Win"),
        _ => return None,
    })
}

impl Description {
    pub fn device_kind(&self) -> DeviceKind {
        match self.kind {
            1 => DeviceKind::Keyboard,
            2 => DeviceKind::Mouse,
            _ => DeviceKind::Other,
        }
    }

    /// The drawing: each light where the device says it is, inside a plain outline. Keyboards
    /// use key units (19.05 mm), everything else millimetres, like every other drawing.
    pub fn layout(&self) -> Layout {
        let keyboard = self.device_kind() == DeviceKind::Keyboard;
        let unit = if keyboard { 19_050.0 } else { 1000.0 };
        let lamps: Vec<&Lamp> = self.lamps.iter().filter(|l| l.programmable).collect();
        let at = |l: &Lamp| (l.x as f32 / unit, l.y as f32 / unit);
        // How far apart lights are decides how large each may be drawn without overlapping.
        let mut gap = f32::MAX;
        for (i, a) in lamps.iter().enumerate() {
            for b in &lamps[i + 1..] {
                let ((ax, ay), (bx, by)) = (at(a), at(b));
                let d = (ax - bx).abs().max((ay - by).abs());
                if d > 0.01 {
                    gap = gap.min(d);
                }
            }
        }
        let side = if keyboard { (gap * 0.94).clamp(0.2, 0.94) } else { (gap * 0.9).clamp(2.0, 14.0) };
        let half = side / 2.0;
        let right = lamps.iter().map(|l| at(l).0 + half).fold(self.width as f32 / unit, f32::max);
        let bottom = lamps.iter().map(|l| at(l).1 + half).fold(self.height as f32 / unit, f32::max);
        // A light on the very edge still lies inside the drawing.
        let left = lamps.iter().map(|l| half - at(l).0).fold(0.0, f32::max);
        let top = lamps.iter().map(|l| half - at(l).1).fold(0.0, f32::max);
        let (w, h) = (right + left, bottom + top);
        let mut used = std::collections::BTreeSet::new();
        let keys = lamps
            .iter()
            .map(|l| {
                let (id, label) = match key_name(l.key).filter(|(id, _)| keyboard && used.insert(*id)) {
                    Some((id, label)) => (id.to_string(), label.to_string()),
                    None => (format!("Light{}", l.id + 1), if keyboard { String::new() } else { format!("Light {}", l.id + 1) }),
                };
                let (x, y) = at(l);
                KeyPos { id, label, x: x + left - half, y: y + top - half, w: side, h: side, led: Some(l.id), shape: "key".into() }
            })
            .collect();
        Layout {
            width: w,
            height: h,
            led_slots: self.lamps.len() as u16,
            variants: Vec::new(),
            variant: String::new(),
            keys,
            art: Some(Art {
                kind: if keyboard { "keyboard" } else { "mousepad" }.into(),
                outline: format!("M0 0H{w:.2}V{h:.2}H0Z"),
                parts: Vec::new(),
                accuracy: "device".into(),
            }),
        }
    }
}

/// The LampArray collection of a device.
pub fn collection(cols: &[Collection]) -> Option<&Collection> {
    cols.iter().find(|c| c.usage_page == PAGE && c.usage == 1)
}

fn open_io(cols: &[Collection]) -> Result<(ps_hid::FeatureChannel, Reports)> {
    let c = collection(cols).ok_or_else(|| Error::Hid("the lighting interface was not found".into()))?;
    let io = ps_hid::open(c)?;
    let r = reports(&io.report_descriptor()?).ok_or_else(|| Error::Unsupported("the lighting interface does not follow the standard".into()))?;
    Ok((io, r))
}

/// Opens a device and reads its description.
pub fn describe(cols: &[Collection]) -> Result<Description> {
    let (mut io, r) = open_io(cols)?;
    read(&mut io, &r)
}

pub fn open(cols: &[Collection]) -> Result<LampArray> {
    let (mut io, r) = open_io(cols)?;
    let d = read(&mut io, &r)?;
    Ok(LampArray::new(Box::new(io), r, &d))
}

pub struct LampArray {
    io: Box<dyn HidIo>,
    r: Reports,
    lamps: Vec<u16>,
    interval: Duration,
    last: Option<(Instant, Vec<[u8; 3]>)>,
}

impl LampArray {
    pub fn new(io: Box<dyn HidIo>, r: Reports, d: &Description) -> Self {
        // The device names its shortest update interval; ours is never shorter than 33 ms.
        let interval = Duration::from_micros(u64::from(d.interval_us)).clamp(Duration::from_millis(33), Duration::from_secs(1));
        Self { io, r, lamps: d.lamps.iter().filter(|l| l.programmable).map(|l| l.id).collect(), interval, last: None }
    }

    fn control(&mut self, device: bool) -> Result<()> {
        self.io.set_feature(&[self.r.control.id, device.into()])
    }
}

impl LightingDriver for LampArray {
    fn frame(&mut self, colours: &[[u8; 3]]) -> Result<FrameResult> {
        match &self.last {
            Some((_, c)) if c == colours => return Ok(FrameResult::Unchanged),
            Some((t, _)) if t.elapsed() < self.interval => return Ok(FrameResult::TooSoon),
            Some(_) => {}
            None => self.control(false)?,
        }
        let per = (self.r.multi.len - 2) / 6;
        let mut rest = self.lamps.len();
        for part in self.lamps.chunks(per) {
            rest -= part.len();
            let mut b = vec![0u8; self.r.multi.len + 1];
            b[0] = self.r.multi.id;
            b[1] = part.len() as u8;
            // The last report of a frame shows all of it at once.
            b[2] = u8::from(rest == 0);
            for (i, id) in part.iter().enumerate() {
                b[3 + 2 * i..5 + 2 * i].copy_from_slice(&id.to_le_bytes());
                let at = 3 + 2 * per + 4 * i;
                b[at..at + 3].copy_from_slice(&colours.get(usize::from(*id)).copied().unwrap_or_default());
                b[at + 3] = 255;
            }
            self.io.set_feature(&b)?;
        }
        self.last = Some((Instant::now(), colours.to_vec()));
        Ok(FrameResult::Sent)
    }

    fn live_message(&self) -> &'static str {
        "Live lighting through the standard lighting interface (experimental)."
    }

    fn set_options(&mut self, _: &Options) {}

    fn release(&mut self) -> Result<()> {
        if self.last.take().is_some() { self.control(true) } else { Ok(()) }
    }
}

/// The lights go back to the device however the driver ends (Sync off, exit, an error).
impl Drop for LampArray {
    fn drop(&mut self) {
        let _ = LightingDriver::release(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ps_hid::mock::{Mock, Sent};

    /// A standard descriptor with these report ids (attributes, request, response, multi, control).
    fn descriptor(ids: [u8; 5], per: u8, binding: u8) -> Vec<u8> {
        let mut d = vec![0x05, 0x59, 0x09, 0x01, 0xA1, 0x01];
        let mut group = |usage: u8, id: u8, fields: &[(u8, u8)]| {
            d.extend([0x09, usage, 0xA1, 0x02, 0x85, id]);
            for (size, count) in fields {
                d.extend([0x09, 0x03, 0x75, *size, 0x95, *count, 0xB1, 0x02]);
            }
            d.push(0xC0);
        };
        group(0x02, ids[0], &[(16, 1), (32, 5)]);
        group(0x20, ids[1], &[(16, 1)]);
        group(0x22, ids[2], &[(16, 1), (32, 5), (8, 5), (binding, 1)]);
        group(0x50, ids[3], &[(8, 2), (16, per), (8, per * 4)]);
        group(0x60, 9, &[(8, 1), (16, 2), (8, 4)]);
        group(0x70, ids[4], &[(8, 1)]);
        d.push(0xC0);
        d
    }

    /// A pretend device with lamps at these places (micrometres) and keys.
    struct Pretend {
        log: Mock,
        r: Reports,
        kind: u32,
        lamps: Vec<(u32, u32, u8)>,
        asked: u16,
    }

    impl HidIo for Pretend {
        fn set_feature(&mut self, b: &[u8]) -> Result<()> {
            if b[0] == self.r.request.id {
                self.asked = u16::from_le_bytes([b[1], b[2]]);
            }
            self.log.set_feature(b)
        }
        fn get_feature(&mut self, b: &mut [u8]) -> Result<usize> {
            let mut a = Vec::new();
            if b[0] == self.r.attributes.id {
                a.extend((self.lamps.len() as u16).to_le_bytes());
                for v in [100_000u32, 40_000, 0, self.kind, 10_000] {
                    a.extend(v.to_le_bytes());
                }
            } else {
                let (x, y, key) = self.lamps[usize::from(self.asked)];
                a.extend(self.asked.to_le_bytes());
                for v in [x, y, 0, 0, 1] {
                    a.extend(v.to_le_bytes());
                }
                a.extend([255, 255, 255, 1, 1, key]);
            }
            b[1..].copy_from_slice(&a);
            Ok(b.len())
        }
        fn write(&mut self, _: &[u8]) -> Result<()> {
            panic!("LampArray uses feature reports only")
        }
        fn read(&mut self, _: &mut [u8], _: Duration) -> Result<usize> {
            Ok(0)
        }
    }

    fn pretend(kind: u32, lamps: Vec<(u32, u32, u8)>) -> Pretend {
        Pretend { log: Mock::new(), r: reports(&descriptor([1, 2, 3, 4, 6], 8, 8)).unwrap(), kind, lamps, asked: 0 }
    }

    #[test]
    fn report_ids_come_from_the_descriptor_and_odd_sizes_are_refused() {
        let r = reports(&descriptor([0x41, 0x42, 0x43, 0x44, 0x46], 8, 8)).unwrap();
        assert_eq!((r.attributes.id, r.multi.id, r.control.id, r.multi.len), (0x41, 0x44, 0x46, 50));
        assert!(reports(&descriptor([1, 2, 3, 4, 6], 8, 16)).is_some(), "a 16-bit key binding is also standard");
        assert!(reports(&descriptor([1, 2, 3, 4, 6], 8, 32)).is_none());
        let whole = descriptor([1, 2, 3, 4, 6], 8, 8);
        for n in 0..whole.len() - 1 {
            // A cut descriptor never panics and never invents a report.
            if let Some(r) = reports(&whole[..n]) {
                assert_eq!(r.control.len, 1);
            }
        }
        assert!(reports(&[0x95, 0xFF, 0x77, 0xFF, 0xFF, 0xFF, 0xFF, 0xB1, 2]).is_none());
    }

    #[test]
    fn the_device_draws_itself() {
        let mut p = pretend(1, vec![(10_000, 10_000, 0x04), (29_050, 10_000, 0x05), (90_000, 38_000, 0)]);
        let r = p.r;
        let d = read(&mut p, &r).unwrap();
        assert_eq!(d.device_kind(), DeviceKind::Keyboard);
        let l = d.layout();
        assert_eq!(l.keys.iter().map(|k| k.id.as_str()).collect::<Vec<_>>(), ["A", "B", "Light3"]);
        assert!((l.keys[1].x - l.keys[0].x - 1.0).abs() < 0.001, "19.05 mm is one key");
        for k in &l.keys {
            assert!(k.x >= 0.0 && k.y >= 0.0 && k.x + k.w <= l.width + 0.001 && k.y + k.h <= l.height + 0.001, "{k:?}");
        }
        assert!(p.log.take().iter().all(|s| s.bytes()[0] == r.request.id), "describing changes nothing");
        assert!(read(&mut pretend(1, vec![(3_000_000, 0, 0)]), &r).is_err());
        assert!(read(&mut pretend(1, Vec::new()), &r).is_err());
    }

    #[test]
    fn a_frame_takes_control_once_and_ends_with_the_complete_flag() {
        let mut p = pretend(4, (0..10).map(|i| (i * 9000, 5000, 0)).collect());
        let (log, r) = (p.log.clone(), p.r);
        let d = read(&mut p, &r).unwrap();
        log.take();
        let mut a = LampArray::new(Box::new(p), r, &d);
        let mut c = vec![[1, 2, 3]; 10];
        assert_eq!(a.frame(&c).unwrap(), FrameResult::Sent);
        let sent = log.take();
        assert_eq!(sent[0], Sent::Feature(vec![6, 0]));
        assert_eq!((sent.len(), sent[1].bytes().len()), (3, 51));
        assert_eq!((&sent[1].bytes()[..5], &sent[2].bytes()[..5]), (&[4u8, 8, 0, 0, 0][..], &[4u8, 2, 1, 8, 0][..]));
        assert_eq!(&sent[2].bytes()[19..27], &[1, 2, 3, 255, 1, 2, 3, 255]);
        assert_eq!(a.frame(&c).unwrap(), FrameResult::Unchanged);
        c[0] = [9, 9, 9];
        assert_eq!(a.frame(&c).unwrap(), FrameResult::TooSoon);
        a.release().unwrap();
        assert_eq!(log.take(), [Sent::Feature(vec![6, 1])], "the device gets its own effect back");
        a.release().unwrap();
        assert!(log.take().is_empty());
        a.frame(&c).unwrap();
        log.take();
        drop(a);
        assert_eq!(log.take(), [Sent::Feature(vec![6, 1])], "also when Sync is turned off");
    }
}
