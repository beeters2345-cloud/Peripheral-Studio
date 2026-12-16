//! Adaptive hardware compensation: per-colour brightness limits for a faulty lighting zone.
//!
//! Some LEDs misbehave above a brightness that depends on the colour. On the owner's Razer Naga
//! Pro, the 12-button side plate turns red when certain colours get too bright; the fault predates
//! Peripheral Studio. This module stores, per lighting zone, the highest brightness each colour
//! is still shown correctly at, and lowers any colour above its limit. It is the last colour stage:
//!
//! effect → compositing → master brightness → calibration → **adaptive compensation** → device.
//!
//! The model:
//!
//! * **Calibration points**: a colour (hue, saturation), a limit (the highest HSV value, 0..1,
//!   the owner confirmed as stable) and optional channel levels (red, green, blue, each 0..1, that
//!   only reduce). Nine defaults: red, orange, yellow, green, cyan, blue, purple and magenta at
//!   full saturation, and white (neutral). Custom points can be added at any hue and saturation.
//! * **Interpolation**: points are grouped by saturation into a *neutral* value (saturation below
//!   [`NEUTRAL_SAT`]), a *pastel* ring and a *vivid* ring (saturation from [`VIVID_SAT`]). Within a
//!   ring, limits are interpolated linearly along the hue circle, wrapping between magenta and red,
//!   so green at 60 % and cyan at 80 % give 70 % at 150°. Across rings the limit is interpolated
//!   linearly in saturation, down to the neutral value at saturation 0. Pastel and neutral colours
//!   therefore keep their own limits, and the result is continuous in hue and saturation: there
//!   are no jumps, so animated colours never flicker at a boundary.
//! * **Lookup table**: the interpolation is precomputed on a 1° × 0.05 grid and read bilinearly.
//! * **Applying**: the channel levels are applied, then if the colour's value is above its limit
//!   all three channels are scaled by the same factor. Scaling RGB keeps hue and saturation
//!   exactly, so only brightness changes. No factor is ever above 1: the output is never brighter
//!   than what was requested.
//!
//! Peripheral Studio cannot see the LED, so a point is only "working" or "faulty" when the owner
//! says so ([`PointStatus`]).
//!
//! **Zones.** A [`SidePanelProfile`] belongs to one physical side panel and holds an independent
//! [`ZoneCalibration`] for every LED slot the owner explicitly selected. Nothing is compensated
//! by default: a slot without an enabled zone calibration passes through unchanged, and so does
//! every slot of a profile that has none. Slots are the protocol's LED indices (the Naga Pro's
//! custom frame has three); the owner names them after identifying them physically.
//!
//! **Migration.** State files written before zones were chosen explicitly (no `version`) are
//! read with [`LegacyAdaptiveState`] and converted by [`LegacyAdaptiveState::migrate`]: every
//! calibration is kept as [`PendingCalibration`] and applies to no zone until the owner assigns it.

use ps_core::Rgb;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Saturation below which a point describes a neutral colour (white or grey).
pub const NEUTRAL_SAT: f32 = 0.15;
/// Saturation from which a point belongs to the vivid ring.
pub const VIVID_SAT: f32 = 0.7;
/// Largest safety margin (fraction of every limit).
pub const MAX_MARGIN: f32 = 0.3;

const HUE_BINS: usize = 360;
const SAT_ROWS: usize = 21;

/// What the owner observed for a calibration point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PointStatus {
    /// Not tested yet.
    #[default]
    Untested,
    /// The owner confirmed the colour looks right at the stored limit.
    Working,
    /// The owner saw the colour go wrong; the limit is being lowered.
    Faulty,
}

/// One colour and the highest brightness it is shown correctly at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdaptivePoint {
    /// Stable id (`red`, `white`, … for the defaults).
    pub id: String,
    pub name: String,
    /// Hue in degrees, 0..360. Ignored for neutral points.
    pub hue: f32,
    /// HSV saturation, 0..1.
    pub saturation: f32,
    /// Highest stable brightness (HSV value), 0..1.
    pub max: f32,
    /// Red, green and blue levels, 0..1 (1 = unchanged).
    pub channels: [f32; 3],
    pub status: PointStatus,
    /// One of the nine default points (cannot be deleted, only reset).
    pub builtin: bool,
}

impl Default for AdaptivePoint {
    fn default() -> Self {
        Self { id: String::new(), name: String::new(), hue: 0.0, saturation: 1.0, max: 1.0, channels: [1.0; 3], status: PointStatus::Untested, builtin: false }
    }
}

