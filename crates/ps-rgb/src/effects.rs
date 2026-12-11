//! Software effects. Each is a pure function of time, LED position and recent key presses, so the
//! preview and the device output are the same frames.

use ps_core::Rgb;
use serde::{Deserialize, Serialize};

use crate::color::{gradient, gradient_linear, Color};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Right,
    Left,
    Down,
    Up,
    /// From the centre outwards.
    Out,
    /// From the edges inwards.
    In,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Rotation {
    #[default]
    Clockwise,
    Counterclockwise,
}

/// A software effect. `speed` is normalised 0..1 (slow..fast) everywhere.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Effect {
    Static { color: Rgb },
    /// Breathes through `colors` in turn.
    Breathing { colors: Vec<Rgb>, speed: f32 },
    /// Whole board cycles through the hue circle.
    Spectrum { speed: f32 },
    /// Travelling band of `colors` (empty = rainbow). `width` = board widths per cycle.
    Wave { colors: Vec<Rgb>, speed: f32, direction: Direction, width: f32 },
    /// Static gradient across the board.
    Gradient { colors: Vec<Rgb>, direction: Direction },
    /// A pressed key lights up and fades.
    Reactive { color: Rgb, duration: f32 },
    /// Rings expand from each pressed key.
    Ripple { color: Rgb, speed: f32, width: f32 },
    /// Random keys twinkle.
    Starlight { colors: Vec<Rgb>, density: f32, speed: f32 },
    /// Flickering heat rising from the bottom row.
    Fire { speed: f32, intensity: f32 },
    /// Colours rotate around the board's centre.
    Wheel { colors: Vec<Rgb>, speed: f32, rotation: Rotation },
    /// Drops fall down the columns.
    Rain { colors: Vec<Rgb>, speed: f32, density: f32 },
    /// A lit segment runs through the rows in a serpentine path.
    Snake { colors: Vec<Rgb>, speed: f32, length: f32 },
    /// Fixed colour per LED slot (hand-painted). Unlisted slots are transparent.
    Paint { colors: std::collections::BTreeMap<u16, Rgb> },
}

impl Effect {
    /// Whether the effect reacts to key presses (they must be fed to the engine).
    pub fn uses_keys(&self) -> bool {
        matches!(self, Effect::Reactive { .. } | Effect::Ripple { .. })
    }
}

/// Position of one LED, normalised: x 0..1 across the board, y 0..1 top to bottom.
#[derive(Debug, Clone, Copy)]
pub struct LedPoint {
    pub slot: u16,
    pub x: f32,
    pub y: f32,
    /// Aspect ratio of the board (width / height), for round shapes.
    pub aspect: f32,
}

/// A key press, in engine time (seconds).
#[derive(Debug, Clone, Copy)]
pub struct Hit {
    pub slot: u16,
    pub x: f32,
    pub y: f32,
    pub t: f32,
}

pub(crate) fn hz(speed: f32) -> f32 {
    0.05 + speed.clamp(0.0, 1.0) * 1.45
}

/// Stable pseudo-random 0..1 for (a, b).
pub(crate) fn hash(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ 0xC2B2_AE35;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32)
}

/// Distance along a direction, 0..1.
pub(crate) fn along(d: Direction, p: &LedPoint) -> f32 {
    match d {
        Direction::Right => p.x,
        Direction::Left => 1.0 - p.x,
        Direction::Down => p.y,
        Direction::Up => 1.0 - p.y,
        Direction::Out => radial(p),
        Direction::In => 1.0 - radial(p),
    }
}

/// Distance from the centre, 0 at the centre and 1 at a corner.
pub(crate) fn radial(p: &LedPoint) -> f32 {
    let dx = (p.x - 0.5) * p.aspect;
    let dy = p.y - 0.5;
    let max = (0.25 * p.aspect * p.aspect + 0.25).sqrt();
    (dx * dx + dy * dy).sqrt() / max
}

