//! Floating-point colour used inside the engine. Converted to 8-bit [`Rgb`] only at the output.

use ps_core::Rgb;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Color {
    pub const BLACK: Color = Color { r: 0.0, g: 0.0, b: 0.0 };

    pub fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    pub fn scale(self, k: f32) -> Self {
        Self::new(self.r * k, self.g * k, self.b * k)
    }

    pub fn lerp(self, o: Color, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self::new(self.r + (o.r - self.r) * t, self.g + (o.g - self.g) * t, self.b + (o.b - self.b) * t)
    }

    pub fn clamp(self) -> Self {
        Self::new(self.r.clamp(0.0, 1.0), self.g.clamp(0.0, 1.0), self.b.clamp(0.0, 1.0))
    }

    pub fn to_rgb(self) -> Rgb {
        let c = self.clamp();
        Rgb::new((c.r * 255.0).round() as u8, (c.g * 255.0).round() as u8, (c.b * 255.0).round() as u8)
    }

    /// Hue 0..1 (wraps), saturation and value 0..1.
    pub fn hsv(h: f32, s: f32, v: f32) -> Self {
        let h = h.rem_euclid(1.0) * 6.0;
        let i = h.floor();
        let f = h - i;
        let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
        match i as i32 {
            0 => Self::new(v, t, p),
            1 => Self::new(q, v, p),
            2 => Self::new(p, v, t),
            3 => Self::new(p, q, v),
            4 => Self::new(t, p, v),
            _ => Self::new(v, p, q),
        }
    }
}

impl From<Rgb> for Color {
    fn from(c: Rgb) -> Self {
        Self::new(c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0)
    }
}

/// Samples a looping gradient through `stops` at position `t` (0..1 wraps).
/// An empty list samples the hue circle.
pub fn gradient(stops: &[Rgb], t: f32) -> Color {
    match stops.len() {
        0 => Color::hsv(t, 1.0, 1.0),
        1 => stops[0].into(),
        n => {
            let x = t.rem_euclid(1.0) * n as f32;
            let i = x.floor() as usize % n;
            let a: Color = stops[i].into();
            let b: Color = stops[(i + 1) % n].into();
            a.lerp(b, x - x.floor())
        }
    }
}

/// Same, but not looping: 0 = first stop, 1 = last stop.
pub fn gradient_linear(stops: &[Rgb], t: f32) -> Color {
    match stops.len() {
        0 => Color::hsv(t * 0.83, 1.0, 1.0),
        1 => stops[0].into(),
        n => {
            let x = t.clamp(0.0, 1.0) * (n - 1) as f32;
            let i = (x.floor() as usize).min(n - 2);
            Color::from(stops[i]).lerp(stops[i + 1].into(), x - i as f32)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_primaries() {
        assert_eq!(Color::hsv(0.0, 1.0, 1.0).to_rgb(), Rgb::new(255, 0, 0));
        assert_eq!(Color::hsv(1.0 / 3.0, 1.0, 1.0).to_rgb(), Rgb::new(0, 255, 0));
        assert_eq!(Color::hsv(2.0 / 3.0, 1.0, 1.0).to_rgb(), Rgb::new(0, 0, 255));
    }

    #[test]
    fn gradient_ends() {
        let s = [Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)];
        assert_eq!(gradient_linear(&s, 0.0).to_rgb(), s[0]);
        assert_eq!(gradient_linear(&s, 1.0).to_rgb(), s[1]);
        assert_eq!(gradient(&s, 0.5).to_rgb(), s[1]);
    }
}
