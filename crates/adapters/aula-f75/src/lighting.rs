//! F75 lighting settings as Peripheral Studio stores them, conversion to and from the keyboard's
//! tables, and in-app previews of firmware effects.

use std::collections::BTreeMap;

use ps_core::Rgb;
use ps_rgb::{BlendMode, Direction, Effect, Layer, Rotation, Scene};
use serde::{Deserialize, Serialize};

use crate::protocol::{self as p, LedBlock, Palette, PerKey};

/// What the keyboard renders by itself (persistent, works without the app).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum HardwareLighting {
    /// A firmware effect with its settings and its 7-colour palette.
    Effect { effect: u8, brightness: u8, speed: u8, colour: u8, palette: Vec<Rgb> },
    /// The per-key table ("Self-define"). Unlisted keys are off.
    PerKey { colors: BTreeMap<u16, Rgb> },
    Off,
}

impl HardwareLighting {
    /// Reads the current state from the keyboard's tables.
    pub fn from_tables(led: &LedBlock, palette: &Palette, perkey: &PerKey) -> Self {
        match led.effect() {
            p::EFFECT_OFF => Self::Off,
            p::EFFECT_SELF_DEFINE => Self::PerKey {
                colors: (0..p::SLOTS as u16).filter_map(|s| Some((s, perkey.get(s as usize))).filter(|(_, c)| *c != Rgb::BLACK)).collect(),
            },
            id => Self::Effect {
                effect: id,
                brightness: led.brightness(id).unwrap_or(p::BRIGHTNESS_MAX),
                speed: led.speed(id).unwrap_or(0),
                colour: led.colour(id).unwrap_or(p::COLOURFUL),
                palette: palette.colours(id),
            },
        }
    }

    /// Checks values against what the firmware accepts.
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Effect { effect, brightness, speed, colour, palette } => {
                let info = p::effect(*effect).ok_or(format!("effect {effect} is not offered for this keyboard"))?;
                if *effect == p::EFFECT_OFF || *effect == p::EFFECT_SELF_DEFINE || !info.brightness {
                    return Err("use the Off or PerKey mode for this effect".into());
                }
                if *brightness > p::BRIGHTNESS_MAX || *speed > p::SPEED_MAX || *colour > p::COLOURFUL {
                    return Err("brightness 0..9, speed 0..4, colour 0..7".into());
                }
                if palette.len() != p::PALETTE_SLOTS {
                    return Err(format!("a palette has {} colours", p::PALETTE_SLOTS));
                }
                Ok(())
            }
            Self::PerKey { colors } => {
                if colors.keys().any(|&s| s as usize >= p::SLOTS) {
                    return Err("LED slot out of range".into());
                }
                Ok(())
            }
            Self::Off => Ok(()),
        }
    }

    pub fn per_key_table(colors: &BTreeMap<u16, Rgb>) -> PerKey {
        let mut t = PerKey::default();
        for (&s, &c) in colors {
            t.set(s as usize, c);
        }
        t
    }

    /// An in-app preview. Firmware effects are drawn by the keyboard itself, so apart from
    /// Static, Per-key and Off this is an approximation (`true` in the second value).
    pub fn preview(&self) -> (Scene, bool) {
        let layer = |effect| Layer {
            id: "preview".into(),
            name: "Preview".into(),
            visible: true,
            opacity: 1.0,
            blend: BlendMode::Normal,
            effect,
            mask: None,
            group: None,
        };
        match self {
            Self::Off => (Scene { layers: vec![], brightness: 1.0, groups: vec![], placement: None }, false),
            Self::PerKey { colors } => (Scene { layers: vec![layer(Effect::Paint { colors: colors.clone() })], brightness: 1.0, groups: vec![], placement: None }, false),
            Self::Effect { effect, brightness, speed, colour, palette } => {
                let s = *speed as f32 / p::SPEED_MAX as f32;
                let info = p::effect(*effect);
                let multi = *colour == p::COLOURFUL || info.map(|i| !i.colour).unwrap_or(false);
                let single = palette.get(*colour as usize).copied().unwrap_or(Rgb::WHITE);
                let cols = if multi { palette.clone() } else { vec![single] };
                let rainbow: Vec<Rgb> = Vec::new();
                let (fx, approx) = match effect {
                    1 if multi => (Effect::Gradient { colors: cols, direction: Direction::Right }, true),
                    1 => (Effect::Static { color: single }, false),
                    2 => (Effect::Breathing { colors: cols, speed: s }, true),
                    3 => (Effect::Wave { colors: rainbow, speed: s, direction: Direction::Right, width: 1.0 }, true),
                    4 => (Effect::Starlight { colors: cols, density: 0.5, speed: s }, true),
                    5 => (Effect::Rain { colors: cols, speed: s, density: 0.7 }, true),
                    7 => (Effect::Ripple { color: cols[0], speed: s, width: 0.12 }, true),
                    8 => (Effect::Starlight { colors: cols, density: 0.3, speed: s }, true),
                    10 => (Effect::Snake { colors: cols, speed: s, length: 0.25 }, true),
                    11 => (Effect::Wave { colors: with_dark(&cols), speed: s, direction: Direction::Right, width: 1.0 }, true),
                    12 => (Effect::Reactive { color: cols[0], duration: 0.6 + (1.0 - s) }, true),
                    13 => (Effect::Wave { colors: with_dark(&cols), speed: s, direction: Direction::Right, width: 0.5 }, true),
                    15 => (Effect::Wheel { colors: rainbow, speed: s, rotation: Rotation::Clockwise }, true),
                    16 => (Effect::Wave { colors: rainbow, speed: s, direction: Direction::Down, width: 1.0 }, true),
                    17 => (Effect::Wave { colors: rainbow, speed: s, direction: Direction::Out, width: 1.0 }, true),
                    _ => (Effect::Static { color: single }, true),
                };
                let b = *brightness as f32 / p::BRIGHTNESS_MAX as f32;
                (Scene { layers: vec![layer(fx)], brightness: b, groups: vec![], placement: None }, approx)
            }
        }
    }
}

