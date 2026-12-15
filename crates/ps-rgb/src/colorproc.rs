//! Perceptual colour processing for screen-driven lighting (Ambient Awareness).
//!
//! Colours are handled in OKLab (Björn Ottosson, 2020; public domain / MIT reference code), a
//! perceptual space where lightness (`L`) and chroma (`a`, `b`) are independent. That lets
//! saturation and vibrance change only chroma, so:
//! - neutral greys and whites have zero chroma and stay neutral at any setting;
//! - pure black has `L = 0` and stays exactly black (unless the user turns *Preserve pure black*
//!   off and sets a minimum brightness);
//! - out-of-range results are brought back by reducing chroma at constant lightness and hue
//!   (gamut mapping), not by clipping channels, so bright saturated colours keep their hue
//!   instead of turning white or shifting towards yellow and cyan.
//!
//! Cost: a few `powf`/`cbrt` per colour. Ambient runs this once per LED per rendered frame
//! (about 100 colours, ≤ 60 times per second), which is negligible.

use crate::color::Color;

/// An OKLab colour. `l` is 0 (black) to 1 (white).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

impl Lab {
    pub const BLACK: Lab = Lab { l: 0.0, a: 0.0, b: 0.0 };

    pub fn chroma(self) -> f32 {
        (self.a * self.a + self.b * self.b).sqrt()
    }

    /// Same lightness and hue, chroma multiplied by `k`.
    pub fn with_chroma_scaled(self, k: f32) -> Lab {
        Lab { l: self.l, a: self.a * k, b: self.b * k }
    }
}

