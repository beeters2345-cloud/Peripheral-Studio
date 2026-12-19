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
    /// Ambient Awareness: colours from a display (rendered by [`crate::Engine`] from screen
    /// frames; transparent until the first frame arrives).
    Ambient(crate::ambient::AmbientParams),
    /// A brightness timeline (custom monochrome effect): keyframes, curve, looping, randomness,
    /// key-press trigger. Works on every device; the natural effect for white-only keyboards.
    Keyframes(Keyframes),
    /// Audio Meter: brightness (and colour along `colors`) follows the loudness of what the
    /// computer plays (rendered by [`crate::Engine`] from the level it is given; silence is black).
    Audio(AudioParams),
    /// A community effect: a sandboxed PSFX script (see `ps-fx`), rendered by [`crate::Engine`].
    /// The scene carries the whole script, so profiles that use it are self-contained.
    Script(ScriptParams),
}

/// A parameter value of a community effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ScriptValue {
    Bool(bool),
    Num(f32),
    Color(Rgb),
    Palette(Vec<Rgb>),
}

impl ScriptValue {
    fn to_fx(&self) -> ps_fx::Param {
        let c = |c: &Rgb| [c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0];
        match self {
            ScriptValue::Bool(b) => ps_fx::Param::Num(if *b { 1.0 } else { 0.0 }),
            ScriptValue::Num(n) => ps_fx::Param::Num(*n),
            ScriptValue::Color(x) => ps_fx::Param::Color(c(x)),
            ScriptValue::Palette(p) => ps_fx::Param::Palette(p.iter().map(c).collect()),
        }
    }
}

/// Settings of a community effect layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScriptParams {
    /// Community package it came from (`id@version`), shown in the editor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    /// Display name of the effect.
    #[serde(default)]
    pub name: String,
    /// The PSFX program.
    pub source: String,
    /// Current parameter values by name.
    #[serde(default)]
    pub params: std::collections::BTreeMap<String, ScriptValue>,
}

impl ScriptParams {
    /// Compiles the program with the current parameter values.
    pub fn compile(&self) -> Result<ps_fx::Program, ps_fx::Error> {
        let params = self.params.iter().map(|(k, v)| (k.clone(), v.to_fx())).collect();
        ps_fx::compile(&self.source, &params)
    }

    fn mentions(&self, names: &[&str]) -> bool {
        self.source.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|w| names.contains(&w))
    }
}

/// Settings of an Audio Meter layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioParams {
    /// Colours from quiet to loud (one colour = that colour at every level).
    pub colors: Vec<Rgb>,
    /// Gain applied to the loudness, 0.25..=4.
    pub sensitivity: f32,
    /// Loudness below this (0..1) counts as silence.
    pub floor: f32,
    /// Output brightness range.
    pub min: f32,
    pub max: f32,
}

impl Default for AudioParams {
    fn default() -> Self {
        Self { colors: vec![Rgb::new(255, 255, 255)], sensitivity: 1.0, floor: 0.08, min: 0.0, max: 1.0 }
    }
}