/// The default calibration points: eight hues at full saturation and white.
pub fn default_points() -> Vec<AdaptivePoint> {
    let p = |id: &str, name: &str, hue: f32, saturation: f32| AdaptivePoint { id: id.into(), name: name.into(), hue, saturation, builtin: true, ..AdaptivePoint::default() };
    vec![
        p("red", "Red", 0.0, 1.0),
        p("orange", "Orange", 30.0, 1.0),
        p("yellow", "Yellow", 60.0, 1.0),
        p("green", "Green", 120.0, 1.0),
        p("cyan", "Cyan", 180.0, 1.0),
        p("blue", "Blue", 240.0, 1.0),
        p("purple", "Purple", 270.0, 1.0),
        p("magenta", "Magenta", 300.0, 1.0),
        p("white", "White", 0.0, 0.0),
    ]
}

/// One calibration (points and margin) applied to some LED slots. This is the unit the lookup
/// table is compiled from; the wizard and the curve work on it for the zone being calibrated.
/// (Before zones were explicit, it was also the stored profile format: see [`LegacyAdaptiveState`].)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdaptiveProfile {
    /// Empty when the UI creates a profile; the store assigns one.
    pub id: String,
    pub name: String,
    pub modified: u64,
    /// LED slots this profile limits; other slots pass unchanged.
    pub zones: Vec<u16>,
    /// Fraction 0..[`MAX_MARGIN`] taken off every limit, for extra headroom.
    pub margin: f32,
    pub points: Vec<AdaptivePoint>,
}

impl Default for AdaptiveProfile {
    fn default() -> Self {
        Self { id: String::new(), name: "Side plate".into(), modified: 0, zones: Vec::new(), margin: 0.0, points: default_points() }
    }
}

fn unit(v: f32, default: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { default }
}

impl AdaptiveProfile {
    /// Clamps every value into range, drops duplicate zones, and restores missing default points.
    pub fn sanitized(mut self) -> Self {
        self.margin = if self.margin.is_finite() { self.margin.clamp(0.0, MAX_MARGIN) } else { 0.0 };
        self.zones.sort_unstable();
        self.zones.dedup();
        for p in &mut self.points {
            p.hue = if p.hue.is_finite() { p.hue.rem_euclid(360.0) } else { 0.0 };
            p.saturation = unit(p.saturation, 1.0);
            p.max = unit(p.max, 1.0);
            for c in &mut p.channels {
                *c = unit(*c, 1.0);
            }
            p.name = p.name.trim().chars().filter(|c| !c.is_control()).take(40).collect();
        }
        for d in default_points() {
            if !self.points.iter().any(|p| p.builtin && p.id == d.id) {
                self.points.push(d);
            }
        }
        self
    }

    /// Precomputes the lookup table.
    pub fn compile(&self) -> Compensator {
        Compensator::new(self)
    }
}

/// Current [`AdaptiveState`] file version.
pub const STATE_VERSION: u32 = 2;

/// The adaptive calibration of one LED slot within a side panel profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZoneCalibration {
    /// LED slot in the device's frame (hardware index).
    pub slot: u16,
    /// Compensation on for this zone.
    pub enabled: bool,
    /// Fraction 0..[`MAX_MARGIN`] taken off every limit.
    pub margin: f32,
    pub points: Vec<AdaptivePoint>,
}

impl Default for ZoneCalibration {
    fn default() -> Self {
        Self { slot: 0, enabled: true, margin: 0.0, points: default_points() }
    }
}

impl ZoneCalibration {
    pub fn new(slot: u16) -> Self {
        Self { slot, ..Self::default() }
    }

    /// The calibration as a compile unit for this slot.
    pub fn as_profile(&self) -> AdaptiveProfile {
        AdaptiveProfile { id: String::new(), name: String::new(), modified: 0, zones: vec![self.slot], margin: self.margin, points: self.points.clone() }
    }

    pub fn sanitized(self) -> Self {
        let p = self.as_profile().sanitized();
        Self { slot: self.slot, enabled: self.enabled, margin: p.margin, points: p.points }
    }

    /// Whether any colour of this zone is limited at all.
    pub fn limits_anything(&self) -> bool {
        self.margin > 0.0 || self.points.iter().any(|p| p.max < 1.0 || p.channels.iter().any(|c| *c < 1.0))
    }
}

