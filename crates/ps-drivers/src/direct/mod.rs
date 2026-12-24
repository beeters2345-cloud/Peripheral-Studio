//! Drivers for devices that stream volatile colours over HID.
//!
//! Each driver was written for Peripheral Studio from documentation and from protocol facts
//! published by other projects (listed at each module; no code was copied). None has been tested
//! on hardware by this project unless its definition says so.
//!
//! Safety: a driver can only send reports that match its own [`Rule`]s, and never one on the
//! permanent list in [`forbidden_report`] (saving to the device, firmware, pairing). Both checks
//! run on every report, right before it reaches the device.

mod asus;
mod corsair;
mod hyperx;
mod logitech;
mod other;
mod steelseries;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use ps_core::{Collection, Connection, Error, Identity, Result};
use ps_devices::{Definition, DirectDriver, DirectParams, Protocol};
use ps_hid::HidIo;

use crate::{FrameResult, LightingDriver};

pub type Px = [u8; 3];

/// One kind of report a driver may send: feature or output, exact length, fixed leading bytes.
#[derive(Debug, Clone, Copy)]
pub struct Rule {
    pub feature: bool,
    pub len: usize,
    /// Leading bytes; [`ANY`] matches every value.
    pub head: &'static [i16],
}

pub(crate) const ANY: i16 = -1;

pub(crate) const fn out(len: usize, head: &'static [i16]) -> Rule {
    Rule { feature: false, len, head }
}

pub(crate) const fn feat(len: usize, head: &'static [i16]) -> Rule {
    Rule { feature: true, len, head }
}

impl Rule {
    pub fn matches(&self, feature: bool, r: &[u8]) -> bool {
        self.feature == feature && self.len == r.len() && self.head.iter().zip(r).all(|(h, b)| *h == ANY || *h == i16::from(*b))
    }
}

/// Reports no driver may ever send, whatever its own rules say: saves to the device's memory,
/// firmware updates, bootloader and pairing commands.
pub fn forbidden_report(driver: DirectDriver, r: &[u8]) -> bool {
    use DirectDriver as D;
    let at = |i: usize| r.get(i).copied().unwrap_or(0);
    match driver {
        // `50 55` saves, `50 03` saves the profile (Aura keyboards and mice; EE on the mat).
        D::AsusKeys | D::AsusMouse | D::AsusMouseDirect | D::AsusStand | D::AsusMat | D::AsusTerminal => at(1) == 0x50 && matches!(at(2), 0x55 | 0x03),
        D::CoolerMasterMm711 => at(1) == 0x50 && at(2) == 0x55,
        // Legacy Corsair: 07 13 stores a mouse profile, 0A/0C are firmware updates.
        D::CorsairK55 | D::CorsairLegacyKeyboard | D::CorsairLegacyMouse | D::CorsairLegacyStrip => (at(1) == 0x07 && at(2) == 0x13) || matches!(at(1), 0x0A..=0x0C),
        // Bragi: property 03 is the mode; every other property write is stored or changes pairing.
        D::CorsairBragi => at(2) == 0x01 && at(3) != 0x03,
        D::SteelseriesAerox => at(1) == 0x2D || at(1) == 0x11,
        D::SteelseriesRival5 | D::SteelseriesApex3 => matches!(at(1), 0x11 | 0x59),
        D::SteelseriesRival3 | D::SteelseriesRival100 | D::SteelseriesRival300 | D::SteelseriesSensei => matches!(at(1), 0x09 | 0x59 | 0x11),
        _ => false,
    }
}

/// The transport a driver sees: every report is checked before it is passed on.
pub struct Guard<'a> {
    io: &'a mut dyn HidIo,
    driver: DirectDriver,
    rules: &'static [Rule],
}

