//! A4Tech Bloody mice and mousepads with the direct-colour report (feature report 7).
//!
//! Facts: OpenRGB's BloodyMouseController (GPL-2.0-or-later, facts only) and
//! sprinterz5/bloody-w95-linux (MIT), which confirmed on a W95 Max that these reports work
//! unchanged and are volatile (the mouse returns to its stored lighting on reconnect).
//!
//! The same report id carries commands that rewrite flash, reflash firmware or jump to the
//! bootloader (documented by bloody-w95-linux as dangerous). So this crate builds reports only
//! from three fixed templates and refuses anything else at the transport ([`allowed`]).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use ps_core::{Adapter, Collection, Connection, DeviceInfo, Error, Identity, LightingModel, ProbeContext, Result};
use ps_devices::{BloodyParams, Definition};
use ps_hid::FeatureChannel;

pub const VID: u16 = 0x09DA;
pub const ADAPTER: &str = "bloody";
pub const REPORT_ID: u8 = 0x07;
pub const LEN: usize = 64;
pub const OFFICIAL_APPS: &[&str] = &["bloody7.exe", "bloody8.exe", "bloodyworkshop.exe"];

pub static BUS: Mutex<()> = Mutex::new(());

/// `07 03 06 01`: take control (direct mode).
pub fn take_control() -> [u8; LEN] {
    let mut r = [0u8; LEN];
    r[..4].copy_from_slice(&[REPORT_ID, 0x03, 0x06, 0x01]);
    r
}

/// `07 03 06 00 00 00 00 00 01`: enable.
pub fn enable() -> [u8; LEN] {
    let mut r = [0u8; LEN];
    r[..4].copy_from_slice(&[REPORT_ID, 0x03, 0x06, 0x00]);
    r[8] = 1;
    r
}

/// `07 03 06 02` + R,G,B for LED n at byte 8 + 3n.
pub fn colours(c: &[[u8; 3]]) -> [u8; LEN] {
    let mut r = [0u8; LEN];
    r[..4].copy_from_slice(&[REPORT_ID, 0x03, 0x06, 0x02]);
    for (i, px) in c.iter().take((LEN - 8) / 3).enumerate() {
        r[8 + 3 * i..8 + 3 * i + 3].copy_from_slice(px);
    }
    r
}

/// Whether a report is one of the three templates (any colours in the third).
pub fn allowed(r: &[u8]) -> bool {
    if r.len() != LEN || r[..3] != [REPORT_ID, 0x03, 0x06] || r[4..8].iter().any(|b| *b != 0) {
        return false;
    }
    match r[3] {
        0x01 => r[8..].iter().all(|b| *b == 0),
        0x00 => r[8] == 1 && r[9..].iter().all(|b| *b == 0),
        0x02 => true,
        _ => false,
    }
}

pub trait Io: Send {
    fn set_feature(&mut self, report: &[u8]) -> Result<()>;
}

impl Io for FeatureChannel {
    fn set_feature(&mut self, report: &[u8]) -> Result<()> {
        FeatureChannel::set_feature(self, report)
    }
}

pub struct Bloody<IO: Io> {
    io: IO,
    leds: usize,
    started: bool,
    interval: Duration,
    last: Option<(Instant, Vec<[u8; 3]>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameResult {
    Sent,
    Unchanged,
    TooSoon,
}

impl<IO: Io> Bloody<IO> {
    pub fn new(io: IO, leds: usize, interval: Duration) -> Self {
        Self { io, leds, started: false, interval, last: None }
    }

    fn send(&mut self, r: &[u8; LEN]) -> Result<()> {
        if !allowed(r) {
            return Err(Error::NotAllowed(r.get(1).copied().unwrap_or(0)));
        }
        self.io.set_feature(r)
    }

    pub fn leds(&self) -> usize {
        self.leds
    }

    /// Sends the colours (the first call takes control first). Unchanged colours are resent every
    /// two seconds at most, in case the mouse was reconnected in between.
    pub fn frame(&mut self, c: &[[u8; 3]]) -> Result<FrameResult> {
        let mut c = c.to_vec();
        c.resize(self.leds, [0; 3]);
        if let Some((t, prev)) = &self.last {
            if t.elapsed() < self.interval {
                return Ok(FrameResult::TooSoon);
            }
            if *prev == c && t.elapsed() < Duration::from_secs(2) {
                return Ok(FrameResult::Unchanged);
            }
        }
        if !self.started {
            self.send(&take_control())?;
            self.send(&enable())?;
            self.started = true;
        }
        self.send(&colours(&c))?;
        self.last = Some((Instant::now(), c));
        Ok(FrameResult::Sent)
    }

    pub fn into_io(self) -> IO {
        self.io
    }
}

pub fn definition_for(vid: u16, pid: u16) -> Option<&'static Definition> {
    ps_devices::lookup(vid, pid).into_iter().find(|d| d.bloody().is_some())
}

pub fn is_model(adapter: &str) -> bool {
    ps_devices::get(adapter).is_some_and(|d| d.bloody().is_some() && d.soft_lighting())
}

/// The vendor collection named by the definition (usage page and usage), on interface 2 where
/// the interface number is known.
pub fn control_collection<'a>(p: &BloodyParams, cols: &'a [Collection]) -> Result<&'a Collection> {
    let mut it = cols.iter().filter(|c| c.vid == VID && c.usage_page == p.page() && c.usage == p.usage() && (c.interface == 2 || c.interface < 0));
    match (it.next(), it.next()) {
        (Some(c), None) => Ok(c),
        (None, _) => Err(Error::Hid(format!("the vendor collection {}:{} is not present", p.usage_page, p.usage))),
        (Some(_), Some(_)) => Err(Error::Hid("more than one Bloody vendor collection".into())),
    }
}