/// Calibration data kept from an earlier version that did not ask which zone it is for. It is
/// never applied until the owner assigns it to a zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PendingCalibration {
    pub margin: f32,
    pub points: Vec<AdaptivePoint>,
    /// Slots the old version applied it to (shown to the owner, not used).
    pub former_zones: Vec<u16>,
}

/// Calibrations for one physical side panel: an independent calibration per selected zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SidePanelProfile {
    /// Empty when the UI creates a profile; the store assigns one.
    pub id: String,
    pub name: String,
    pub modified: u64,
    /// Explicitly selected zones, one calibration each (no slot twice).
    pub zones: Vec<ZoneCalibration>,
    pub pending: Option<PendingCalibration>,
}

impl Default for SidePanelProfile {
    fn default() -> Self {
        Self { id: String::new(), name: "Side panel".into(), modified: 0, zones: Vec::new(), pending: None }
    }
}

impl SidePanelProfile {
    /// Values clamped, missing default points restored, a slot listed twice kept once (first).
    pub fn sanitized(mut self) -> Self {
        let mut seen = std::collections::HashSet::new();
        self.zones.retain(|z| seen.insert(z.slot));
        self.zones = self.zones.into_iter().map(ZoneCalibration::sanitized).collect();
        self.zones.sort_by_key(|z| z.slot);
        if let Some(p) = self.pending.take() {
            let c = AdaptiveProfile { margin: p.margin, points: p.points, ..AdaptiveProfile::default() }.sanitized();
            self.pending = Some(PendingCalibration { margin: c.margin, points: c.points, former_zones: p.former_zones });
        }
        self
    }

    pub fn zone(&self, slot: u16) -> Option<&ZoneCalibration> {
        self.zones.iter().find(|z| z.slot == slot)
    }

    /// Precomputes one lookup table per enabled zone.
    pub fn compile(&self) -> Compensator {
        Compensator::for_panel(self)
    }
}

/// A device model's side panel profiles, which one is applied, and the owner's zone names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdaptiveState {
    pub version: u32,
    pub enabled: bool,
    pub active: Option<String>,
    pub profiles: Vec<SidePanelProfile>,
    /// Names the owner gave LED slots after identifying them (slot → name).
    pub zone_names: BTreeMap<u16, String>,
}

impl Default for AdaptiveState {
    fn default() -> Self {
        Self { version: STATE_VERSION, enabled: false, active: None, profiles: Vec::new(), zone_names: BTreeMap::new() }
    }
}

impl AdaptiveState {
    /// The profile to apply, if compensation is on and a profile is chosen. Only its enabled
    /// zones are compensated.
    pub fn applied(&self) -> Option<SidePanelProfile> {
        if !self.enabled {
            return None;
        }
        let id = self.active.as_deref()?;
        self.profiles.iter().find(|p| p.id == id).map(|p| p.clone().sanitized())
    }

    /// Clamps names (40 characters, no control characters, empty names dropped).
    pub fn sanitized(mut self) -> Self {
        self.version = STATE_VERSION;
        self.profiles = self.profiles.into_iter().map(SidePanelProfile::sanitized).collect();
        self.zone_names = std::mem::take(&mut self.zone_names)
            .into_iter()
            .map(|(k, v)| (k, v.trim().chars().filter(|c| !c.is_control()).take(40).collect::<String>()))
            .filter(|(_, v)| !v.is_empty())
            .collect();
        self
    }
}

/// The state file before zones were chosen explicitly (no `version` field): one calibration per
/// profile with a list of slots.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LegacyAdaptiveState {
    pub enabled: bool,
    pub active: Option<String>,
    pub profiles: Vec<AdaptiveProfile>,
}

impl LegacyAdaptiveState {
    /// Keeps every profile, name and calibration value, but assigns none of them to a zone:
    /// each calibration becomes [`PendingCalibration`] (with the slots it used to cover, for the
    /// owner's reference) and stays inactive until the owner assigns it explicitly.
    pub fn migrate(self) -> AdaptiveState {
        let profiles = self
            .profiles
            .into_iter()
            .map(|p| {
                let p = p.sanitized();
                SidePanelProfile { id: p.id, name: p.name, modified: p.modified, zones: Vec::new(), pending: Some(PendingCalibration { margin: p.margin, points: p.points, former_zones: p.zones }) }
            })
            .collect();
        AdaptiveState { version: STATE_VERSION, enabled: self.enabled, active: self.active, profiles, zone_names: BTreeMap::new() }
    }
}

/// Limit and channel levels at one colour: `[limit, red, green, blue]`.
type Entry = [f32; 4];

fn lerp4(a: Entry, b: Entry, t: f32) -> Entry {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
}