impl Guard<'_> {
    fn check(&self, feature: bool, r: &[u8]) -> Result<()> {
        if forbidden_report(self.driver, r) || !self.rules.iter().any(|x| x.matches(feature, r)) {
            return Err(Error::NotAllowed(r.get(1).copied().unwrap_or(0)));
        }
        Ok(())
    }
    /// Sends `head` padded with zeros to `len` as an output report.
    pub fn write(&mut self, len: usize, head: &[u8]) -> Result<()> {
        let mut r = vec![0u8; len];
        r[..head.len()].copy_from_slice(head);
        self.check(false, &r)?;
        self.io.write(&r)
    }
    /// Sends `head` padded with zeros to `len` as a feature report.
    pub fn feature(&mut self, len: usize, head: &[u8]) -> Result<()> {
        let mut r = vec![0u8; len];
        r[..head.len()].copy_from_slice(head);
        self.check(true, &r)?;
        self.io.set_feature(&r)
    }
    /// Reads a feature report.
    pub fn get_feature(&mut self, id: u8, len: usize) -> Result<Vec<u8>> {
        let mut b = vec![0u8; len];
        b[0] = id;
        let n = self.io.get_feature(&mut b)?;
        b.truncate(n);
        Ok(b)
    }
    /// The next input report, or `None` when nothing arrived in time.
    pub fn read(&mut self, ms: u64) -> Result<Option<Vec<u8>>> {
        let mut b = [0u8; 1025];
        let n = self.io.read(&mut b, Duration::from_millis(ms))?;
        Ok((n > 0).then(|| b[..n].to_vec()))
    }
    /// A short pause the device needs between two reports.
    pub fn pause(&self, ms: u64) {
        if cfg!(not(test)) {
            std::thread::sleep(Duration::from_millis(ms));
        }
    }
}

/// One protocol: how to take control, show a frame and give control back.
pub trait Wire: Send {
    fn rules(&self) -> &'static [Rule];
    fn begin(&mut self, _io: &mut Guard) -> Result<()> {
        Ok(())
    }
    /// `c[n]` is the colour of the light the device calls `n`.
    fn frame(&mut self, io: &mut Guard, c: &[Px]) -> Result<()>;
    /// Returns the device to its own lighting. Drivers whose protocol has no such command leave
    /// this empty; the device then returns when it is reconnected.
    fn release(&mut self, _io: &mut Guard) -> Result<()> {
        Ok(())
    }
}

/// The LED numbers a definition draws, in ascending order.
pub fn used_leds(def: &Definition) -> Vec<u16> {
    let keys = ps_devices::layout(def).map(|l| l.keys).unwrap_or_default();
    keys.iter().filter_map(|k| k.led).collect::<BTreeSet<_>>().into_iter().collect()
}

fn wire(def: &Definition, p: &DirectParams, connection: Connection) -> Result<Box<dyn Wire>> {
    use DirectDriver as D;
    let leds = used_leds(def);
    Ok(match p.driver {
        D::AsusKeys => Box::new(asus::Keys { leds }),
        D::AsusMouse => Box::new(asus::Mouse::new(leds, p)),
        D::AsusMouseDirect => Box::new(asus::MouseDirect { count: usize::from(slots(def)) }),
        D::AsusStand => Box::new(asus::Stand),
        D::AsusMat => Box::new(asus::Mat),
        D::AsusTerminal => Box::new(asus::Terminal),
        D::CoolerMasterMm711 => Box::new(other::Mm711),
        D::CorsairBragi => Box::new(corsair::Bragi::new(def, p, connection)?),
        D::CorsairK55 => Box::new(corsair::K55::default()),
        D::CorsairLegacyKeyboard => Box::new(corsair::LegacyKeyboard::new(p)),
        D::CorsairLegacyMouse => Box::new(corsair::LegacyMouse { leds }),
        D::CorsairLegacyStrip => Box::new(corsair::LegacyStrip { kind: p.opt("kind", 4) as u8, count: slots(def) as u8 }),
        D::CorsairVoid => Box::new(corsair::Void::default()),
        D::EvgaKeyboard => Box::new(other::Evga),
        D::HyperxFrame => Box::new(hyperx::Frame { packets: p.opt("packets", 9).clamp(1, 16) as usize, start: p.opt("start", 9) as u8 }),
        D::HyperxHaste => Box::new(hyperx::Haste),
        D::HyperxMouseColour => Box::new(hyperx::MouseColour { zones: slots(def).min(2) as usize }),
        D::HyperxReport07Keys => Box::new(hyperx::Report07 { bar: p.opt("bar", 0) != 0 }),
        D::HyperxSurge => Box::new(hyperx::Surge),
        D::LogitechPerKey => Box::new(logitech::PerKey { leds, feature: 0 }),
        D::LogitechPerKeyV2 => Box::new(logitech::PerKeyV2 { leds, feature: 0 }),
        D::LogitechZones => Box::new(logitech::Zones::new(p, leds)),
        D::RoccatKoneAimo => Box::new(other::KoneAimo),
        D::RoccatKoneXp => Box::new(other::KoneXp),
        D::RoccatStrip => Box::new(other::RoccatStrip { count: slots(def) as usize }),
        D::SteelseriesAerox => Box::new(steelseries::Aerox { leds }),
        D::SteelseriesApex3 => Box::new(steelseries::Apex3),
        D::SteelseriesApexM750 => Box::new(steelseries::ApexM750),
        D::SteelseriesRival100 => Box::new(steelseries::Rival100),
        D::SteelseriesRival3 => Box::new(steelseries::Rival3 { leds }),
        D::SteelseriesRival300 => Box::new(steelseries::Rival300 { leds }),
        D::SteelseriesRival5 => Box::new(steelseries::Rival5),
        D::SteelseriesSensei => Box::new(steelseries::Sensei { leds }),
    })
}

