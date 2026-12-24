//! Asks a wireless receiver which devices are paired with it.
//!
//! A receiver's USB id names the receiver, not the mouse or keyboard behind it. These makers'
//! receivers answer a read-only question; the questions below are the only bytes this module can
//! send, and none of them pairs, unpairs or changes anything. Facts: Solaar (Logitech registers),
//! G-Helper (ASUS OMNI), OpenRGB and ckb-next (Corsair Slipstream). No code was copied, and no
//! receiver has been tested by this project: asking needs the owner's permission, and nothing
//! behind a receiver is given lighting until one receiver of that brand has answered for real.

use std::time::Duration;

use ps_core::{Collection, Error, Result};
use ps_hid::HidIo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    LogitechUnifying,
    LogitechBolt,
    AsusOmni,
    CorsairSlipstream,
}

/// One paired device. `id` is what the receiver reported: a wireless id for Logitech and ASUS,
/// the product id for Corsair.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Paired {
    pub slot: u8,
    pub vid: u16,
    pub id: u16,
    /// The short name the device gave the receiver (Logitech), such as "G502 LS".
    pub name: Option<String>,
}

/// The receivers with a documented question. Everything else is only named.
pub fn family(vid: u16, pid: u16) -> Option<Family> {
    Some(match (vid, pid) {
        (0x046D, 0xC52B | 0xC532 | 0xC539 | 0xC53A | 0xC53D | 0xC53F | 0xC541 | 0xC545 | 0xC547 | 0xC54D) => Family::LogitechUnifying,
        (0x046D, 0xC548) => Family::LogitechBolt,
        (0x0B05, 0x1ACE) => Family::AsusOmni,
        (0x1B1C, 0x1B65 | 0x1B66 | 0x1BA6) => Family::CorsairSlipstream,
        _ => return None,
    })
}

impl Family {
    /// The owner's permission for this maker's receivers, as stored in the settings.
    pub fn permission(self) -> &'static str {
        match self {
            Family::LogitechUnifying | Family::LogitechBolt => "receiver-logitech",
            Family::AsusOmni => "receiver-asus",
            Family::CorsairSlipstream => "receiver-corsair",
        }
    }
    pub fn vendor(self) -> &'static str {
        match self {
            Family::LogitechUnifying | Family::LogitechBolt => "Logitech",
            Family::AsusOmni => "ASUS",
            Family::CorsairSlipstream => "Corsair",
        }
    }
    /// The collections a question goes to and its answer comes from. Windows splits one
    /// interface by report id, so Logitech's long answers arrive on another collection.
    fn channels(self, cols: &[Collection]) -> Option<(&Collection, &Collection)> {
        let find = |page: u16, usage: u16| cols.iter().find(|c| c.usage_page == page && c.usage == usage);
        match self {
            Family::LogitechUnifying | Family::LogitechBolt => {
                let ask = find(0xFF00, 1)?;
                Some((ask, find(0xFF00, 2).unwrap_or(ask)))
            }
            Family::AsusOmni => {
                // Report 1 is the first collection of interface 2. Linux has one node for all.
                let mut two: Vec<&Collection> = cols.iter().filter(|c| c.interface == 2).collect();
                two.sort_by(|a, b| a.path.cmp(&b.path));
                let c = two.iter().find(|c| c.path.to_ascii_lowercase().contains("col01")).copied().or_else(|| {
                    let one = two.first()?;
                    (two.iter().all(|c| c.path == one.path) && !one.path.to_ascii_lowercase().contains("&col")).then_some(*one)
                })?;
                Some((c, c))
            }
            Family::CorsairSlipstream => {
                let c = cols.iter().filter(|c| c.interface == 1 && c.usage_page == 0xFF42).min_by_key(|c| c.usage)?;
                Some((c, c))
            }
        }
    }
}