fn entry(p: &AdaptivePoint) -> Entry {
    [p.max, p.channels[0], p.channels[1], p.channels[2]]
}

/// A ring of points at similar saturation, sorted by hue.
struct Ring {
    saturation: f32,
    points: Vec<(f32, Entry)>,
}

impl Ring {
    fn new(points: &[&AdaptivePoint]) -> Option<Self> {
        if points.is_empty() {
            return None;
        }
        let saturation = points.iter().map(|p| p.saturation).sum::<f32>() / points.len() as f32;
        let mut v: Vec<(f32, Entry)> = points.iter().map(|p| (p.hue.rem_euclid(360.0), entry(p))).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Two points at the same hue: the lower limit wins (the safer one).
        v.dedup_by(|b, a| {
            if (a.0 - b.0).abs() < 1e-3 {
                for i in 0..4 {
                    a.1[i] = a.1[i].min(b.1[i]);
                }
                true
            } else {
                false
            }
        });
        Some(Self { saturation, points: v })
    }

    /// Linear interpolation along the hue circle, wrapping through 360° = 0°.
    fn at(&self, hue: f32) -> Entry {
        let v = &self.points;
        if v.len() == 1 {
            return v[0].1;
        }
        let h = hue.rem_euclid(360.0);
        let next = v.iter().position(|p| p.0 > h).unwrap_or(0);
        let prev = if next == 0 { v.len() - 1 } else { next - 1 };
        let (h0, e0) = v[prev];
        let (h1, e1) = v[next];
        let span = (h1 - h0).rem_euclid(360.0);
        let span = if span == 0.0 { 360.0 } else { span };
        let t = ((h - h0).rem_euclid(360.0) / span).clamp(0.0, 1.0);
        lerp4(e0, e1, t)
    }
}

/// The precomputed table of one calibration.
#[derive(Debug)]
struct ZoneLut {
    lut: Vec<Entry>,
    margin: f32,
}

impl ZoneLut {
    fn new(p: &AdaptiveProfile) -> Self {
        let p = p.clone().sanitized();
        let neutral: Vec<&AdaptivePoint> = p.points.iter().filter(|x| x.saturation < NEUTRAL_SAT).collect();
        let pastel: Vec<&AdaptivePoint> = p.points.iter().filter(|x| x.saturation >= NEUTRAL_SAT && x.saturation < VIVID_SAT).collect();
        let vivid: Vec<&AdaptivePoint> = p.points.iter().filter(|x| x.saturation >= VIVID_SAT).collect();
        let n: Entry = if neutral.is_empty() {
            [1.0; 4]
        } else {
            // Several neutral points: the safest limit and channel levels.
            neutral.iter().map(|x| entry(x)).fold([1.0f32; 4], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2]), a[3].min(b[3])])
        };
        let rings: Vec<Ring> = [Ring::new(&pastel), Ring::new(&vivid)].into_iter().flatten().collect();
        let mut lut = vec![[1.0f32; 4]; HUE_BINS * SAT_ROWS];
        for h in 0..HUE_BINS {
            let hue = h as f32;
            // Knots along saturation: neutral at 0, then each ring at its mean saturation.
            let knots: Vec<(f32, Entry)> = std::iter::once((0.0, n)).chain(rings.iter().map(|r| (r.saturation.max(1e-3), r.at(hue)))).collect();
            for s in 0..SAT_ROWS {
                let sat = s as f32 / (SAT_ROWS - 1) as f32;
                let e = match knots.iter().position(|k| k.0 >= sat) {
                    Some(0) => knots[0].1,
                    Some(i) => {
                        let (s0, e0) = knots[i - 1];
                        let (s1, e1) = knots[i];
                        lerp4(e0, e1, (sat - s0) / (s1 - s0).max(1e-6))
                    }
                    None => knots[knots.len() - 1].1,
                };
                lut[s * HUE_BINS + h] = e;
            }
        }
        Self { lut, margin: p.margin }
    }

    fn is_identity(&self) -> bool {
        self.margin == 0.0 && self.lut.iter().all(|e| e.iter().all(|v| *v >= 1.0))
    }

    fn at(&self, hue: f32, sat: f32) -> ([f32; 3], f32) {
        let h = if hue.is_finite() { hue.rem_euclid(360.0) } else { 0.0 };
        let s = unit(sat, 0.0) * (SAT_ROWS - 1) as f32;
        let (h0, s0) = (h.floor() as usize % HUE_BINS, (s.floor() as usize).min(SAT_ROWS - 1));
        let (h1, s1) = ((h0 + 1) % HUE_BINS, (s0 + 1).min(SAT_ROWS - 1));
        let (th, ts) = (h - h.floor(), s - s.floor());
        let get = |hh: usize, ss: usize| self.lut[ss * HUE_BINS + hh];
        let e = lerp4(lerp4(get(h0, s0), get(h1, s0), th), lerp4(get(h0, s1), get(h1, s1), th), ts);
        ([e[1], e[2], e[3]], e[0] * (1.0 - self.margin))
    }

    fn apply(&self, c: Rgb) -> Rgb {
        let v = c.r.max(c.g).max(c.b);
        if v == 0 {
            return c;
        }
        let (hue, sat) = hue_sat(c);
        let (ch, limit) = self.at(hue, sat);
        let (mut r, mut g, mut b) = (f32::from(c.r) * ch[0], f32::from(c.g) * ch[1], f32::from(c.b) * ch[2]);
        let m = r.max(g).max(b) / 255.0;
        if m > limit {
            let k = if m > 0.0 { limit / m } else { 0.0 };
            r *= k;
            g *= k;
            b *= k;
        }
        // Rounding never goes above the input: every factor was at most 1.
        let q = |x: f32, orig: u8| (x.round().clamp(0.0, 255.0) as u8).min(orig);
        Rgb::new(q(r, c.r), q(g, c.g), q(b, c.b))
    }
}