/// A single colour alternating with black, so a moving band is visible.
fn with_dark(cols: &[Rgb]) -> Vec<Rgb> {
    if cols.len() == 1 { vec![cols[0], Rgb::BLACK] } else { cols.to_vec() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LED: &[u8] = include_bytes!("../tests/fixtures/backup_led_block.bin");
    const PAL: &[u8] = include_bytes!("../tests/fixtures/backup_palette.bin");
    const PK: &[u8] = include_bytes!("../tests/fixtures/backup_perkey_colors.bin");

    #[test]
    fn reads_the_owners_orange_stream() {
        let h = HardwareLighting::from_tables(&LedBlock::from_bytes(LED).unwrap(), &Palette::from_bytes(PAL).unwrap(), &PerKey::from_bytes(PK).unwrap());
        match &h {
            HardwareLighting::Effect { effect, brightness, speed, colour, palette } => {
                assert_eq!((*effect, *brightness, *speed, *colour), (11, 8, 3, 0));
                assert_eq!(palette[0], Rgb::new(0xFF, 0x80, 0));
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(h.validate().is_ok());
        let (scene, approx) = h.preview();
        assert!(approx);
        assert_eq!(scene.layers.len(), 1);
    }

    #[test]
    fn validation_rejects_out_of_range_values() {
        let bad = HardwareLighting::Effect { effect: 6, brightness: 9, speed: 4, colour: 0, palette: vec![Rgb::WHITE; 7] };
        assert!(bad.validate().is_err(), "effect 6 is not offered by the app");
        let bad = HardwareLighting::Effect { effect: 2, brightness: 10, speed: 4, colour: 0, palette: vec![Rgb::WHITE; 7] };
        assert!(bad.validate().is_err());
        let bad = HardwareLighting::PerKey { colors: [(126u16, Rgb::WHITE)].into_iter().collect() };
        assert!(bad.validate().is_err());
    }
}
