//! Keyboard colour calibration: the last colour stage before a device's hardware encoding.
//!
//! Pipeline: effect → compositing → master brightness → **calibration** → hardware encoding.
//!
//! The model is deliberately small, so it stays stable and cheap (well under a microsecond per LED):
//!
//! 1. **Hue-anchored adjustments.** Nine anchors around the hue circle (the primaries and six
//!    secondaries) each carry a hue shift, a saturation factor and an intensity factor. A colour's
//!    adjustment is interpolated linearly between the two anchors around its hue, so neighbouring
//!    hues blend smoothly and there are no seams. Intensity changes fade out towards neutral
//!    colours, so greys and white are left to the white balance.
//! 2. **Tone curve.** Five measured levels (10, 25, 50, 75, 100 %) define a monotone cubic
//!    (Fritsch–Carlson) curve through (0, 0). Monotone interpolation cannot overshoot, so gradients
//!    never reverse or band beyond the keyboard's 8-bit steps.
//! 3. **White balance.** A diagonal RGB matrix: red, green and blue levels, a colour temperature
//!    and tint (normalised so they never exceed full scale), and an overall intensity.
//!
//! Every factor is at most 1 after the final stage, so calibration only removes excess, it never
//! asks the LEDs for more than they have; out-of-range colours are scaled, not clipped per channel,
//! so their hue is kept. A colour that was lit is never turned black.
//!
//! The default calibration is the identity and is skipped entirely.

use ps_core::Rgb;
use serde::{Deserialize, Serialize};

use crate::color::Color;

/// Input levels of the tone curve's measured points.
pub const TONE_LEVELS: [f32; 5] = [0.10, 0.25, 0.50, 0.75, 1.00];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WhiteBalance {
    /// Channel levels 0.2..=1.
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    /// -1 (warmer) ..= 1 (cooler).
    pub temperature: f32,
    /// -1 (greener) ..= 1 (more magenta).
    pub tint: f32,
    /// Overall level 0.2..=1.
    pub intensity: f32,
}

impl Default for WhiteBalance {
    fn default() -> Self {
        Self { red: 1.0, green: 1.0, blue: 1.0, temperature: 0.0, tint: 0.0, intensity: 1.0 }
    }
}

/// Correction for the colours around one hue anchor.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HueAdjust {
    /// Hue shift in degrees, -30..=30.
    pub hue: f32,
    /// Saturation factor 0.5..=1.5.
    pub saturation: f32,
    /// Intensity factor 0.5..=1.5.
    pub intensity: f32,
}

impl Default for HueAdjust {
    fn default() -> Self {
        Self { hue: 0.0, saturation: 1.0, intensity: 1.0 }
    }
}

impl HueAdjust {
    fn is_identity(&self) -> bool {
        self.hue == 0.0 && self.saturation == 1.0 && self.intensity == 1.0
    }
}

/// The nine hue anchors (primaries first, then the secondaries of the wizard).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HueAnchors {
    pub red: HueAdjust,
    pub orange: HueAdjust,
    pub yellow: HueAdjust,
    pub green: HueAdjust,
    pub cyan: HueAdjust,
    pub blue: HueAdjust,
    pub purple: HueAdjust,
    pub magenta: HueAdjust,
    pub pink: HueAdjust,
}

impl HueAnchors {
    /// (hue in degrees, adjustment), sorted by hue.
    fn table(&self) -> [(f32, HueAdjust); 9] {
        [
            (0.0, self.red),
            (30.0, self.orange),
            (60.0, self.yellow),
            (120.0, self.green),
            (180.0, self.cyan),
            (240.0, self.blue),
            (270.0, self.purple),
            (300.0, self.magenta),
            (330.0, self.pink),
        ]
    }

    fn each_mut(&mut self) -> [&mut HueAdjust; 9] {
        [&mut self.red, &mut self.orange, &mut self.yellow, &mut self.green, &mut self.cyan, &mut self.blue, &mut self.purple, &mut self.magenta, &mut self.pink]
    }
}