/// The compiled lookup tables: one per compensated LED slot. Slots without one pass unchanged.
#[derive(Debug, Clone, Default)]
pub struct Compensator {
    /// `slots[slot]`: the slot's table, if it is compensated.
    slots: Vec<Option<std::sync::Arc<ZoneLut>>>,
    /// The table of a single calibration, for evaluating colours ([`Compensator::apply_rgb`]).
    single: Option<std::sync::Arc<ZoneLut>>,
}

impl Compensator {
    /// One calibration on the slots it lists.
    fn new(profile: &AdaptiveProfile) -> Self {
        let lut = std::sync::Arc::new(ZoneLut::new(profile));
        let mut c = Self { slots: Vec::new(), single: Some(lut.clone()) };
        if !lut.is_identity() {
            for z in &profile.clone().sanitized().zones {
                c.put(*z, lut.clone());
            }
        }
        c
    }

    /// Every enabled zone of a side panel profile, each with its own table.
    pub fn for_panel(p: &SidePanelProfile) -> Self {
        let mut c = Self::default();
        for z in p.zones.iter().filter(|z| z.enabled) {
            let lut = ZoneLut::new(&z.as_profile());
            if !lut.is_identity() {
                c.put(z.slot, std::sync::Arc::new(lut));
            }
        }
        c
    }

    fn put(&mut self, slot: u16, lut: std::sync::Arc<ZoneLut>) {
        let i = slot as usize;
        if self.slots.len() <= i {
            self.slots.resize(i + 1, None);
        }
        self.slots[i] = Some(lut);
    }

    /// Whether this compensator changes nothing on any slot.
    pub fn is_identity(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }

    /// Whether `slot` is compensated.
    pub fn covers(&self, slot: usize) -> bool {
        self.slots.get(slot).is_some_and(Option::is_some)
    }

    /// The compensated slots.
    pub fn slots(&self) -> impl Iterator<Item = usize> + '_ {
        self.slots.iter().enumerate().filter(|(_, l)| l.is_some()).map(|(i, _)| i)
    }

    /// The interpolated limit (margin applied) and channel levels of the single calibration at a
    /// hue (degrees) and saturation (0..1), read bilinearly from the table.
    pub fn at(&self, hue: f32, sat: f32) -> ([f32; 3], f32) {
        match &self.single {
            Some(l) => l.at(hue, sat),
            None => ([1.0; 3], 1.0),
        }
    }

    /// A colour through the single calibration (evaluation; the zone check is up to the caller).
    pub fn apply_rgb(&self, c: Rgb) -> Rgb {
        match &self.single {
            Some(l) => l.apply(c),
            None => c,
        }
    }

    /// A colour on `slot`: compensated only if the slot is.
    pub fn apply_slot(&self, slot: usize, c: Rgb) -> Rgb {
        match self.slots.get(slot) {
            Some(Some(l)) => l.apply(c),
            _ => c,
        }
    }

    /// Compensates the compensated slots of a frame (`frame[slot]`); all others are untouched.
    pub fn apply_frame(&self, frame: &mut [Rgb]) {
        for (i, l) in self.slots.iter().enumerate() {
            if let (Some(l), Some(px)) = (l, frame.get_mut(i)) {
                *px = l.apply(*px);
            }
        }
    }
}