/// Every report this module may send. Anything else is refused, whatever the caller wants.
fn allowed(f: Family, r: &[u8]) -> bool {
    match f {
        Family::LogitechUnifying => matches!(r, [0x10, 0xFF, 0x83, 0xB5, 0x20..=0x25 | 0x40..=0x45, 0, 0]),
        Family::LogitechBolt => matches!(r, [0x10, 0xFF, 0x83, 0xB5, 0x51..=0x56, 0, 0] | [0x10, 0xFF, 0x83, 0xB5, 0x61..=0x66, 1, 0]),
        Family::AsusOmni => r.len() == 64 && r[..2] == [1, 0xA0] && r[2..].iter().all(|b| *b == 0),
        Family::CorsairSlipstream => {
            r.len() == 65 && r[0] == 0 && r[2] == 2 && r[4..].iter().all(|b| *b == 0) && matches!((r[1], r[3]), (8, 0x36) | (9..=15, 0x11 | 0x12))
        }
    }
}

/// The question and answer channels of an open receiver.
pub struct Link<'a> {
    pub ask: &'a mut dyn HidIo,
    /// `None` when answers arrive on the same channel.
    pub answer: Option<&'a mut dyn HidIo>,
}

impl Link<'_> {
    /// Sends one question and returns the first answer `mine` accepts, or `None` in silence.
    fn question<T>(&mut self, f: Family, r: &[u8], mine: impl Fn(&[u8]) -> Option<T>) -> Result<Option<T>> {
        if !allowed(f, r) {
            return Err(Error::NotAllowed(r.get(2).copied().unwrap_or(0)));
        }
        self.ask.write(r)?;
        let from: &mut dyn HidIo = match self.answer.as_mut() {
            Some(a) => &mut **a,
            None => &mut *self.ask,
        };
        let mut b = [0u8; 1025];
        // Mouse reports and other programs' answers can arrive first; a few are skipped.
        for _ in 0..8 {
            let n = from.read(&mut b, Duration::from_millis(120))?;
            if n == 0 {
                return Ok(None);
            }
            if let Some(v) = mine(&b[..n]) {
                return Ok(Some(v));
            }
        }
        Ok(None)
    }
}

/// A name of `len` characters: printable ASCII only, never more than the report holds.
fn name(len: u8, text: &[u8]) -> Option<String> {
    let t = text.get(..usize::from(len).min(text.len()))?;
    let t: String = t.iter().take_while(|b| **b != 0).map(|b| char::from(*b)).collect();
    let t = t.trim();
    (t.len() >= 2 && t.bytes().all(|b| (0x20..0x7F).contains(&b))).then(|| t.to_string())
}

/// Asks for every pairing slot. An empty list means the receiver named nothing (nothing paired,
/// or a sleeping device on a Corsair receiver); it never means the receiver is broken.
pub fn paired(f: Family, link: &mut Link) -> Result<Vec<Paired>> {
    let mut found = Vec::new();
    match f {
        Family::LogitechUnifying | Family::LogitechBolt => {
            let bolt = f == Family::LogitechBolt;
            for slot in 1..=6u8 {
                let sub = if bolt { 0x50 + slot } else { 0x1F + slot };
                let id = link.question(f, &[0x10, 0xFF, 0x83, 0xB5, sub, 0, 0], |r| {
                    (r.len() >= 9 && r[..5] == [0x11, 0xFF, 0x83, 0xB5, sub])
                        .then(|| if bolt { u16::from_be_bytes([r[7], r[6]]) } else { u16::from_be_bytes([r[7], r[8]]) })
                        // An error for an empty slot, where both kinds of answer share a channel.
                        .or_else(|| (r.len() >= 6 && r[1..5] == [0xFF, 0x8F, 0x83, 0xB5]).then_some(0))
                })?;
                if let Some(id) = id.filter(|i| !matches!(i, 0 | 0xFFFF)) {
                    // The same register holds the name the device registered with. Silence or an
                    // error only means no name; the device is listed either way.
                    let q = if bolt { [0x10, 0xFF, 0x83, 0xB5, 0x60 + slot, 1, 0] } else { [0x10, 0xFF, 0x83, 0xB5, 0x3F + slot, 0, 0] };
                    let name = link.question(f, &q, |r| {
                        (r.len() >= 8 && r[..5] == [0x11, 0xFF, 0x83, 0xB5, q[4]])
                            .then(|| if bolt { name(r[6], &r[7..]) } else { name(r[5], &r[6..]) })
                            .or_else(|| (r.len() >= 6 && r[1..5] == [0xFF, 0x8F, 0x83, 0xB5]).then_some(None))
                    })?;
                    found.push(Paired { slot, vid: 0x046D, id, name: name.flatten() });
                }
            }
        }
        Family::AsusOmni => {
            let mut q = [0u8; 64];
            q[..2].copy_from_slice(&[1, 0xA0]);
            let r = link.question(f, &q, |r| (r.len() >= 9 && r[..2] == [1, 0xA0]).then(|| r.to_vec()))?.unwrap_or_default();
            for (i, c) in r.get(5..).unwrap_or_default().chunks_exact(4).enumerate() {
                let id = u16::from_le_bytes([c[0], c[1]]);
                if !matches!(id, 0 | 0xFFFF) {
                    found.push(Paired { slot: i as u8 + 1, vid: 0x0B05, id, name: None });
                }
            }
        }
        Family::CorsairSlipstream => {
            let mut get = |unit: u8, property: u8| {
                let mut q = [0u8; 65];
                q[1..4].copy_from_slice(&[8 | unit, 2, property]);
                link.question(f, &q, |r| (r.len() >= 5 && r[1] == 2).then(|| (r[2] == 0).then(|| u16::from_le_bytes([r[3], r[4]])))).map(Option::flatten)
            };
            let present = get(0, 0x36)?.unwrap_or(0);
            for slot in (1..=7u8).filter(|s| present >> s & 1 == 1) {
                if let (Some(vid), Some(id)) = (get(slot, 0x11)?, get(slot, 0x12)?)
                    && vid == 0x1B1C && id != 0
                {
                    found.push(Paired { slot, vid, id, name: None });
                }
            }
        }
    }
    Ok(found)
}