pub fn open(def: &Definition, cols: &[Collection]) -> Result<Bloody<FeatureChannel>> {
    let p = def.bloody().ok_or_else(|| Error::Unsupported(format!("{} is not a Bloody direct-colour device", def.model)))?;
    if !def.soft_lighting() {
        return Err(Error::Unsupported(format!("{} is detection only", def.model)));
    }
    let ch = FeatureChannel::open(&control_collection(p, cols)?.path)?;
    Ok(Bloody::new(ch, usize::from(p.leds), Duration::from_millis(40)))
}

pub struct BloodyDirect;

impl Adapter for BloodyDirect {
    fn id(&self) -> &'static str {
        ADAPTER
    }

    fn claims(&self, vid: u16, pid: u16) -> bool {
        vid == VID && definition_for(vid, pid).is_some()
    }

    fn describe(&self, physical_id: &str, cols: &[Collection], ctx: &ProbeContext) -> DeviceInfo {
        let first = &cols[0];
        let def = definition_for(first.vid, first.pid).expect("claimed ids have a definition");
        let mut i = ps_devices::detection_info(def, physical_id, first, cols.len(), Connection::Wired, Vec::new());
        if !def.soft_lighting() {
            return i;
        }
        let p = def.bloody().expect("bloody");
        i.conflicts = OFFICIAL_APPS.iter().filter(|a| ctx.running(a)).map(|_| "Bloody software".to_string()).take(1).collect();
        i.identity = match control_collection(p, cols) {
            Ok(_) => Identity::Confirmed(format!(
                "{} (USB ids and vendor collection {}:{}, the model id). Lighting uses volatile direct-colour reports only.",
                def.model, p.usage_page, p.usage
            )),
            Err(e) => Identity::Mismatch(format!("{e}: treated as unsupported")),
        };
        i.capabilities = ps_devices::soft_capabilities(def);
        i.lighting = Some(LightingModel::ZoneRgb);
        i
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Rec(Vec<Vec<u8>>);
    impl Io for Rec {
        fn set_feature(&mut self, r: &[u8]) -> Result<()> {
            self.0.push(r.to_vec());
            Ok(())
        }
    }

    #[test]
    fn first_frame_takes_control_then_sets_each_led_by_number() {
        let mut b = Bloody::new(Rec::default(), 15, Duration::ZERO);
        let mut c = vec![[0u8; 3]; 15];
        c[14] = [255, 0, 0]; // the scroll wheel on the W90 Max
        assert_eq!(b.frame(&c).unwrap(), FrameResult::Sent);
        let r = b.into_io().0;
        assert_eq!(r.len(), 3);
        assert_eq!(&r[0][..9], &[7, 3, 6, 1, 0, 0, 0, 0, 0]);
        assert_eq!(&r[1][..9], &[7, 3, 6, 0, 0, 0, 0, 0, 1]);
        assert_eq!(&r[2][..4], &[7, 3, 6, 2]);
        assert_eq!(&r[2][8 + 42..8 + 45], &[255, 0, 0]);
        assert!(r[2][8..8 + 42].iter().all(|b| *b == 0));
    }

    #[test]
    fn unchanged_frames_are_held_back() {
        let mut b = Bloody::new(Rec::default(), 2, Duration::ZERO);
        assert_eq!(b.frame(&[[1, 2, 3], [4, 5, 6]]).unwrap(), FrameResult::Sent);
        assert_eq!(b.frame(&[[1, 2, 3], [4, 5, 6]]).unwrap(), FrameResult::Unchanged);
        assert_eq!(b.frame(&[[1, 2, 3], [4, 5, 7]]).unwrap(), FrameResult::Sent);
    }

    #[test]
    fn only_the_three_lighting_templates_pass() {
        assert!(allowed(&take_control()) && allowed(&enable()) && allowed(&colours(&[[9, 9, 9]])));
        // Bootloader jump, SPI passthrough, flash commit, brightness/save and reads are refused.
        for head in [[7u8, 0x28, 1, 0], [7, 0x21, 0, 0], [7, 0x2F, 1, 0], [7, 0x11, 0, 0], [7, 0x0A, 0, 0], [7, 0x1F, 0, 0], [7, 0x03, 6, 5], [7, 0x03, 3, 0x0B]] {
            let mut r = [0u8; LEN];
            r[..4].copy_from_slice(&head);
            assert!(!allowed(&r), "{head:02X?} must be refused");
        }
        let mut odd = enable();
        odd[9] = 1;
        assert!(!allowed(&odd), "the enable report allows no other bytes");
    }

    #[test]
    fn every_bloody_definition_fits_its_report() {
        let defs: Vec<_> = ps_devices::all().iter().filter(|d| d.bloody().is_some()).collect();
        assert!(defs.len() >= 6);
        for d in defs {
            assert!(is_model(&d.id), "{} has working lighting", d.id);
            let p = d.bloody().unwrap();
            assert!(d.zones.iter().all(|z| z.led < u16::from(p.leds)), "{}", d.id);
        }
    }
}
