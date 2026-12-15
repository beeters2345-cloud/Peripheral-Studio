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

use ps_core::Rgb;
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

/// A calibration for one physical part (a side plate), applied to some LED slots of a device.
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

/// A device model's adaptive profiles and which one is applied.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveState {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub profiles: Vec<AdaptiveProfile>,
}

impl AdaptiveState {
    /// The profile to apply, if compensation is on and a profile is chosen.
    pub fn applied(&self) -> Option<AdaptiveProfile> {
        if !self.enabled {
            return None;
        }
        let id = self.active.as_deref()?;
        self.profiles.iter().find(|p| p.id == id).map(|p| p.clone().sanitized())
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

/// The compiled lookup table for one profile.
#[derive(Debug, Clone)]
pub struct Compensator {
    /// `zone[slot]`: whether the slot is limited.
    zone: Vec<bool>,
    lut: Vec<Entry>,
    margin: f32,
    identity: bool,
}

impl Default for Compensator {
    fn default() -> Self {
        Self { zone: Vec::new(), lut: Vec::new(), margin: 0.0, identity: true }
    }
}

impl Compensator {
    fn new(profile: &AdaptiveProfile) -> Self {
        let p = profile.clone().sanitized();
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
        let max_slot = p.zones.iter().copied().max().map(|m| m as usize + 1).unwrap_or(0);
        let mut zone = vec![false; max_slot];
        for z in &p.zones {
            zone[*z as usize] = true;
        }
        let identity = p.zones.is_empty() || (p.margin == 0.0 && lut.iter().all(|e| e.iter().all(|v| *v >= 1.0)));
        Self { zone, lut, margin: p.margin, identity }
    }

    /// Whether this compensator changes nothing.
    pub fn is_identity(&self) -> bool {
        self.identity
    }

    /// Whether `slot` is limited.
    pub fn covers(&self, slot: usize) -> bool {
        self.zone.get(slot).copied().unwrap_or(false)
    }

    /// The interpolated limit (margin applied) and channel levels at a hue (degrees) and
    /// saturation (0..1), read bilinearly from the table.
    pub fn at(&self, hue: f32, sat: f32) -> ([f32; 3], f32) {
        if self.lut.is_empty() {
            return ([1.0; 3], 1.0);
        }
        let h = if hue.is_finite() { hue.rem_euclid(360.0) } else { 0.0 };
        let s = unit(sat, 0.0) * (SAT_ROWS - 1) as f32;
        let (h0, s0) = (h.floor() as usize % HUE_BINS, (s.floor() as usize).min(SAT_ROWS - 1));
        let (h1, s1) = ((h0 + 1) % HUE_BINS, (s0 + 1).min(SAT_ROWS - 1));
        let (th, ts) = (h - h.floor(), s - s.floor());
        let get = |hh: usize, ss: usize| self.lut[ss * HUE_BINS + hh];
        let e = lerp4(lerp4(get(h0, s0), get(h1, s0), th), lerp4(get(h0, s1), get(h1, s1), th), ts);
        ([e[1], e[2], e[3]], e[0] * (1.0 - self.margin))
    }

    /// The compensated colour (the zone check is up to the caller).
    pub fn apply_rgb(&self, c: Rgb) -> Rgb {
        let v = c.r.max(c.g).max(c.b);
        if v == 0 || self.lut.is_empty() {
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

    /// Compensates the limited slots of a frame (`frame[slot]`).
    pub fn apply_frame(&self, frame: &mut [Rgb]) {
        if self.identity {
            return;
        }
        for (i, px) in frame.iter_mut().enumerate() {
            if self.covers(i) {
                *px = self.apply_rgb(*px);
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
        let prof = AdaptiveProfile { id: "a".into(), ..AdaptiveProfile::default() };
        let mut s = AdaptiveState { enabled: false, active: Some("a".into()), profiles: vec![prof] };
        assert!(s.applied().is_none());
        s.enabled = true;
        assert!(s.applied().is_some());
        s.active = Some("missing".into());
        assert!(s.applied().is_none());
    }
}