/// A keyboard colour calibration (one preset).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Calibration {
    pub white: WhiteBalance,
    pub colors: HueAnchors,
    /// Keyboard output level for each of [`TONE_LEVELS`].
    pub tone: [f32; 5],
}

impl Default for Calibration {
    fn default() -> Self {
        Self { white: WhiteBalance::default(), colors: HueAnchors::default(), tone: TONE_LEVELS }
    }
}

fn finite(v: f32, default: f32) -> f32 {
    if v.is_finite() { v } else { default }
}

impl Calibration {
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }

    /// Clamps every value into its documented range and makes the tone curve strictly increasing.
    /// Applied to anything loaded from disk or received from the UI.
    pub fn sanitized(mut self) -> Self {
        let w = &mut self.white;
        w.red = finite(w.red, 1.0).clamp(0.2, 1.0);
        w.green = finite(w.green, 1.0).clamp(0.2, 1.0);
        w.blue = finite(w.blue, 1.0).clamp(0.2, 1.0);
        w.temperature = finite(w.temperature, 0.0).clamp(-1.0, 1.0);
        w.tint = finite(w.tint, 0.0).clamp(-1.0, 1.0);
        w.intensity = finite(w.intensity, 1.0).clamp(0.2, 1.0);
        for a in self.colors.each_mut() {
            a.hue = finite(a.hue, 0.0).clamp(-30.0, 30.0);
            a.saturation = finite(a.saturation, 1.0).clamp(0.5, 1.5);
            a.intensity = finite(a.intensity, 1.0).clamp(0.5, 1.5);
        }
        // Strictly increasing from a small positive floor, so no input level maps to black and
        // the curve can be inverted visually without plateaus.
        let mut prev = 0.0f32;
        for (i, t) in self.tone.iter_mut().enumerate() {
            let v = finite(*t, TONE_LEVELS[i]).clamp(0.004, 1.0);
            let v = v.max(prev + 0.002).min(1.0);
            *t = v;
            prev = v;
        }
        self
    }

    /// Precomputes the correction.
    pub fn compile(&self) -> Corrector {
        Corrector::new(&self.sanitized())
    }
}

/// White-balance gains for a calibration, each in (0, 1].
fn gains(w: &WhiteBalance) -> [f32; 3] {
    // Temperature: warmer raises red against blue, cooler the reverse. Tint: magenta lowers
    // green, green lowers red and blue. The multipliers are normalised so the largest is 1.
    let t = w.temperature;
    let m = w.tint;
    let mut k = [1.0 - 0.30 * t, 1.0, 1.0 + 0.30 * t];
    if m >= 0.0 {
        k[1] *= 1.0 - 0.25 * m;
    } else {
        k[0] *= 1.0 + 0.25 * m;
        k[2] *= 1.0 + 0.25 * m;
    }
    let max = k.iter().cloned().fold(f32::MIN, f32::max).max(1e-6);
    let ch = [w.red, w.green, w.blue];
    [0, 1, 2].map(|i| (ch[i] * k[i] / max * w.intensity).clamp(0.02, 1.0))
}

const TONE_LUT: usize = 1024;

/// A compiled calibration. Cheap to apply; build once per change.
#[derive(Debug, Clone)]
pub struct Corrector {
    identity: bool,
    hue: Option<[(f32, HueAdjust); 9]>,
    tone: Option<Box<[f32; TONE_LUT + 1]>>,
    gains: [f32; 3],
}

impl Default for Corrector {
    fn default() -> Self {
        Calibration::default().compile()
    }
}

impl Corrector {
    fn new(c: &Calibration) -> Self {
        let identity = c.is_identity();
        let hue = c.colors.table().iter().any(|(_, a)| !a.is_identity()).then(|| c.colors.table());
        let tone = (c.tone != TONE_LEVELS).then(|| {
            let curve = MonotoneCurve::new(&c.tone);
            let mut lut = Box::new([0.0f32; TONE_LUT + 1]);
            for (i, v) in lut.iter_mut().enumerate() {
                *v = curve.eval(i as f32 / TONE_LUT as f32);
            }
            lut
        });
        Self { identity, hue, tone, gains: gains(&c.white) }
    }