fn to_linear(v: f32) -> f32 {
    let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
    if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn to_gamma(v: f32) -> f32 {
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// Gamma-encoded sRGB → OKLab.
pub fn to_oklab(c: Color) -> Lab {
    let (r, g, b) = (to_linear(c.r), to_linear(c.g), to_linear(c.b));
    if r <= 0.0 && g <= 0.0 && b <= 0.0 {
        return Lab::BLACK;
    }
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    Lab {
        l: 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        a: 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        b: 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    }
}

/// OKLab → linear sRGB, unclamped (may be out of range).
fn to_linear_rgb(c: Lab) -> [f32; 3] {
    let l = c.l + 0.396_337_78 * c.a + 0.215_803_76 * c.b;
    let m = c.l - 0.105_561_346 * c.a - 0.063_854_17 * c.b;
    let s = c.l - 0.089_484_18 * c.a - 1.291_485_5 * c.b;
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
}

fn in_gamut(rgb: [f32; 3]) -> bool {
    rgb.iter().all(|v| (-1e-4..=1.0 + 1e-4).contains(v))
}

/// OKLab → gamma-encoded sRGB. Out-of-gamut colours lose chroma (binary search) at constant
/// lightness and hue; lightness itself is clamped to 0..1 first.
pub fn from_oklab(c: Lab) -> Color {
    if !(c.l.is_finite() && c.a.is_finite() && c.b.is_finite()) || c.l <= 0.0 {
        return Color::BLACK;
    }
    let c = Lab { l: c.l.min(1.0), ..c };
    let mut rgb = to_linear_rgb(c);
    if !in_gamut(rgb) {
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..14 {
            let mid = 0.5 * (lo + hi);
            if in_gamut(to_linear_rgb(c.with_chroma_scaled(mid))) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        rgb = to_linear_rgb(c.with_chroma_scaled(lo));
    }
    Color::new(to_gamma(rgb[0].clamp(0.0, 1.0)), to_gamma(rgb[1].clamp(0.0, 1.0)), to_gamma(rgb[2].clamp(0.0, 1.0)))
}

/// Width (OKLab lightness) of the ramp above the black point.
const BLACK_KNEE: f32 = 0.06;

/// The tone and colour controls of an Ambient layer, already clamped to their ranges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    /// Chroma factor, 0 (greyscale) ..= 3. 1 = as sampled.
    pub saturation: f32,
    /// 0..=1: extra chroma for weak colours, little for colours that are already vivid.
    pub vibrance: f32,
    /// 0.5..=2: S-curve around mid lightness that keeps black and white fixed.
    pub contrast: f32,
    /// 0.4..=2.5: lightness exponent (above 1 = darker mid tones).
    pub gamma: f32,
    /// 0.5..=2: lightness gain before highlight protection ("exposure").
    pub intensity: f32,
    /// Black point, OKLab lightness 0..=0.4: anything at or below is off; colours clearly above
    /// it are unchanged.
    pub black: f32,
    /// White point, OKLab lightness 0.5..=1: anything at or above is full brightness.
    pub white: f32,
    /// 0..=1: soft roll-off of the brightest tones instead of a hard clip.
    pub highlight: f32,
    /// 0..=1: lifts dark (but not black) tones so they stay visible.
    pub shadow: f32,
    /// Output lightness range for lit colours: 0..=0.5 and 0..=1.
    pub min: f32,
    pub max: f32,
    /// Keep black exactly black whatever the minimum brightness.
    pub preserve_black: bool,
}

impl Default for Tone {
    fn default() -> Self {
        Self { saturation: 1.0, vibrance: 0.0, contrast: 1.0, gamma: 1.0, intensity: 1.0, black: 0.0, white: 1.0, highlight: 0.0, shadow: 0.0, min: 0.0, max: 1.0, preserve_black: true }
    }
}

fn finite(v: f32, lo: f32, hi: f32, default: f32) -> f32 {
    if v.is_finite() { v.clamp(lo, hi) } else { default }
}

impl Tone {
    /// Clamps every control to its range (hostile or old values never produce NaN).
    pub fn sanitized(self) -> Tone {
        let black = finite(self.black, 0.0, 0.4, 0.0);
        Tone {
            saturation: finite(self.saturation, 0.0, 3.0, 1.0),
            vibrance: finite(self.vibrance, 0.0, 1.0, 0.0),
            contrast: finite(self.contrast, 0.5, 2.0, 1.0),
            gamma: finite(self.gamma, 0.4, 2.5, 1.0),
            intensity: finite(self.intensity, 0.5, 2.0, 1.0),
            black,
            white: finite(self.white, 0.5, 1.0, 1.0).max(black + 0.05),
            highlight: finite(self.highlight, 0.0, 1.0, 0.0),
            shadow: finite(self.shadow, 0.0, 1.0, 0.0),
            min: finite(self.min, 0.0, 0.5, 0.0),
            max: finite(self.max, 0.0, 1.0, 1.0),
            preserve_black: self.preserve_black,
        }
    }

    /// Lightness after levels, intensity, gamma, contrast, shadow and highlight handling.
    /// `0` stays `0` at every setting.
    pub fn lightness(&self, l: f32) -> f32 {
        // Black point: a gate, not a levels remap, so colours above it keep their lightness.
        // Below `black` everything is off; just above, a short ramp avoids a hard edge.
        if l <= self.black {
            return 0.0;
        }
        let g = ((l - self.black) / BLACK_KNEE).clamp(0.0, 1.0);
        let gate = g * g * (3.0 - 2.0 * g);
        // White point: lightness at or above `white` is full brightness.
        let mut v = (l * gate / self.white).clamp(0.0, 4.0);
        if v <= 0.0 {
            return 0.0;
        }
        v *= self.intensity;
        // Highlight protection: soft knee above `knee`; without it, a hard clip at 1.
        let knee = 1.0 - 0.4 * self.highlight;
        if v > knee {
            v = if knee >= 1.0 { 1.0 } else { knee + (1.0 - knee) * ((v - knee) / (1.0 - knee)).tanh() };
        }
        v = v.clamp(0.0, 1.0).powf(self.gamma);
        if (self.contrast - 1.0).abs() > 1e-3 && v < 1.0 {
            let (p, q) = (v.powf(self.contrast), (1.0 - v).powf(self.contrast));
            v = p / (p + q);
        }
        v += self.shadow * 0.35 * v * (1.0 - v).powi(3);
        v.clamp(0.0, 1.0)
    }

    /// Applies every control to one colour.
    pub fn apply(&self, c: Lab) -> Color {
        let lit = c.l > 1e-4;
        let l = if lit { self.lightness(c.l) } else { 0.0 };
        if l <= 0.0 {
            // Black stays black unless the user asked for a floor even on black.
            return if self.preserve_black || self.min <= 0.0 { Color::BLACK } else { from_oklab(Lab { l: self.min, a: 0.0, b: 0.0 }) };
        }
        let out_l = self.min + (self.max - self.min) * l;
        // Relative chroma (chroma per lightness) is kept through the lightness change.
        let rel = if c.l > 1e-4 { c.chroma() / c.l } else { 0.0 };
        let mut k = self.saturation;
        if self.vibrance > 0.0 {
            // Weak colours (low relative chroma) gain most; vivid ones barely change.
            let q = (rel / 0.35).clamp(0.0, 1.0);
            k *= 1.0 + self.vibrance * (1.0 - q) * (1.0 - q) * 1.5;
        }
        let scale = if c.chroma() > 1e-6 { rel * out_l * k / c.chroma() } else { 0.0 };
        from_oklab(Lab { l: out_l, a: c.a * scale, b: c.b * scale })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Color, b: Color, eps: f32) -> bool {
        (a.r - b.r).abs() < eps && (a.g - b.g).abs() < eps && (a.b - b.b).abs() < eps
    }

    #[test]
    fn oklab_round_trips() {
        for c in [Color::new(1.0, 0.0, 0.0), Color::new(0.2, 0.7, 0.3), Color::new(1.0, 1.0, 1.0), Color::new(0.5, 0.5, 0.5), Color::new(0.0, 0.0, 1.0)] {
            assert!(close(from_oklab(to_oklab(c)), c, 2e-3), "{c:?}");
        }
        let w = to_oklab(Color::new(1.0, 1.0, 1.0));
        assert!((w.l - 1.0).abs() < 1e-3 && w.chroma() < 1e-3, "{w:?}");
    }

    #[test]
    fn black_stays_black_at_every_setting() {
        let extremes = [0.0f32, 0.5, 1.0, 3.0];
        for &s in &extremes {
            for &v in &[0.0f32, 1.0] {
                let t = Tone { saturation: s, vibrance: v, contrast: 2.0, gamma: 0.4, intensity: 2.0, shadow: 1.0, highlight: 1.0, min: 0.5, ..Default::default() }.sanitized();
                assert_eq!(t.apply(to_oklab(Color::BLACK)), Color::BLACK);
            }
        }
    }

    #[test]
    fn minimum_brightness_lifts_black_only_when_asked() {
        let t = Tone { min: 0.3, preserve_black: true, ..Default::default() };
        assert_eq!(t.apply(Lab::BLACK), Color::BLACK);
        let t = Tone { min: 0.3, preserve_black: false, ..Default::default() };
        let c = t.apply(Lab::BLACK);
        assert!(c.r > 0.0 && (c.r - c.g).abs() < 1e-4 && (c.g - c.b).abs() < 1e-4, "{c:?}");
    }

    #[test]
    fn saturation_and_vibrance_keep_greys_neutral() {
        for g in [0.1f32, 0.5, 0.9, 1.0] {
            let t = Tone { saturation: 3.0, vibrance: 1.0, ..Default::default() };
            let c = t.apply(to_oklab(Color::new(g, g, g)));
            assert!((c.r - c.g).abs() < 2e-3 && (c.g - c.b).abs() < 2e-3, "{g}: {c:?}");
        }
    }

    #[test]
    fn saturation_zero_is_greyscale_and_one_is_identity() {
        let c = Color::new(0.8, 0.3, 0.1);
        let grey = Tone { saturation: 0.0, ..Default::default() }.apply(to_oklab(c));
        assert!((grey.r - grey.g).abs() < 2e-3 && (grey.g - grey.b).abs() < 2e-3);
        let same = Tone::default().apply(to_oklab(c));
        assert!(close(same, c, 3e-3), "{same:?}");
    }

    #[test]
    fn vibrance_boosts_weak_colours_more_than_vivid_ones() {
        let t = Tone { vibrance: 1.0, ..Default::default() };
        let weak = to_oklab(Color::new(0.55, 0.5, 0.45));
        let vivid = to_oklab(Color::new(0.9, 0.1, 0.1));
        let gain = |c: Lab| to_oklab(t.apply(c)).chroma() / c.chroma();
        assert!(gain(weak) > 1.5, "{}", gain(weak));
        assert!(gain(vivid) < 1.1, "{}", gain(vivid));
    }

    #[test]
    fn oversaturation_maps_into_gamut_keeping_hue() {
        let t = Tone { saturation: 3.0, ..Default::default() };
        let c = t.apply(to_oklab(Color::new(0.9, 0.2, 0.2)));
        assert!(c.r > 0.9 && c.g < 0.15 && c.b < 0.2, "{c:?}");
        for v in [c.r, c.g, c.b] {
            assert!((0.0..=1.0).contains(&v));
        }
    }

    #[test]
    fn black_point_turns_near_black_off_and_lightness_is_monotone() {
        let t = Tone { black: 0.15, ..Default::default() };
        assert_eq!(t.apply(to_oklab(Color::new(0.02, 0.02, 0.02))), Color::BLACK);
        let mut last = 0.0;
        for i in 0..=100 {
            let v = Tone { black: 0.1, contrast: 1.6, gamma: 1.3, shadow: 0.5, highlight: 0.7, intensity: 1.4, ..Default::default() }.lightness(i as f32 / 100.0);
            assert!(v + 1e-6 >= last, "{i}");
            last = v;
        }
    }

    #[test]
    fn hostile_values_are_sanitized() {
        let t = Tone { saturation: f32::NAN, gamma: -4.0, contrast: f32::INFINITY, black: 0.9, white: 0.1, ..Default::default() }.sanitized();
        let c = t.apply(to_oklab(Color::new(0.5, 0.2, 0.9)));
        assert!(c.r.is_finite() && c.g.is_finite() && c.b.is_finite());
        assert!(t.white > t.black);
    }
}