/// Highest LED number drawn plus one.
fn slots(def: &Definition) -> u16 {
    used_leds(def).last().map_or(0, |l| l + 1)
}

/// A streaming device: rate limit, unchanged-frame detection and the driver's safety rules.
pub struct Direct {
    io: Box<dyn HidIo>,
    wire: Box<dyn Wire>,
    driver: DirectDriver,
    slots: usize,
    interval: Duration,
    started: bool,
    /// When the last write began, and its colours.
    last: Option<(Instant, Vec<Px>)>,
    /// When the last write ended.
    rested: Instant,
}

impl Direct {
    pub fn new(def: &Definition, connection: Connection, io: Box<dyn HidIo>) -> Result<Self> {
        let Protocol::Direct(p) = &def.protocol else {
            return Err(Error::Unsupported(format!("{} is not a direct-colour device", def.model)));
        };
        if !def.soft_lighting() {
            return Err(Error::Unsupported(format!("{} is detection only", def.model)));
        }
        if !p.works_over(connection) {
            return Err(Error::Unsupported("lighting is available over the cable only".into()));
        }
        Ok(Self {
            io,
            wire: wire(def, p, connection)?,
            driver: p.driver,
            slots: usize::from(slots(def)),
            interval: Duration::from_millis(u64::from(p.frame_ms.unwrap_or(40))),
            started: false,
            last: None,
            rested: Instant::now(),
        })
    }

    fn with<T>(&mut self, f: impl FnOnce(&mut dyn Wire, &mut Guard) -> Result<T>) -> Result<T> {
        let rules = self.wire.rules();
        f(self.wire.as_mut(), &mut Guard { io: self.io.as_mut(), driver: self.driver, rules })
    }
}

impl LightingDriver for Direct {
    fn frame(&mut self, colours: &[Px]) -> Result<FrameResult> {
        let mut c = colours.to_vec();
        c.resize(self.slots, [0; 3]);
        if let Some((t, prev)) = &self.last {
            // Start to start, so a long write does not slow the animation down; the device still
            // gets at least half a frame time of rest after each write.
            if t.elapsed() < self.interval || self.rested.elapsed() < self.interval / 2 {
                return Ok(FrameResult::TooSoon);
            }
            if *prev == c && t.elapsed() < Duration::from_secs(2) {
                return Ok(FrameResult::Unchanged);
            }
        }
        if !self.started {
            // Set first: if taking control fails half-way, `release` still gives it back.
            self.started = true;
            self.with(|w, io| w.begin(io))?;
        }
        let begun = Instant::now();
        self.with(|w, io| w.frame(io, &c))?;
        self.rested = Instant::now();
        self.last = Some((begun, c));
        Ok(FrameResult::Sent)
    }