    pub fn is_identity(&self) -> bool {
        self.identity
    }

    /// Corrects one colour (0..1 floats).
    pub fn apply(&self, c: Color) -> Color {
        if self.identity {
            return c;
        }
        let c = c.clamp();
        if c.r <= 0.0 && c.g <= 0.0 && c.b <= 0.0 {
            return Color::BLACK;
        }
        let mut c = match &self.hue {
            Some(table) => hue_adjust(table, c),
            None => c,
        };
        if let Some(lut) = &self.tone {
            c = Color::new(lookup(lut, c.r), lookup(lut, c.g), lookup(lut, c.b));
        }
        let c = Color::new(c.r * self.gains[0], c.g * self.gains[1], c.b * self.gains[2]);
        // Keep the hue if anything is still out of range.
        let max = c.r.max(c.g).max(c.b);
        if max > 1.0 { c.scale(1.0 / max) } else { c.clamp() }
    }

    /// Corrects one 8-bit colour. A lit input never comes out black.
    pub fn apply_rgb(&self, rgb: Rgb) -> Rgb {
        if self.identity || rgb == Rgb::BLACK {
            return rgb;
        }
        let c = self.apply(rgb.into());
        let mut out = c.to_rgb();
        if out == Rgb::BLACK {
            // The smallest step of the channel the correction leaves strongest.
            if c.r >= c.g && c.r >= c.b {
                out.r = 1;
            } else if c.g >= c.b {
                out.g = 1;
            } else {
                out.b = 1;
            }
        }
        out
    }

    /// Corrects a whole frame in place.
    pub fn apply_frame(&self, frame: &mut [Rgb]) {
        if self.identity {
            return;
        }
        for c in frame.iter_mut() {
            *c = self.apply_rgb(*c);
        }
    }
}

fn lookup(lut: &[f32; TONE_LUT + 1], v: f32) -> f32 {
    let x = v.clamp(0.0, 1.0) * TONE_LUT as f32;
    let i = (x as usize).min(TONE_LUT - 1);
    let f = x - i as f32;
    lut[i] + (lut[i + 1] - lut[i]) * f
}

/// HSV with hue in degrees.
fn to_hsv(c: Color) -> (f32, f32, f32) {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let d = max - min;
    let s = if max > 0.0 { d / max } else { 0.0 };
    let h = if d <= 0.0 {
        0.0
    } else if max == c.r {
        60.0 * ((c.g - c.b) / d).rem_euclid(6.0)
    } else if max == c.g {
        60.0 * ((c.b - c.r) / d + 2.0)
    } else {
        60.0 * ((c.r - c.g) / d + 4.0)
    };
    (h, s, max)
}

fn hue_adjust(table: &[(f32, HueAdjust); 9], c: Color) -> Color {
    let (h, s, v) = to_hsv(c);
    if s <= 0.0 {
        return c;
    }
    // The two anchors around h (the last segment wraps from 330° to 360°).
    let n = table.len();
    let mut i = n - 1;
    for k in 0..n {
        let next = if k + 1 < n { table[k + 1].0 } else { 360.0 };
        if h >= table[k].0 && h < next {
            i = k;
            break;
        }
    }
    let (h0, a) = table[i];
    let (h1, b) = if i + 1 < n { table[i + 1] } else { (360.0, table[0].1) };
    let f = ((h - h0) / (h1 - h0)).clamp(0.0, 1.0);
    let mix = |x: f32, y: f32| x + (y - x) * f;
    let dh = mix(a.hue, b.hue);
    let ks = mix(a.saturation, b.saturation);
    let kv = mix(a.intensity, b.intensity);
    let s2 = (s * ks).clamp(0.0, 1.0);
    // Intensity corrections apply to colour, not to grey: weight by saturation.
    let v2 = (v * (1.0 + (kv - 1.0) * s)).clamp(0.0, 1.0);
    Color::hsv((h + dh) / 360.0, s2, v2)
}