/// Colour and coverage (alpha 0..1) of one LED.
pub fn render(effect: &Effect, p: &LedPoint, t: f32, hits: &[Hit]) -> (Color, f32) {
    match effect {
        Effect::Static { color } => ((*color).into(), 1.0),
        Effect::Breathing { colors, speed } => {
            let phase = t * hz(*speed) * 0.5;
            let n = colors.len().max(1);
            let idx = phase.floor() as usize % n;
            let level = 0.5 - 0.5 * (phase.fract() * std::f32::consts::TAU).cos();
            let base = colors.get(idx).copied().map(Color::from).unwrap_or(Color::new(1.0, 1.0, 1.0));
            (base.scale(level), 1.0)
        }
        Effect::Spectrum { speed } => (Color::hsv(t * hz(*speed) * 0.25, 1.0, 1.0), 1.0),
        Effect::Wave { colors, speed, direction, width } => {
            let pos = along(*direction, p) / width.max(0.05) - t * hz(*speed) * 0.5;
            (gradient(colors, pos), 1.0)
        }
        Effect::Gradient { colors, direction } => (gradient_linear(colors, along(*direction, p)), 1.0),
        Effect::Reactive { color, duration } => {
            let d = duration.max(0.05);
            let a = hits
                .iter()
                .filter(|h| h.slot == p.slot && t >= h.t && t - h.t < d)
                .map(|h| 1.0 - (t - h.t) / d)
                .fold(0.0f32, f32::max);
            ((*color).into(), a)
        }
        Effect::Ripple { color, speed, width } => {
            let v = 0.4 + hz(*speed);
            let w = width.clamp(0.02, 0.5);
            let mut a = 0.0f32;
            for h in hits.iter().filter(|h| t >= h.t) {
                let age = t - h.t;
                let r = age * v;
                if r > 1.6 {
                    continue;
                }
                let dx = (p.x - h.x) * p.aspect;
                let dy = p.y - h.y;
                let d = (dx * dx + dy * dy).sqrt() / p.aspect.max(1.0) * 1.5;
                let ring = 1.0 - ((d - r).abs() / w).min(1.0);
                a = a.max(ring * (1.0 - r / 1.6));
            }
            ((*color).into(), a)
        }
        Effect::Starlight { colors, density, speed } => {
            let period = 1.0 / hz(*speed);
            let offset = hash(p.slot as u32, 7) * period;
            let cycle = ((t + offset) / period).floor() as u32;
            let lit = hash(p.slot as u32, cycle) < density.clamp(0.0, 1.0);
            if !lit {
                return (Color::BLACK, 0.0);
            }
            let ph = ((t + offset) / period).fract();
            let level = (ph * std::f32::consts::PI).sin();
            let pick = (hash(cycle, p.slot as u32 + 99) * colors.len().max(1) as f32) as usize;
            let c = colors.get(pick).copied().map(Color::from).unwrap_or(Color::new(1.0, 1.0, 1.0));
            (c, level)
        }
        Effect::Fire { speed, intensity } => {
            let step = (t * (4.0 + hz(*speed) * 10.0)).floor() as u32;
            let n = 0.65 * hash(p.slot as u32, step) + 0.35 * hash(p.slot as u32 + 500, step / 3);
            let heat = ((p.y * 1.2 - 0.2) + (n - 0.5) * 0.6) * intensity.clamp(0.1, 1.5);
            let heat = heat.clamp(0.0, 1.0);
            let c = if heat < 0.5 {
                Color::new(heat * 2.0, 0.0, 0.0)
            } else {
                Color::new(1.0, (heat - 0.5) * 1.6, (heat - 0.85).max(0.0) * 2.0)
            };
            (c, 1.0)
        }
        Effect::Wheel { colors, speed, rotation } => {
            let ang = ((p.y - 0.5).atan2((p.x - 0.5) * p.aspect) / std::f32::consts::TAU).rem_euclid(1.0);
            let sign = if *rotation == Rotation::Clockwise { -1.0 } else { 1.0 };
            (gradient(colors, ang + sign * t * hz(*speed) * 0.5), 1.0)
        }
        Effect::Rain { colors, speed, density } => {
            let col = (p.x * 16.0).floor() as u32;
            let period = 1.4 / hz(*speed);
            let off = hash(col, 3) * period;
            let cycle = ((t + off) / period).floor() as u32;
            if hash(col, cycle + 11) > density.clamp(0.0, 1.0) {
                return (Color::BLACK, 0.0);
            }
            let head = ((t + off) / period).fract() * 1.4 - 0.2;
            let behind = head - p.y;
            let a = if (0.0..0.35).contains(&behind) { 1.0 - behind / 0.35 } else { 0.0 };
            let pick = (hash(col, cycle) * colors.len().max(1) as f32) as usize;
            let c = colors.get(pick).copied().map(Color::from).unwrap_or(Color::new(0.4, 0.7, 1.0));
            (c, a)
        }
        Effect::Snake { colors, speed, length } => {
            let rows = 6.0;
            let r = (p.y * (rows - 1.0)).round();
            let xs = if (r as i32) % 2 == 1 { 1.0 - p.x } else { p.x };
            let s = (r + xs) / rows;
            let head = (t * hz(*speed) * 0.15).fract();
            let behind = (head - s).rem_euclid(1.0);
            let len = length.clamp(0.02, 0.9);
            if behind >= len {
                return (Color::BLACK, 0.0);
            }
            (gradient_linear(colors, behind / len), 1.0 - behind / len * 0.7)
        }
        Effect::Paint { colors } => match colors.get(&p.slot) {
            Some(c) => ((*c).into(), 1.0),
            None => (Color::BLACK, 0.0),
        },
    }
}