/// Opens a receiver and asks it. The caller has checked permission and other programs.
pub fn ask(f: Family, cols: &[Collection]) -> Result<Vec<Paired>> {
    let (a, b) = f.channels(cols).ok_or_else(|| Error::Hid("the receiver's control channel was not found".into()))?;
    let mut ask = ps_hid::open(a)?;
    let mut answer = if a.path == b.path { None } else { Some(ps_hid::open(b)?) };
    paired(f, &mut Link { ask: &mut ask, answer: answer.as_mut().map(|x| x as &mut dyn HidIo) })
}

/// Whether `id` is a receiver permission this version can use.
pub fn is_permission(id: &str) -> bool {
    crate::experimental() && matches!(id, "receiver-logitech" | "receiver-asus" | "receiver-corsair")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ps_hid::mock::Mock;

    fn run(f: Family, m: &Mock) -> Vec<Paired> {
        paired(f, &mut Link { ask: &mut m.clone(), answer: None }).unwrap()
    }

    #[test]
    fn logitech_receivers_name_their_paired_devices() {
        // Slot 1: G502 Wireless (407F). Slot 3: answered with an error. Others: silence.
        let m = Mock::replying(|r| match r[4] {
            0x20 => Some(vec![0x11, 0xFF, 0x83, 0xB5, 0x20, 0x07, 0x08, 0x40, 0x7F, 0x04, 0x02, 0x02, 0, 0, 0, 0, 0, 0, 0, 0]),
            0x40 => Some([&[0x11, 0xFF, 0x83, 0xB5, 0x40, 7][..], b"G502 LS\0\0\0\0\0\0\0"].concat()),
            0x22 => Some(vec![0x10, 0xFF, 0x8F, 0x83, 0xB5, 0x03, 0]),
            _ => None,
        });
        assert_eq!(run(Family::LogitechUnifying, &m), [Paired { slot: 1, vid: 0x046D, id: 0x407F, name: Some("G502 LS".into()) }]);
        assert_eq!(m.take().len(), 7, "six slots and one name");

        let bolt = Mock::replying(|r| (r[4] == 0x52).then(|| vec![0x11, 0xFF, 0x83, 0xB5, 0x52, 0x02, 0x34, 0xB0, 1, 2, 3, 4, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert_eq!(run(Family::LogitechBolt, &bolt), [Paired { slot: 2, vid: 0x046D, id: 0xB034, name: None }]);
    }

    #[test]
    fn a_damaged_name_is_dropped_and_a_long_one_is_cut() {
        assert_eq!(name(200, b"MX Master 3S"), Some("MX Master 3S".into()));
        assert_eq!(name(4, b"M720 Triathlon"), Some("M720".into()));
        for bad in [&b"\xFF\xFE\x01"[..], b"", b"\0\0", b"  "] {
            assert_eq!(name(3, bad), None);
        }
        let bolt = Mock::replying(|r| match r[4] {
            0x51 => Some(vec![0x11, 0xFF, 0x83, 0xB5, 0x51, 0x02, 0x34, 0xB0, 1, 2, 3, 4, 0, 0, 0, 0, 0, 0, 0, 0]),
            0x61 => Some([&[0x11, 0xFF, 0x83, 0xB5, 0x61, 1, 12][..], b"MX Master 3S\0"].concat()),
            _ => None,
        });
        assert_eq!(run(Family::LogitechBolt, &bolt)[0].name.as_deref(), Some("MX Master 3S"));
    }

    #[test]
    fn the_asus_receiver_lists_four_bytes_per_device() {
        let m = Mock::replying(|_| {
            let mut r = vec![0u8; 64];
            r[..2].copy_from_slice(&[1, 0xA0]);
            r[5..13].copy_from_slice(&[0x68, 0x1A, 1, 0, 0xFF, 0xFF, 0, 0]);
            Some(r)
        });
        assert_eq!(run(Family::AsusOmni, &m), [Paired { slot: 1, vid: 0x0B05, id: 0x1A68, name: None }]);
    }

    #[test]
    fn a_sleeping_corsair_device_is_left_out_not_guessed() {
        let m = Mock::replying(|r| {
            let mut a = vec![0u8; 64];
            a[1] = 2;
            match (r[1], r[3]) {
                (8, 0x36) => a[3] = 0b110,
                (9, 0x11) => a[3..5].copy_from_slice(&[0x1C, 0x1B]),
                (9, 0x12) => a[3..5].copy_from_slice(&[0x4B, 0x1B]),
                _ => a[2] = 5,
            }
            Some(a)
        });
        assert_eq!(run(Family::CorsairSlipstream, &m), [Paired { slot: 1, vid: 0x1B1C, id: 0x1B4B, name: None }]);
    }

    #[test]
    fn only_the_documented_questions_can_be_sent() {
        let m = Mock::new();
        let mut io = m.clone();
        let mut l = Link { ask: &mut io, answer: None };
        // Logitech: open the pairing lock, unpair slot 1, write the register instead of reading it.
        for bad in [[0x10, 0xFF, 0x80, 0xB2, 1, 0, 0], [0x10, 0xFF, 0x80, 0xB2, 3, 1, 0], [0x10, 0xFF, 0x80, 0xB5, 0x20, 0, 0]] {
            assert!(l.question(Family::LogitechUnifying, &bad, |_| Some(())).is_err());
        }
        let mut corsair = [0u8; 65];
        corsair[1..4].copy_from_slice(&[8, 1, 3]);
        assert!(l.question(Family::CorsairSlipstream, &corsair, |_| Some(())).is_err());
        let mut asus = [0u8; 64];
        asus[..3].copy_from_slice(&[1, 0xA0, 1]);
        assert!(l.question(Family::AsusOmni, &asus, |_| Some(())).is_err());
        assert!(m.take().is_empty());
    }

    #[test]
    fn answers_are_read_where_windows_delivers_them() {
        let c = |path: &str, interface, usage_page, usage| Collection { path: path.into(), interface, usage_page, usage, ..Default::default() };
        let l = [c("a", 2, 0xFF00, 1), c("b", 2, 0xFF00, 2), c("m", 1, 1, 2)];
        let (a, b) = Family::LogitechUnifying.channels(&l).unwrap();
        assert_eq!((a.path.as_str(), b.path.as_str()), ("a", "b"));
        let o = [c("x&mi_02&Col02#", 2, 0xFF00, 1), c("x&mi_02&Col01#", 2, 0xFF31, 1)];
        assert_eq!(Family::AsusOmni.channels(&o).unwrap().0.path, "x&mi_02&Col01#");
        assert!(Family::AsusOmni.channels(&o[..1]).is_none(), "never the wrong channel");
        assert!(Family::CorsairSlipstream.channels(&l).is_none());
    }
}