/// Monotone cubic Hermite interpolation (Fritsch–Carlson) through (0,0) and the measured levels.
struct MonotoneCurve {
    x: [f32; 6],
    y: [f32; 6],
    m: [f32; 6],
}

impl MonotoneCurve {
    fn new(tone: &[f32; 5]) -> Self {
        let mut x = [0.0f32; 6];
        let mut y = [0.0f32; 6];
        x[1..].copy_from_slice(&TONE_LEVELS);
        y[1..].copy_from_slice(tone);
        let mut d = [0.0f32; 5];
        for k in 0..5 {
            d[k] = (y[k + 1] - y[k]) / (x[k + 1] - x[k]);
        }
        let mut m = [0.0f32; 6];
        m[0] = d[0];
        m[5] = d[4];
        for k in 1..5 {
            m[k] = if d[k - 1] * d[k] <= 0.0 { 0.0 } else { (d[k - 1] + d[k]) / 2.0 };
        }
        for k in 0..5 {
            if d[k] == 0.0 {
                m[k] = 0.0;
                m[k + 1] = 0.0;
                continue;
            }
            let a = m[k] / d[k];
            let b = m[k + 1] / d[k];
            let s = a * a + b * b;
            if s > 9.0 {
                let t = 3.0 / s.sqrt();
                m[k] = t * a * d[k];
                m[k + 1] = t * b * d[k];
            }
        }
        Self { x, y, m }
    }