impl AudioParams {
    /// Colour for a loudness 0..1 (the audio meter's smoothed level).
    pub fn color(&self, loudness: f32) -> Color {
        let x = if loudness.is_finite() { loudness } else { 0.0 };
        let floor = self.floor.clamp(0.0, 0.95);
        let v = (((x - floor) / (1.0 - floor)).max(0.0) * self.sensitivity.clamp(0.25, 4.0)).clamp(0.0, 1.0);
        let (lo, hi) = (self.min.clamp(0.0, 1.0), self.max.clamp(0.0, 1.0));
        let b = if v <= 0.0 { lo } else { lo + (hi - lo) * v };
        let c = if self.colors.is_empty() { Color::new(1.0, 1.0, 1.0) } else { crate::color::gradient_linear(&self.colors, v) };
        c.scale(b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Interp {
    #[default]
    Linear,
    /// Smoothstep between keyframes.
    Smooth,
    /// Cosine ease in and out.
    EaseInOut,
    /// Hold each keyframe until the next.
    Step,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Repeat {
    #[default]
    Loop,
    /// Forwards, then backwards.
    PingPong,
    /// Once, then hold the last keyframe.
    Once,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// Runs all the time.
    #[default]
    Always,
    /// Starts again at every key press (shows the first keyframe while idle).
    KeyPress,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    /// Position in the cycle, 0..=1.
    pub at: f32,
    /// Brightness, 0..=1.
    pub level: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keyframes {
    pub keys: Vec<Keyframe>,
    /// Seconds per cycle at speed 1.
    pub duration: f32,
    /// Playback speed multiplier 0.25..=4.
    pub speed: f32,
    /// Output range.
    pub min: f32,
    pub max: f32,
    pub interp: Interp,
    pub repeat: Repeat,
    /// 0..=1: each cycle's levels are scaled down by a random amount up to this.
    pub random: f32,
    pub trigger: Trigger,
    /// Colour at full brightness (white for monochrome keyboards).
    pub color: Rgb,
}

impl Default for Keyframes {
    fn default() -> Self {
        Self {
            keys: vec![Keyframe { at: 0.0, level: 0.0 }, Keyframe { at: 0.5, level: 1.0 }, Keyframe { at: 1.0, level: 0.0 }],
            duration: 3.0,
            speed: 1.0,
            min: 0.0,
            max: 1.0,
            interp: Interp::Smooth,
            repeat: Repeat::Loop,
            random: 0.0,
            trigger: Trigger::Always,
            color: Rgb::WHITE,
        }
    }
}

impl Keyframes {
    /// Brightness (0..=1) at `t` seconds, given the time of the last key press.
    pub fn level(&self, t: f32, last_hit: Option<f32>) -> f32 {
        let mut keys: Vec<Keyframe> = self.keys.iter().filter(|k| k.at.is_finite() && k.level.is_finite()).copied().collect();
        if keys.is_empty() {
            return 0.0;
        }
        keys.sort_by(|a, b| a.at.total_cmp(&b.at));
        let dur = if self.duration.is_finite() { self.duration.clamp(0.05, 600.0) } else { 3.0 };
        let speed = if self.speed.is_finite() { self.speed.clamp(0.25, 4.0) } else { 1.0 };
        let tau = match self.trigger {
            Trigger::Always => t * speed,
            Trigger::KeyPress => match last_hit {
                Some(h) if t >= h => (t - h) * speed,
                _ => return self.out(keys[0].level.clamp(0.0, 1.0)),
            },
        };
        let cycles = tau / dur;
        let cycle = cycles.floor().max(0.0) as u32;
        let mut phase = match self.repeat {
            Repeat::Loop => cycles.fract(),
            Repeat::PingPong => if cycle.is_multiple_of(2) { cycles.fract() } else { 1.0 - cycles.fract() },
            Repeat::Once => cycles.min(1.0),
        };
        if self.trigger == Trigger::KeyPress && self.repeat != Repeat::Once {
            // A key press plays the timeline once; the trigger restarts it.
            phase = cycles.min(1.0);
        }
        let v = sample(&keys, phase.clamp(0.0, 1.0), self.interp);
        let jitter = self.random.clamp(0.0, 1.0) * hash(cycle, 0x51);
        self.out((v * (1.0 - jitter)).clamp(0.0, 1.0))
    }

    fn out(&self, v: f32) -> f32 {
        let lo = self.min.clamp(0.0, 1.0);
        let hi = self.max.clamp(0.0, 1.0).max(lo);
        lo + (hi - lo) * v
    }
}

fn sample(keys: &[Keyframe], x: f32, interp: Interp) -> f32 {
    let first = keys[0];
    let last = keys[keys.len() - 1];
    if x <= first.at {
        return first.level.clamp(0.0, 1.0);
    }
    if x >= last.at {
        return last.level.clamp(0.0, 1.0);
    }
    let i = keys.windows(2).position(|w| x >= w[0].at && x <= w[1].at).unwrap_or(0);
    let (a, b) = (keys[i], keys[i + 1]);
    let span = (b.at - a.at).max(1e-6);
    let u = ((x - a.at) / span).clamp(0.0, 1.0);
    let w = match interp {
        Interp::Linear => u,
        Interp::Smooth => u * u * (3.0 - 2.0 * u),
        Interp::EaseInOut => 0.5 - 0.5 * (u * std::f32::consts::PI).cos(),
        Interp::Step => 0.0,
    };
    (a.level + (b.level - a.level) * w).clamp(0.0, 1.0)
}

impl Effect {
    /// Whether the effect reacts to key presses (they must be fed to the engine).
    pub fn uses_keys(&self) -> bool {
        matches!(self, Effect::Reactive { .. } | Effect::Ripple { .. })
            || matches!(self, Effect::Keyframes(k) if k.trigger == Trigger::KeyPress)
            || matches!(self, Effect::Script(s) if s.mentions(&["press", "hit_x", "hit_y", "hit_age"]))
    }

    /// Whether the effect needs screen frames.
    pub fn uses_screen(&self) -> bool {
        matches!(self, Effect::Ambient(_))
    }

    /// Whether the effect needs the audio level.
    pub fn uses_audio(&self) -> bool {
        matches!(self, Effect::Audio(_)) || matches!(self, Effect::Script(s) if s.mentions(&["level"]))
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
    /// Size of the key or zone, as fractions of the board (Ambient sampling areas).
    pub w: f32,
    pub h: f32,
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
pub fn hash(a: u32, b: u32) -> f32 {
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
        // Whole-frame and stateful: the engine renders it from screen frames.
        Effect::Ambient(_) => (Color::BLACK, 0.0),
        // Rendered by the engine from its audio level; silent without one.
        Effect::Audio(p) => (p.color(0.0), 1.0),
        // Compiled and run by the engine (it caches the program per layer).
        Effect::Script(_) => (Color::BLACK, 0.0),
        Effect::Keyframes(k) => {
            let last = hits.iter().map(|h| h.t).filter(|h| *h <= t).fold(None, |a: Option<f32>, h| Some(a.map_or(h, |x| x.max(h))));
            (Color::from(k.color).scale(k.level(t, last)), 1.0)
        }
    }
}

#[cfg(test)]
mod keyframe_tests {
    use super::*;

    fn kf(keys: &[(f32, f32)]) -> Keyframes {
        Keyframes { keys: keys.iter().map(|&(at, level)| Keyframe { at, level }).collect(), duration: 2.0, interp: Interp::Linear, ..Default::default() }
    }

    #[test]
    fn linear_loop_and_ping_pong() {
        let k = kf(&[(0.0, 0.0), (1.0, 1.0)]);
        assert!((k.level(1.0, None) - 0.5).abs() < 1e-5);
        assert!((k.level(3.0, None) - 0.5).abs() < 1e-5, "loops");
        let p = Keyframes { repeat: Repeat::PingPong, ..k.clone() };
        assert!((p.level(2.5, None) - 0.75).abs() < 1e-5, "second cycle runs backwards");
        let o = Keyframes { repeat: Repeat::Once, ..k };
        assert_eq!(o.level(10.0, None), 1.0, "once holds the end");
    }

    #[test]
    fn curves_min_max_speed_and_step() {
        let k = Keyframes { min: 0.2, max: 0.6, ..kf(&[(0.0, 0.0), (1.0, 1.0)]) };
        assert!((k.level(0.0, None) - 0.2).abs() < 1e-5 && (k.level(1.999, None) - 0.6).abs() < 1e-3);
        let s = Keyframes { interp: Interp::Step, ..kf(&[(0.0, 0.3), (0.5, 0.9), (1.0, 0.1)]) };
        assert!((s.level(0.9, None) - 0.3).abs() < 1e-5 && (s.level(1.1, None) - 0.9).abs() < 1e-5);
        let fast = Keyframes { speed: 2.0, ..kf(&[(0.0, 0.0), (1.0, 1.0)]) };
        assert!((fast.level(0.5, None) - 0.5).abs() < 1e-5);
        let e = Keyframes { interp: Interp::EaseInOut, ..kf(&[(0.0, 0.0), (1.0, 1.0)]) };
        assert!(e.level(0.2, None) < 0.1 && (e.level(1.0, None) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn key_press_trigger_plays_once_per_press() {
        let k = Keyframes { trigger: Trigger::KeyPress, ..kf(&[(0.0, 1.0), (1.0, 0.0)]) };
        assert_eq!(k.level(5.0, None), 1.0, "idle shows the first keyframe");
        assert!((k.level(6.0, Some(5.0)) - 0.5).abs() < 1e-5);
        assert_eq!(k.level(9.0, Some(5.0)), 0.0, "finished");
    }

    #[test]
    fn random_and_hostile_values_stay_in_range() {
        let k = Keyframes { random: 1.0, duration: f32::NAN, speed: f32::INFINITY, ..Default::default() };
        for i in 0..200 {
            let v = k.level(i as f32 * 0.37, None);
            assert!((0.0..=1.0).contains(&v), "{v}");
        }
        assert_eq!(Keyframes { keys: vec![], ..Default::default() }.level(1.0, None), 0.0);
    }
}
