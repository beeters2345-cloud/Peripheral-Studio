//! Peripheral Studio RGB engine.
//!
//! Device-independent: it renders a [`Scene`] (a stack of effect [`Layer`]s) onto any device
//! [`ps_core::Layout`], producing one colour per LED slot. The same frames drive the in-app preview
//! and, when enabled, the device's live output. Adapters only translate frames to their protocol.
//!
//! Firmware-rendered effects are previewed by the adapter, which builds a Scene that approximates
//! them from these software effects.

pub mod color;
pub mod effects;

use std::collections::BTreeSet;

use ps_core::{Layout, Rgb};
use serde::{Deserialize, Serialize};

pub use color::Color;
pub use effects::{Direction, Effect, Hit, LedPoint, Rotation};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    #[default]
    Normal,
    Add,
    Multiply,
    Screen,
    Lighten,
}

impl BlendMode {
    fn apply(self, base: Color, top: Color) -> Color {
        match self {
            BlendMode::Normal => top,
            BlendMode::Add => Color::new(base.r + top.r, base.g + top.g, base.b + top.b),
            BlendMode::Multiply => Color::new(base.r * top.r, base.g * top.g, base.b * top.b),
            BlendMode::Screen => Color::new(
                1.0 - (1.0 - base.r) * (1.0 - top.r),
                1.0 - (1.0 - base.g) * (1.0 - top.g),
                1.0 - (1.0 - base.b) * (1.0 - top.b),
            ),
            BlendMode::Lighten => Color::new(base.r.max(top.r), base.g.max(top.g), base.b.max(top.b)),
        }
    }
}

fn one() -> f32 {
    1.0
}
fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: String,
    pub name: String,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default)]
    pub blend: BlendMode,
    pub effect: Effect,
    /// LED slots this layer covers; `None` = the whole device.
    #[serde(default)]
    pub mask: Option<BTreeSet<u16>>,
}

/// A layer stack, bottom first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub layers: Vec<Layer>,
    /// Master brightness 0..1.
    #[serde(default = "one")]
    pub brightness: f32,
}

impl Default for Scene {
    fn default() -> Self {
        Self { layers: Vec::new(), brightness: 1.0 }
    }
}

impl Scene {
    pub fn uses_keys(&self) -> bool {
        self.layers.iter().any(|l| l.visible && l.effect.uses_keys())
    }
}

/// Renders scenes for one device layout.
pub struct Engine {
    points: Vec<LedPoint>,
    slots: usize,
    hits: Vec<Hit>,
}

/// How long key presses are remembered (longest fade/ripple).
const HIT_MEMORY: f32 = 4.0;

impl Engine {
    pub fn new(layout: &Layout) -> Self {
        let (w, h) = (layout.width.max(0.1), layout.height.max(0.1));
        let points = layout
            .leds()
            .map(|(k, slot)| LedPoint { slot, x: (k.x + k.w / 2.0) / w, y: (k.y + k.h / 2.0) / h, aspect: w / h })
            .collect();
        Self { points, slots: layout.led_slots as usize, hits: Vec::new() }
    }

    pub fn slots(&self) -> usize {
        self.slots
    }

    /// Records a key press on an LED slot at engine time `t`.
    pub fn hit(&mut self, slot: u16, t: f32) {
        if let Some(p) = self.points.iter().find(|p| p.slot == slot) {
            self.hits.push(Hit { slot, x: p.x, y: p.y, t });
            if self.hits.len() > 256 {
                self.hits.remove(0);
            }
        }
    }