    fn live_message(&self) -> &'static str {
        "Live (experimental): colours sent. This device has not been tested with Peripheral Studio yet."
    }

    fn release(&mut self) -> Result<()> {
        if !std::mem::take(&mut self.started) {
            return Ok(());
        }
        self.last = None;
        self.with(|w, io| w.release(io))
    }
}

impl Drop for Direct {
    fn drop(&mut self) {
        let _ = self.release();
    }
}

/// The one collection a definition's control address names. Zero or several matches are an error:
/// Peripheral Studio never guesses where to send.
pub fn control_collection<'a>(p: &DirectParams, cols: &'a [Collection]) -> Result<&'a Collection> {
    for [iface, page, usage] in p.controls() {
        let hits: Vec<&Collection> = cols
            .iter()
            .filter(|c| (c.interface < 0 || c.interface == i32::from(iface)) && (page == 0 || (c.usage_page == page && c.usage == usage)))
            .filter(|c| ps_hid::forbidden(c).is_none())
            .collect();
        match hits.as_slice() {
            [one] => return Ok(one),
            [] => {}
            _ => return Err(Error::Hid("more than one lighting interface matches".into())),
        }
    }
    let [i, page, usage] = p.control;
    Err(Error::Hid(format!("the lighting interface {i} ({page:04X}:{usage:04X}) is not present")))
}

/// Logitech's 64-byte reports live on their own collection; this sends each report to the right one.
struct Router {
    main: Box<dyn HidIo>,
    long: Box<dyn HidIo>,
}

impl HidIo for Router {
    fn set_feature(&mut self, r: &[u8]) -> Result<()> {
        self.main.set_feature(r)
    }
    fn get_feature(&mut self, b: &mut [u8]) -> Result<usize> {
        self.main.get_feature(b)
    }
    fn write(&mut self, r: &[u8]) -> Result<()> {
        if r.first() == Some(&0x12) { self.long.write(r) } else { self.main.write(r) }
    }
    fn read(&mut self, b: &mut [u8], t: Duration) -> Result<usize> {
        self.main.read(b, t)
    }
}

pub fn open(def: &Definition, connection: Connection, cols: &[Collection]) -> Result<Direct> {
    let Protocol::Direct(p) = &def.protocol else {
        return Err(Error::Unsupported(format!("{} is not a direct-colour device", def.model)));
    };
    let c = control_collection(p, cols)?;
    let main: Box<dyn HidIo> = Box::new(ps_hid::open(c)?);
    let io = if p.driver == DirectDriver::LogitechPerKey {
        let mut it = cols.iter().filter(|x| x.interface == c.interface && x.usage_page == c.usage_page && x.usage == 0x0604);
        match (it.next(), it.next()) {
            (Some(l), None) => Box::new(Router { main, long: Box::new(ps_hid::open(l)?) }),
            _ => return Err(Error::Hid("the keyboard's 64-byte report interface is not present".into())),
        }
    } else {
        main
    };
    Direct::new(def, connection, io)
}

/// What discovery may say about a direct device without sending it anything.
pub fn identity(def: &Definition, cols: &[Collection], permitted: bool) -> Identity {
    let Protocol::Direct(p) = &def.protocol else {
        return Identity::IdsOnly("not a direct-colour device".into());
    };
    match control_collection(p, cols) {
        Err(e) => Identity::Mismatch(format!("{e}: treated as unsupported")),
        Ok(_) if !permitted => Identity::IdsOnly(format!(
            "Recognised as the {} {} by its USB ids and lighting interface. Experimental: nothing is sent to it until you turn on Sync.",
            def.vendor, def.model
        )),
        Ok(_) => Identity::Confirmed(format!(
            "{} {} (USB ids and lighting interface). Experimental driver: volatile colours only, not yet tested on this device.",
            def.vendor, def.model
        )),
    }
}