    fn eval(&self, v: f32) -> f32 {
        let v = v.clamp(0.0, 1.0);
        let mut k = 0;
        while k < 4 && v > self.x[k + 1] {
            k += 1;
        }
        let h = self.x[k + 1] - self.x[k];
        let t = (v - self.x[k]) / h;
        let (t2, t3) = (t * t, t * t * t);
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;
        (h00 * self.y[k] + h10 * h * self.m[k] + h01 * self.y[k + 1] + h11 * h * self.m[k + 1]).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_rgb(step: usize) -> impl Iterator<Item = Rgb> {
        (0..=255usize).step_by(step).flat_map(move |r| (0..=255usize).step_by(step).flat_map(move |g| (0..=255usize).step_by(step).map(move |b| Rgb::new(r as u8, g as u8, b as u8))))
    }

    fn strong() -> Calibration {
        let mut c = Calibration {
            white: WhiteBalance { red: 0.8, green: 0.7, blue: 0.2, temperature: -1.0, tint: 1.0, intensity: 0.2 },
            ..Default::default()
        };
        c.colors.red = HueAdjust { hue: 30.0, saturation: 1.5, intensity: 0.5 };
        c.colors.cyan = HueAdjust { hue: -30.0, saturation: 0.5, intensity: 1.5 };
        c.tone = [0.004, 0.006, 0.2, 0.5, 1.0];
        c
    }

    #[test]
    fn default_is_identity_and_exact() {
        let k = Calibration::default().compile();
        assert!(k.is_identity());
        for c in every_rgb(5) {
            assert_eq!(k.apply_rgb(c), c);
        }
    }

    #[test]
    fn lit_colours_never_turn_black_and_black_stays_black() {
        let k = strong().compile();
        assert_eq!(k.apply_rgb(Rgb::BLACK), Rgb::BLACK);
        for c in every_rgb(3).filter(|c| *c != Rgb::BLACK) {
            assert_ne!(k.apply_rgb(c), Rgb::BLACK, "{c:?}");
        }
    }

    #[test]
    fn values_stay_finite_and_in_range_for_hostile_input() {
        let mut c = strong();
        c.white.red = f32::NAN;
        c.tone = [f32::INFINITY, -3.0, 0.2, 0.1, 9.0];
        c.colors.blue.hue = 1e9;
        let s = c.sanitized();
        assert!(s.white.red == 1.0 && s.colors.blue.hue == 30.0);
        assert!(s.tone.windows(2).all(|w| w[1] > w[0]), "{:?}", s.tone);
        let k = c.compile();
        for v in every_rgb(17) {
            let o = k.apply(v.into());
            assert!(o.r.is_finite() && (0.0..=1.0).contains(&o.r) && (0.0..=1.0).contains(&o.g) && (0.0..=1.0).contains(&o.b));
        }
    }

    #[test]
    fn white_balance_changes_white_and_keeps_order() {
        let mut c = Calibration::default();
        c.white.blue = 0.6;
        let k = c.compile();
        let w = k.apply_rgb(Rgb::WHITE);
        assert_eq!((w.r, w.g), (255, 255));
        assert_eq!(w.b, 153);
        c.white.temperature = -1.0; // warmer: blue drops further, red stays at full scale
        let w2 = c.compile().apply_rgb(Rgb::WHITE);
        assert_eq!(w2.r, 255);
        assert!(w2.b < w.b);
    }

    #[test]
    fn hue_anchors_do_not_touch_greys() {
        let mut c = Calibration::default();
        for a in c.colors.each_mut() {
            *a = HueAdjust { hue: 20.0, saturation: 1.4, intensity: 0.6 };
        }
        let k = c.compile();
        for v in [0u8, 1, 40, 128, 200, 255] {
            let g = Rgb::new(v, v, v);
            assert_eq!(k.apply_rgb(g), g);
        }
    }

    #[test]
    fn red_hue_shift_moves_red_towards_orange_only_near_red() {
        let mut c = Calibration::default();
        c.colors.red.hue = 20.0;
        let k = c.compile();
        let r = k.apply_rgb(Rgb::new(255, 0, 0));
        assert!(r.g > 60 && r.b == 0, "{r:?}");
        assert_eq!(k.apply_rgb(Rgb::new(0, 0, 255)), Rgb::new(0, 0, 255), "blue is far from the red anchor");
    }

    #[test]
    fn tone_curve_is_monotone_and_smooth() {
        let c = Calibration { tone: [0.02, 0.08, 0.3, 0.62, 1.0], ..Default::default() };
        let k = c.compile();
        let mut prev = 0u8;
        for v in 0..=255u8 {
            let o = k.apply_rgb(Rgb::new(v, v, v)).r;
            assert!(o >= prev, "level {v} went down");
            assert!(o - prev <= 4, "jump at {v}: {prev} -> {o}");
            prev = o;
        }
        assert_eq!(prev, 255);
    }

    #[test]
    fn hue_sweep_has_no_jumps() {
        let mut c = Calibration::default();
        c.colors.red = HueAdjust { hue: 15.0, saturation: 1.2, intensity: 0.8 };
        c.colors.green = HueAdjust { hue: -10.0, saturation: 0.9, intensity: 1.2 };
        c.colors.pink = HueAdjust { hue: 10.0, saturation: 1.1, intensity: 0.9 };
        let k = c.compile();
        let mut prev = k.apply(Color::hsv(0.0, 1.0, 1.0));
        for i in 1..=3600 {
            let o = k.apply(Color::hsv(i as f32 / 3600.0, 1.0, 1.0));
            let d = (o.r - prev.r).abs().max((o.g - prev.g).abs()).max((o.b - prev.b).abs());
            assert!(d < 0.03, "jump {d} at {i}");
            prev = o;
        }
    }

    #[test]
    fn json_with_missing_fields_loads_defaults() {
        let c: Calibration = serde_json::from_str(r#"{"white":{"blue":0.5}}"#).unwrap();
        assert_eq!(c.white.blue, 0.5);
        assert_eq!(c.white.red, 1.0);
        assert_eq!(c.tone, TONE_LEVELS);
        let back: Calibration = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
    }
}