    /// One frame at time `t` (seconds): `frame[slot]`. Slots without an LED stay black.
    pub fn render(&mut self, scene: &Scene, t: f32) -> Vec<Rgb> {
        self.hits.retain(|h| t - h.t < HIT_MEMORY);
        let mut out = vec![Rgb::BLACK; self.slots];
        let master = scene.brightness.clamp(0.0, 1.0);
        for p in &self.points {
            let mut c = Color::BLACK;
            for layer in scene.layers.iter().filter(|l| l.visible && l.opacity > 0.0) {
                if let Some(m) = &layer.mask
                    && !m.contains(&p.slot) {
                        continue;
                    }
                let (top, alpha) = effects::render(&layer.effect, p, t, &self.hits);
                let a = (alpha * layer.opacity).clamp(0.0, 1.0);
                if a > 0.0 {
                    c = c.lerp(layer.blend.apply(c, top).clamp(), a);
                }
            }
            if let Some(o) = out.get_mut(p.slot as usize) {
                *o = c.scale(master).to_rgb();
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ps_core::KeyPos;

    fn layout() -> Layout {
        // 4 keys in a row, slots 0..3, plus an unlit knob; 6 slots in the table.
        let mut keys: Vec<KeyPos> = (0..4)
            .map(|i| KeyPos { id: format!("K{i}"), label: String::new(), x: i as f32, y: 0.0, w: 1.0, h: 1.0, led: Some(i), shape: "key".into() })
            .collect();
        keys.push(KeyPos { id: "Knob".into(), label: String::new(), x: 4.0, y: 0.0, w: 1.0, h: 1.0, led: None, shape: "knob".into() });
        Layout { width: 5.0, height: 1.0, led_slots: 6, keys }
    }

    fn layer(effect: Effect) -> Layer {
        Layer { id: "l".into(), name: "l".into(), visible: true, opacity: 1.0, blend: BlendMode::Normal, effect, mask: None }
    }

    const RED: Rgb = Rgb::new(255, 0, 0);
    const BLUE: Rgb = Rgb::new(0, 0, 255);

    #[test]
    fn static_fills_lit_slots_only() {
        let mut e = Engine::new(&layout());
        let f = e.render(&Scene { layers: vec![layer(Effect::Static { color: RED })], brightness: 1.0 }, 0.0);
        assert_eq!(f.len(), 6);
        assert_eq!(&f[..4], &[RED; 4]);
        assert_eq!(&f[4..], &[Rgb::BLACK; 2]);
    }

    #[test]
    fn mask_opacity_and_master_brightness() {
        let mut e = Engine::new(&layout());
        let mut top = layer(Effect::Static { color: BLUE });
        top.mask = Some([1u16, 2].into_iter().collect());
        top.opacity = 0.5;
        let scene = Scene { layers: vec![layer(Effect::Static { color: RED }), top], brightness: 1.0 };
        let f = e.render(&scene, 0.0);
        assert_eq!(f[0], RED);
        assert_eq!(f[1], Rgb::new(128, 0, 128));
        let dim = e.render(&Scene { brightness: 0.5, ..scene }, 0.0);
        assert_eq!(dim[0], Rgb::new(128, 0, 0));
    }

    #[test]
    fn hidden_layers_and_add_blend() {
        let mut e = Engine::new(&layout());
        let mut hidden = layer(Effect::Static { color: BLUE });
        hidden.visible = false;
        let mut add = layer(Effect::Static { color: Rgb::new(0, 255, 0) });
        add.blend = BlendMode::Add;
        let f = e.render(&Scene { layers: vec![layer(Effect::Static { color: RED }), hidden, add], brightness: 1.0 }, 0.0);
        assert_eq!(f[0], Rgb::new(255, 255, 0));
    }

    #[test]
    fn wave_moves_in_its_direction() {
        // Symmetric board: four keys, no knob.
        let mut l = layout();
        l.keys.pop();
        l.width = 4.0;
        let mut e = Engine::new(&l);
        let wave = |d| Scene { layers: vec![layer(Effect::Wave { colors: vec![], speed: 0.5, direction: d, width: 1.0 })], brightness: 1.0 };
        let a = e.render(&wave(Direction::Right), 0.0);
        let b = e.render(&wave(Direction::Right), 0.2);
        assert_ne!(a, b, "wave must animate");
        let l = e.render(&wave(Direction::Left), 0.0);
        assert_eq!(a[0], l[3], "left is the mirror of right");
    }

    #[test]
    fn reactive_lights_the_pressed_key_then_fades() {
        let mut e = Engine::new(&layout());
        let scene = Scene { layers: vec![layer(Effect::Reactive { color: RED, duration: 1.0 })], brightness: 1.0 };
        assert!(scene.uses_keys());
        e.hit(2, 10.0);
        let f = e.render(&scene, 10.0);
        assert_eq!(f[2], RED);
        assert_eq!(f[1], Rgb::BLACK);
        let half = e.render(&scene, 10.5);
        assert_eq!(half[2], Rgb::new(128, 0, 0));
        assert_eq!(e.render(&scene, 11.5)[2], Rgb::BLACK);
    }

    #[test]
    fn every_effect_renders_without_panicking() {
        let mut e = Engine::new(&layout());
        let c = vec![RED, BLUE];
        let all = vec![
            Effect::Static { color: RED },
            Effect::Breathing { colors: c.clone(), speed: 0.5 },
            Effect::Spectrum { speed: 0.5 },
            Effect::Wave { colors: c.clone(), speed: 0.5, direction: Direction::Out, width: 0.5 },
            Effect::Gradient { colors: c.clone(), direction: Direction::Up },
            Effect::Reactive { color: RED, duration: 0.5 },
            Effect::Ripple { color: RED, speed: 0.5, width: 0.1 },
            Effect::Starlight { colors: c.clone(), density: 0.5, speed: 0.5 },
            Effect::Fire { speed: 0.5, intensity: 1.0 },
            Effect::Wheel { colors: c.clone(), speed: 0.5, rotation: Rotation::Counterclockwise },
            Effect::Rain { colors: c.clone(), speed: 0.5, density: 0.7 },
            Effect::Snake { colors: c.clone(), speed: 0.5, length: 0.3 },
            Effect::Paint { colors: [(1u16, RED)].into_iter().collect() },
        ];
        e.hit(0, 0.0);
        for eff in all {
            let s = Scene { layers: vec![layer(eff)], brightness: 1.0 };
            for t in [0.0, 0.3, 1.7, 100.0] {
                assert_eq!(e.render(&s, t).len(), 6);
            }
        }
    }

    #[test]
    fn scene_json_round_trips() {
        let json = r##"{"layers":[{"id":"a","name":"Base","effect":{"type":"wave","colors":["#ff0000","#0000ff"],"speed":0.4,"direction":"left","width":1.0}},
            {"id":"b","name":"Keys","opacity":0.8,"blend":"screen","mask":[1,2],"effect":{"type":"reactive","color":"#ffffff","duration":0.6}}]}"##;
        let s: Scene = serde_json::from_str(json).unwrap();
        assert_eq!(s.brightness, 1.0);
        assert!(s.layers[0].visible);
        assert_eq!(s.layers[1].blend, BlendMode::Screen);
        let back: Scene = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }
}