/// HSV hue (degrees) and saturation of an 8-bit colour.
pub fn hue_sat(c: Rgb) -> (f32, f32) {
    let (r, g, b) = (f32::from(c.r), f32::from(c.g), f32::from(c.b));
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max <= 0.0 {
        return (0.0, 0.0);
    }
    let d = max - min;
    let s = d / max;
    if d <= 0.0 {
        return (0.0, 0.0);
    }
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h.rem_euclid(360.0), s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(edit: impl Fn(&mut AdaptivePoint)) -> AdaptiveProfile {
        let mut p = AdaptiveProfile { zones: vec![2], ..AdaptiveProfile::default() };
        for x in &mut p.points {
            edit(x);
        }
        p
    }

    fn set(id: &str, max: f32) -> impl Fn(&mut AdaptivePoint) + '_ {
        move |p: &mut AdaptivePoint| {
            if p.id == id {
                p.max = max;
            }
        }
    }

    fn hsv(h: f32, s: f32, v: f32) -> Rgb {
        crate::Color::hsv(h / 360.0, s, v).to_rgb()
    }

    #[test]
    fn defaults_change_nothing() {
        let k = AdaptiveProfile { zones: vec![2], ..AdaptiveProfile::default() }.compile();
        assert!(k.is_identity());
        let mut f = vec![Rgb::new(10, 200, 30), Rgb::WHITE, Rgb::new(255, 0, 0)];
        let before = f.clone();
        k.apply_frame(&mut f);
        assert_eq!(f, before);
    }

    #[test]
    fn only_the_chosen_zone_is_limited() {
        let k = profile(set("red", 0.5)).compile();
        let mut f = vec![Rgb::new(255, 0, 0); 3];
        k.apply_frame(&mut f);
        assert_eq!(f[0], Rgb::new(255, 0, 0));
        assert_eq!(f[1], Rgb::new(255, 0, 0));
        assert_eq!(f[2], Rgb::new(128, 0, 0));
    }

    #[test]
    fn intermediate_hues_are_interpolated() {
        // The example from the brief: green 60 %, cyan 80 % → 70 % halfway (150°).
        let k = profile(|p| {
            set("green", 0.6)(p);
            set("cyan", 0.8)(p);
        })
        .compile();
        let (_, l) = k.at(150.0, 1.0);
        assert!((l - 0.7).abs() < 0.01, "limit at 150° = {l}");
        let (_, l) = k.at(135.0, 1.0);
        assert!((l - 0.65).abs() < 0.01, "limit at 135° = {l}");
        let out = k.apply_rgb(hsv(150.0, 1.0, 1.0));
        let v = out.r.max(out.g).max(out.b);
        assert!((v as i32 - 178).abs() <= 1, "value {v}");
    }

    #[test]
    fn red_and_magenta_wrap_around_the_circle() {
        let k = profile(|p| {
            set("magenta", 0.4)(p);
            set("red", 0.8)(p);
        })
        .compile();
        // 330° is halfway between magenta (300°) and red (360° = 0°).
        let (_, l) = k.at(330.0, 1.0);
        assert!((l - 0.6).abs() < 0.01, "limit at 330° = {l}");
        // Continuous across 359.x → 0.
        let (_, a) = k.at(359.9, 1.0);
        let (_, b) = k.at(0.0, 1.0);
        assert!((a - b).abs() < 0.01, "{a} vs {b}");
    }

    #[test]
    fn neutral_and_pastel_colours_keep_their_own_limits() {
        let k = profile(|p| {
            set("white", 0.3)(p);
            set("red", 0.9)(p);
        })
        .compile();
        let (_, white) = k.at(0.0, 0.0);
        let (_, red) = k.at(0.0, 1.0);
        let (_, pink) = k.at(0.0, 0.5);
        assert!((white - 0.3).abs() < 0.01 && (red - 0.9).abs() < 0.01);
        assert!(pink > white && pink < red, "pastel between neutral and vivid: {pink}");
        // A pastel custom point overrides the blend at its saturation.
        let mut p = profile(|p| set("red", 0.9)(p));
        p.points.push(AdaptivePoint { id: "pink".into(), name: "Pink".into(), hue: 0.0, saturation: 0.4, max: 0.2, ..AdaptivePoint::default() });
        let (_, pink) = p.compile().at(0.0, 0.4);
        assert!((pink - 0.2).abs() < 0.02, "custom pastel point {pink}");
    }

    #[test]
    fn hue_and_saturation_are_preserved_and_brightness_never_rises() {
        let k = profile(|p| p.max = 0.45).compile();
        for h in (0..360).step_by(7) {
            for &s in &[0.0f32, 0.3, 0.6, 1.0] {
                for &v in &[0.2f32, 0.5, 1.0] {
                    let c = hsv(h as f32, s, v);
                    let o = k.apply_rgb(c);
                    assert!(o.r <= c.r && o.g <= c.g && o.b <= c.b, "{c:?} → {o:?}");
                    if c.r.max(c.g).max(c.b) > 120 {
                        let (h0, s0) = hue_sat(c);
                        let (h1, s1) = hue_sat(o);
                        let dh = ((h0 - h1 + 540.0).rem_euclid(360.0) - 180.0).abs();
                        assert!(s0 < 0.05 || dh < 3.0, "hue moved {h0} → {h1} for {c:?}");
                        assert!((s0 - s1).abs() < 0.04, "saturation moved {s0} → {s1}");
                    }
                }
            }
        }
        // Below the limit nothing changes.
        assert_eq!(k.apply_rgb(hsv(100.0, 1.0, 0.3)), hsv(100.0, 1.0, 0.3));
    }

    #[test]
    fn limits_are_continuous_so_animations_do_not_jump() {
        let k = profile(|p| {
            p.max = match p.id.as_str() {
                "red" => 0.2,
                "yellow" => 0.9,
                "blue" => 0.35,
                "white" => 0.5,
                _ => 0.7,
            }
        })
        .compile();
        let mut prev = k.at(0.0, 1.0).1;
        for i in 1..=3600 {
            let l = k.at(i as f32 / 10.0, 1.0).1;
            assert!((l - prev).abs() < 0.01, "jump at {}°: {prev} → {l}", i as f32 / 10.0);
            prev = l;
        }
        let mut prev = k.at(200.0, 0.0).1;
        for i in 1..=100 {
            let l = k.at(200.0, i as f32 / 100.0).1;
            assert!((l - prev).abs() < 0.03, "jump at saturation {}", i as f32 / 100.0);
            prev = l;
        }
    }

    #[test]
    fn channels_margin_and_sanitising() {
        let mut p = profile(|p| {
            if p.id == "white" {
                p.channels = [1.0, 0.8, 0.6];
            }
        });
        p.margin = 0.1;
        let k = p.compile();
        let o = k.apply_rgb(Rgb::WHITE);
        assert_eq!(o, Rgb::new(230, 184, 138), "channels then 10 % margin");
        // Garbage from disk is clamped and missing defaults return.
        let p = AdaptiveProfile { margin: 9.0, zones: vec![2, 2, 1], points: vec![AdaptivePoint { max: f32::NAN, hue: -30.0, ..AdaptivePoint::default() }], ..AdaptiveProfile::default() }
            .sanitized();
        assert_eq!(p.margin, MAX_MARGIN);
        assert_eq!(p.zones, vec![1, 2]);
        assert_eq!(p.points[0].max, 1.0);
        assert_eq!(p.points[0].hue, 330.0);
        assert_eq!(p.points.len(), 10);
    }

    #[test]
    fn state_applies_only_when_enabled_with_a_profile() {
        let prof = SidePanelProfile { id: "a".into(), ..SidePanelProfile::default() };
        let mut s = AdaptiveState { enabled: false, active: Some("a".into()), profiles: vec![prof], ..AdaptiveState::default() };
        assert!(s.applied().is_none());
        s.enabled = true;
        assert!(s.applied().is_some());
        s.active = Some("missing".into());
        assert!(s.applied().is_none());
    }

    // ---- zones (regressions: compensation must never reach zones the owner did not select) ----

    fn zone(slot: u16, red_max: f32) -> ZoneCalibration {
        let mut z = ZoneCalibration::new(slot);
        for p in &mut z.points {
            if p.id == "red" {
                p.max = red_max;
            }
        }
        z
    }

    #[test]
    fn a_new_profile_compensates_no_zone() {
        let k = SidePanelProfile::default().compile();
        assert!(k.is_identity());
        let mut f = vec![Rgb::new(255, 0, 0); 3];
        k.apply_frame(&mut f);
        assert_eq!(f, vec![Rgb::new(255, 0, 0); 3]);
    }

    #[test]
    fn only_selected_zones_are_compensated_each_with_its_own_settings() {
        let p = SidePanelProfile { zones: vec![zone(2, 0.5), zone(0, 0.25)], ..SidePanelProfile::default() }.sanitized();
        let k = p.compile();
        let mut f = vec![Rgb::new(255, 0, 0); 3];
        k.apply_frame(&mut f);
        assert_eq!(f[0], Rgb::new(64, 0, 0), "zone 0: its own 25 % limit");
        assert_eq!(f[1], Rgb::new(255, 0, 0), "zone 1 not selected: unchanged");
        assert_eq!(f[2], Rgb::new(128, 0, 0), "zone 2: its own 50 % limit");
        assert_eq!(k.slots().collect::<Vec<_>>(), vec![0, 2]);
    }

    #[test]
    fn a_disabled_zone_passes_unchanged() {
        let mut z = zone(2, 0.5);
        z.enabled = false;
        let k = SidePanelProfile { zones: vec![z], ..SidePanelProfile::default() }.compile();
        assert!(k.is_identity() && !k.covers(2));
    }

    #[test]
    fn unaffected_zones_keep_every_colour_and_brightness() {
        let k = SidePanelProfile { zones: vec![ZoneCalibration { margin: 0.3, ..zone(2, 0.1) }], ..SidePanelProfile::default() }.compile();
        for h in (0..360).step_by(15) {
            for &v in &[0.1f32, 0.5, 1.0] {
                let c = hsv(h as f32, 1.0, v);
                let mut f = vec![c, c, c];
                k.apply_frame(&mut f);
                assert_eq!((f[0], f[1]), (c, c), "{c:?}");
                assert!(f[2].r <= c.r && f[2].g <= c.g && f[2].b <= c.b);
            }
        }
    }

    #[test]
    fn switching_side_panel_profiles_changes_only_their_own_zones() {
        let a = SidePanelProfile { id: "a".into(), zones: vec![zone(2, 0.5)], ..SidePanelProfile::default() };
        let b = SidePanelProfile { id: "b".into(), zones: vec![zone(1, 0.2)], ..SidePanelProfile::default() };
        let mut s = AdaptiveState { enabled: true, active: Some("a".into()), profiles: vec![a, b], ..AdaptiveState::default() };
        let ka = s.applied().unwrap().compile();
        s.active = Some("b".into());
        let kb = s.applied().unwrap().compile();
        assert!(ka.covers(2) && !ka.covers(1));
        assert!(kb.covers(1) && !kb.covers(2), "panel b's settings do not reach zone 2");
    }

    #[test]
    fn legacy_state_migrates_without_losing_data_and_applies_nowhere() {
        let mut old = profile(set("red", 0.4));
        old.id = "p1".into();
        old.name = "Third panel".into();
        old.zones = vec![0, 1, 2];
        old.margin = 0.1;
        let legacy = LegacyAdaptiveState { enabled: true, active: Some("p1".into()), profiles: vec![old.clone()] };
        let s = legacy.migrate();
        assert_eq!(s.version, STATE_VERSION);
        assert!(s.enabled && s.active.as_deref() == Some("p1"));
        let p = &s.profiles[0];
        assert_eq!((p.id.as_str(), p.name.as_str()), ("p1", "Third panel"));
        assert!(p.zones.is_empty(), "no zone until the owner assigns one");
        let pend = p.pending.as_ref().unwrap();
        assert_eq!(pend.former_zones, vec![0, 1, 2]);
        assert_eq!(pend.margin, 0.1);
        assert_eq!(pend.points.iter().find(|x| x.id == "red").unwrap().max, 0.4);
        assert!(s.applied().unwrap().compile().is_identity(), "nothing applied after migration");
    }

    #[test]
    fn zone_slots_are_unique_and_names_are_cleaned() {
        let s = AdaptiveState {
            profiles: vec![SidePanelProfile { zones: vec![zone(2, 0.5), zone(2, 0.9)], ..SidePanelProfile::default() }],
            zone_names: [(2u16, "  Side\u{7}panel  ".to_string()), (1, "   ".to_string())].into_iter().collect(),
            ..AdaptiveState::default()
        }
        .sanitized();
        assert_eq!(s.profiles[0].zones.len(), 1);
        assert_eq!(s.profiles[0].zones[0].points.iter().find(|p| p.id == "red").unwrap().max, 0.5, "first kept");
        assert_eq!(s.zone_names.get(&2).map(String::as_str), Some("Sidepanel"));
        assert!(!s.zone_names.contains_key(&1));
    }
}
