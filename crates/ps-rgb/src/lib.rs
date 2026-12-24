//! Peripheral Studio RGB engine.
//!
//! Device-independent: it renders a [`Scene`] (a stack of effect [`Layer`]s) onto any device
//! [`ps_core::Layout`], producing one colour per LED slot. The same frames drive the in-app preview
//! and, when enabled, the device's live output. Adapters only translate frames to their protocol.
//!
//! Firmware-rendered effects are previewed by the adapter, which builds a Scene that approximates
//! them from these software effects.

pub mod adaptive;
pub mod ambient;
pub mod calibration;
pub mod colorproc;
pub mod color;
pub mod effects;

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use ps_core::{Layout, Rgb};
use serde::{Deserialize, Serialize};

pub use adaptive::{AdaptiveProfile, AdaptiveState, Compensator, LegacyAdaptiveState, SidePanelProfile, ZoneCalibration};
pub use ambient::{AmbientParams, MonoReading, ScreenFrame};
pub use calibration::{Calibration, Corrector};
pub use color::Color;
pub use effects::{AudioParams, Direction, Effect, Hit, Interp, Keyframe, Keyframes, LedPoint, Repeat, Rotation, ScriptParams, ScriptValue, Trigger};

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
    /// Group the layer belongs to (Chroma Studio's "Add Group"), if any.
    #[serde(default)]
    pub group: Option<String>,
}

/// A folder of layers. Hiding a group hides all of its layers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    #[serde(default = "yes")]
    pub visible: bool,
    #[serde(default)]
    pub collapsed: bool,
}

/// A layer stack, bottom first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub layers: Vec<Layer>,
    /// Master brightness 0..1.
    #[serde(default = "one")]
    pub brightness: f32,
    /// Layer groups; a layer refers to one by id.
    #[serde(default)]
    pub groups: Vec<Group>,
    /// Where this device sits on a shared desk canvas (unified Chroma Studio). Effects are then
    /// computed in desk coordinates, so one wave crosses every device. `None` = the device alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<Placement>,
}

/// A device's rectangle on the desk canvas, as fractions of the desk (0..1), and the desk's
/// aspect ratio (width / height).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub aspect: f32,
}

impl Placement {
    fn sane(self) -> Option<Placement> {
        let ok = [self.x, self.y, self.w, self.h, self.aspect].iter().all(|v| v.is_finite()) && self.w > 0.0 && self.h > 0.0 && self.aspect > 0.0;
        ok.then_some(self)
    }

    /// Device-local normalised point → desk point.
    pub fn map(&self, p: &LedPoint) -> LedPoint {
        LedPoint { slot: p.slot, x: self.x + p.x * self.w, y: self.y + p.y * self.h, aspect: self.aspect, w: p.w * self.w, h: p.h * self.h }
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self { layers: Vec::new(), brightness: 1.0, groups: Vec::new(), placement: None }
    }
}

impl Scene {
    pub fn uses_keys(&self) -> bool {
        self.layers.iter().any(|l| self.shown(l) && l.effect.uses_keys())
    }

    /// Settings of the shown Ambient Awareness layers (the screens this scene needs).
    pub fn ambient_layers(&self) -> impl Iterator<Item = &AmbientParams> {
        self.layers.iter().filter(|l| self.shown(l) && l.opacity > 0.0).filter_map(|l| match &l.effect {
            Effect::Ambient(p) => Some(p),
            _ => None,
        })
    }

    /// Whether a shown Audio Meter layer needs the audio level.
    pub fn uses_audio(&self) -> bool {
        self.layers.iter().any(|l| self.shown(l) && l.opacity > 0.0 && l.effect.uses_audio())
    }

    /// Visible itself and not inside a hidden group.
    pub fn shown(&self, l: &Layer) -> bool {
        l.visible && l.group.as_ref().is_none_or(|g| self.groups.iter().find(|x| &x.id == g).is_none_or(|x| x.visible))
    }
}

/// The LEDs of a layout as normalised points: key centres and sizes as fractions of the board.
pub fn led_points(layout: &Layout) -> Vec<LedPoint> {
    let (w, h) = (layout.width.max(0.1), layout.height.max(0.1));
    layout.leds().map(|(k, slot)| LedPoint { slot, x: (k.x + k.w / 2.0) / w, y: (k.y + k.h / 2.0) / h, aspect: w / h, w: k.w / w, h: k.h / h }).collect()
}

/// Renders scenes for one device layout.
pub struct Engine {
    points: Vec<LedPoint>,
    /// Points used for rendering: `points`, or mapped onto the desk.
    placed: Vec<LedPoint>,
    placement: Option<Placement>,
    /// Single-zone white device: Ambient layers use white-area detection.
    monochrome: bool,
    slots: usize,
    hits: Vec<Hit>,
    /// Ambient layer state by layer id, with the render count it was last used at.
    ambient: HashMap<String, (ambient::AmbientState, u64)>,
    renders: u64,
    /// Loudness 0..1 for Audio Meter layers (set by the caller before rendering).
    audio: f32,
    /// Compiled community effects by layer id (recompiled when the layer's settings change).
    scripts: HashMap<String, (ScriptParams, Option<Arc<ps_fx::Program>>, u64)>,
    /// The last compile error of a community effect layer, by layer id.
    script_errors: HashMap<String, String>,
}

/// Screen frames for Ambient layers: the latest frame of the display a layer asks for.
pub type Screens<'a> = &'a dyn Fn(&AmbientParams) -> Option<Arc<ScreenFrame>>;

/// How long key presses are remembered (longest fade/ripple).
const HIT_MEMORY: f32 = 4.0;

impl Engine {
    pub fn new(layout: &Layout) -> Self {
        let points = led_points(layout);
        Self { placed: points.clone(), points, placement: None, monochrome: false, slots: layout.led_slots as usize, hits: Vec::new(), ambient: HashMap::new(), renders: 0, audio: 0.0, scripts: HashMap::new(), script_errors: HashMap::new() }
    }

    /// Loudness 0..1 of what the computer plays, for Audio Meter layers.
    pub fn set_audio(&mut self, loudness: f32) {
        self.audio = if loudness.is_finite() { loudness.clamp(0.0, 1.0) } else { 0.0 };
    }

    /// Single-zone white device (all keys share one LED slot). Ambient layers then follow white
    /// screen content ([`ambient::AmbientState::render_mono`]) instead of colours.
    pub fn set_monochrome(&mut self, on: bool) {
        if self.monochrome != on {
            self.monochrome = on;
            self.ambient.clear();
        }
    }

    fn place(&mut self, p: Option<Placement>) {
        let p = p.and_then(Placement::sane);
        if p == self.placement {
            return;
        }
        self.placement = p;
        self.placed = match p {
            Some(pl) => self.points.iter().map(|x| pl.map(x)).collect(),
            None => self.points.clone(),
        };
        // Spatial Ambient zones depend on the points.
        self.ambient.clear();
    }

    pub fn slots(&self) -> usize {
        self.slots
    }

    /// Records a key press on an LED slot at engine time `t`.
    pub fn hit(&mut self, slot: u16, t: f32) {
        if let Some(p) = self.placed.iter().find(|p| p.slot == slot) {
            self.hits.push(Hit { slot, x: p.x, y: p.y, t });
            if self.hits.len() > 256 {
                self.hits.remove(0);
            }
        }
    }

    /// One frame at time `t` (seconds): `frame[slot]`. Slots without an LED stay black.
    /// Ambient layers stay transparent (no screen frames).
    pub fn render(&mut self, scene: &Scene, t: f32) -> Vec<Rgb> {
        self.render_with(scene, t, &|_| None)
    }

    /// What the Ambient layer of a single-zone white device measured in the last render (for the
    /// live view); `None` without a shown Ambient layer or before its first frame.
    pub fn mono_reading(&self) -> Option<ambient::MonoReading> {
        if !self.monochrome {
            return None;
        }
        self.ambient.values().filter(|(_, used)| *used == self.renders).find_map(|(st, _)| st.mono_reading())
    }

    /// Compile errors of community effect layers in the last render, by layer id.
    pub fn script_errors(&self) -> &HashMap<String, String> {
        &self.script_errors
    }

    fn script(&mut self, id: &str, p: &ScriptParams, now: u64) -> Option<Arc<ps_fx::Program>> {
        if let Some((have, prog, used)) = self.scripts.get_mut(id)
            && have == p
        {
            *used = now;
            return prog.clone();
        }
        let prog = match p.compile() {
            Ok(prog) => {
                self.script_errors.remove(id);
                Some(Arc::new(prog))
            }
            Err(e) => {
                self.script_errors.insert(id.to_string(), e.to_string());
                None
            }
        };
        self.scripts.insert(id.to_string(), (p.clone(), prog.clone(), now));
        prog
    }

    /// Same as [`Engine::render`], with screen frames for Ambient Awareness layers.
    pub fn render_with(&mut self, scene: &Scene, t: f32, screens: Screens) -> Vec<Rgb> {
        self.hits.retain(|h| t - h.t < HIT_MEMORY);
        self.place(scene.placement);
        self.renders += 1;
        let now = self.renders;
        // Ambient layers are whole-frame and stateful: render them first.
        let mut amb: Vec<Option<Vec<Color>>> = vec![None; scene.layers.len()];
        for (i, l) in scene.layers.iter().enumerate() {
            if let Effect::Ambient(p) = &l.effect
                && scene.shown(l)
                && l.opacity > 0.0
            {
                let frame = screens(p);
                let (st, used) = self.ambient.entry(l.id.clone()).or_default();
                *used = now;
                amb[i] = if self.monochrome {
                    st.render_mono(p, frame.as_deref(), t).map(|v| vec![Color::new(v, v, v); self.placed.len()])
                } else {
                    // Screen mapping is per device by default (the whole display across this
                    // device); "span the desk" maps it across the desk canvas instead.
                    let pts = if p.mapping().span_desk { &self.placed } else { &self.points };
                    st.render(p, pts, frame.as_deref(), t).map(|c| c.to_vec())
                };
            }
        }
        // Community effects: compiled once per settings change.
        let mut progs: Vec<Option<Arc<ps_fx::Program>>> = vec![None; scene.layers.len()];
        for (i, l) in scene.layers.iter().enumerate() {
            if let Effect::Script(p) = &l.effect
                && scene.shown(l)
                && l.opacity > 0.0
            {
                progs[i] = self.script(&l.id, p, now);
            }
        }
        // Forget layers that have not been rendered for a while (deleted or hidden).
        if now.is_multiple_of(64) {
            self.ambient.retain(|_, (_, used)| now - *used < 300);
            self.scripts.retain(|_, (_, _, used)| now - *used < 300);
            let live: Vec<&String> = self.scripts.keys().collect();
            self.script_errors.retain(|k, _| live.contains(&k));
        }
        // Key presses as community effects see them: per LED, and the latest anywhere.
        let latest = self.hits.iter().filter(|h| h.t <= t).max_by(|a, b| a.t.total_cmp(&b.t)).copied();
        let n = self.placed.len() as f32;
        let mut out = vec![Rgb::BLACK; self.slots];
        let mut written = vec![false; self.slots];
        let master = scene.brightness.clamp(0.0, 1.0);
        for (pi, p) in self.placed.iter().enumerate() {
            let mut c = Color::BLACK;
            for (li, layer) in scene.layers.iter().enumerate().filter(|(_, l)| scene.shown(l) && l.opacity > 0.0) {
                if let Some(m) = &layer.mask
                    && !m.contains(&p.slot) {
                        continue;
                    }
                let (top, alpha) = match (&layer.effect, &amb[li]) {
                    (Effect::Ambient(_), Some(cols)) => (cols.get(pi).copied().unwrap_or(Color::BLACK), 1.0),
                    (Effect::Ambient(_), None) => (Color::BLACK, 0.0),
                    (Effect::Audio(a), _) => (a.color(self.audio), 1.0),
                    (Effect::Script(_), _) => match &progs[li] {
                        Some(prog) => {
                            let local = self.points.get(pi).unwrap_or(p);
                            let press = self.hits.iter().filter(|h| h.slot == p.slot && h.t <= t).map(|h| t - h.t).fold(1000.0f32, f32::min);
                            let inp = ps_fx::Inputs {
                                x: p.x,
                                y: p.y,
                                lx: local.x,
                                ly: local.y,
                                aspect: p.aspect,
                                t,
                                i: pi as f32,
                                n,
                                size_w: p.w,
                                size_h: p.h,
                                press,
                                hit_x: latest.map_or(0.5, |h| h.x),
                                hit_y: latest.map_or(0.5, |h| h.y),
                                hit_age: latest.map_or(1000.0, |h| t - h.t),
                                level: self.audio,
                            };
                            let (c, a) = prog.run(&inp);
                            (Color::new(c[0], c[1], c[2]), a)
                        }
                        None => (Color::BLACK, 0.0),
                    },
                    _ => effects::render(&layer.effect, p, t, &self.hits),
                };
                let a = (alpha * layer.opacity).clamp(0.0, 1.0);
                if a > 0.0 {
                    c = c.lerp(layer.blend.apply(c, top).clamp(), a);
                }
            }
            if let Some(o) = out.get_mut(p.slot as usize) {
                let v = c.scale(master).to_rgb();
                // Several keys on one LED (single-zone keyboards): the brightest wins, so a key
                // press or a spot of white anywhere lights the zone.
                let first = !std::mem::replace(&mut written[p.slot as usize], true);
                *o = if first { v } else { Rgb::new(o.r.max(v.r), o.g.max(v.g), o.b.max(v.b)) };
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ps_core::KeyPos;

    /// Regression: on the desk canvas a keyboard covering the left half of the desk showed only
    /// the left half of the display. Screen mapping is per device unless the layer spans the desk.
    #[test]
    fn desk_placement_does_not_crop_the_ambient_display() {
        use crate::ambient::{ScreenMapping, SamplingMode};
        let l = layout();
        let mut e = Engine::new(&l);
        let px: Vec<Color> = (0..80).flat_map(|_| (0..128).map(|x| if x < 64 { Color::new(1.0, 0.0, 0.0) } else { Color::new(0.0, 0.0, 1.0) })).collect();
        let frame = Arc::new(ScreenFrame::analyze(128, 80, &px, 1).unwrap());
        let screens = move |_: &AmbientParams| Some(frame.clone());
        let amb = AmbientParams { mode: SamplingMode::Spatial, saturation: 1.0, vibrance: 0.0, transition: 0.05, ..Default::default() };
        let mut scene = Scene {
            layers: vec![Layer { id: "a".into(), name: "A".into(), visible: true, opacity: 1.0, blend: BlendMode::Normal, effect: Effect::Ambient(amb.clone()), mask: None, group: None }],
            brightness: 1.0,
            groups: vec![],
            placement: Some(Placement { x: 0.0, y: 0.0, w: 0.5, h: 1.0, aspect: 2.0 }),
        };
        let f = e.render_with(&scene, 0.0, &screens);
        assert!(f[0].r > 200 && f[3].b > 200, "per-device mapping: {:?}", &f[..4]);
        // Spanning the desk keeps the old behaviour: the left half of the desk sees red only.
        let mut span = amb;
        span.mappings.insert("primary".into(), ScreenMapping { span_desk: true, ..Default::default() });
        scene.layers[0].effect = Effect::Ambient(span);
        scene.layers[0].id = "b".into();
        let f = e.render_with(&scene, 0.0, &screens);
        assert!(f[3].r > 200 && f[3].b < 40, "desk span: {:?}", &f[..4]);
    }

    fn layout() -> Layout {
        // 4 keys in a row, slots 0..3, plus an unlit knob; 6 slots in the table.
        let mut keys: Vec<KeyPos> = (0..4)
            .map(|i| KeyPos { id: format!("K{i}"), label: String::new(), x: i as f32, y: 0.0, w: 1.0, h: 1.0, led: Some(i), shape: "key".into() })
            .collect();
        keys.push(KeyPos { id: "Knob".into(), label: String::new(), x: 4.0, y: 0.0, w: 1.0, h: 1.0, led: None, shape: "knob".into() });
        Layout { width: 5.0, height: 1.0, led_slots: 6, keys, art: None, variants: Vec::new(), variant: String::new() }
    }

    fn layer(effect: Effect) -> Layer {
        Layer { id: "l".into(), name: "l".into(), visible: true, opacity: 1.0, blend: BlendMode::Normal, effect, mask: None, group: None }
    }

    const RED: Rgb = Rgb::new(255, 0, 0);
    const BLUE: Rgb = Rgb::new(0, 0, 255);

    #[test]
    fn audio_meter_follows_loudness_and_silence_is_black() {
        let mut e = Engine::new(&layout());
        let s = Scene { layers: vec![layer(Effect::Audio(AudioParams::default()))], ..Default::default() };
        assert!(s.uses_audio());
        e.set_audio(0.0);
        assert_eq!(e.render(&s, 0.0)[0], Rgb::BLACK, "silence: no light");
        e.set_audio(0.05);
        assert_eq!(e.render(&s, 0.0)[0], Rgb::BLACK, "below the floor: no light");
        e.set_audio(1.0);
        assert_eq!(e.render(&s, 0.0)[0], Rgb::new(255, 255, 255));
        e.set_audio(0.54);
        let mid = e.render(&s, 0.0)[0];
        assert!(mid.r > 100 && mid.r < 160, "{mid:?}");
        // Quiet-to-loud colours.
        let p = AudioParams { colors: vec![Rgb::new(0, 0, 255), Rgb::new(255, 0, 0)], ..Default::default() };
        let s = Scene { layers: vec![layer(Effect::Audio(p))], ..Default::default() };
        e.set_audio(1.0);
        assert_eq!(e.render(&s, 0.0)[0], Rgb::new(255, 0, 0));
        e.set_audio(f32::NAN);
        assert_eq!(e.render(&s, 0.0)[0], Rgb::BLACK);
    }

    #[test]
    fn static_fills_lit_slots_only() {
        let mut e = Engine::new(&layout());
        let f = e.render(&Scene { layers: vec![layer(Effect::Static { color: RED })], brightness: 1.0, groups: vec![], placement: None }, 0.0);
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
        let scene = Scene { layers: vec![layer(Effect::Static { color: RED }), top], brightness: 1.0, groups: vec![], placement: None };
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
        let f = e.render(&Scene { layers: vec![layer(Effect::Static { color: RED }), hidden, add], brightness: 1.0, groups: vec![], placement: None }, 0.0);
        assert_eq!(f[0], Rgb::new(255, 255, 0));
    }

    #[test]
    fn hidden_group_hides_its_layers() {
        let mut e = Engine::new(&layout());
        let mut blue = layer(Effect::Static { color: BLUE });
        blue.group = Some("g".into());
        let mut scene = Scene {
            layers: vec![layer(Effect::Static { color: RED }), blue],
            brightness: 1.0,
            groups: vec![Group { id: "g".into(), name: "G".into(), visible: true, collapsed: false }],
            placement: None,
        };
        assert_eq!(e.render(&scene, 0.0)[0], BLUE);
        scene.groups[0].visible = false;
        assert_eq!(e.render(&scene, 0.0)[0], RED);
    }

    #[test]
    fn wave_moves_in_its_direction() {
        // Symmetric board: four keys, no knob.
        let mut l = layout();
        l.keys.pop();
        l.width = 4.0;
        let mut e = Engine::new(&l);
        let wave = |d| Scene { layers: vec![layer(Effect::Wave { colors: vec![], speed: 0.5, direction: d, width: 1.0 })], brightness: 1.0, groups: vec![], placement: None };
        let a = e.render(&wave(Direction::Right), 0.0);
        let b = e.render(&wave(Direction::Right), 0.2);
        assert_ne!(a, b, "wave must animate");
        let l = e.render(&wave(Direction::Left), 0.0);
        assert_eq!(a[0], l[3], "left is the mirror of right");
    }

    #[test]
    fn reactive_lights_the_pressed_key_then_fades() {
        let mut e = Engine::new(&layout());
        let scene = Scene { layers: vec![layer(Effect::Reactive { color: RED, duration: 1.0 })], brightness: 1.0, groups: vec![], placement: None };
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
            let s = Scene { layers: vec![layer(eff)], brightness: 1.0, groups: vec![], placement: None };
            for t in [0.0, 0.3, 1.7, 100.0] {
                assert_eq!(e.render(&s, t).len(), 6);
            }
        }
    }

    #[test]
    fn single_zone_takes_the_brightest_key_and_keyframes_render() {
        // Three keys sharing slot 0, as on a single-zone keyboard.
        let keys = (0..3).map(|i| KeyPos { id: format!("k{i}"), label: String::new(), x: i as f32, y: 0.0, w: 1.0, h: 1.0, led: Some(0), shape: "key".into() }).collect();
        let l = Layout { width: 3.0, height: 1.0, led_slots: 1, keys, art: None, variants: Vec::new(), variant: String::new() };
        let mut e = Engine::new(&l);
        let paint = layer(Effect::Paint { colors: [(0u16, Rgb::new(10, 10, 10))].into_iter().collect() });
        assert_eq!(e.render(&Scene { layers: vec![paint], ..Default::default() }, 0.0).len(), 1);
        // Gradient across the keys: the zone shows the brightest.
        let g = layer(Effect::Gradient { colors: vec![Rgb::BLACK, Rgb::WHITE], direction: Direction::Right });
        let f = e.render(&Scene { layers: vec![g], ..Default::default() }, 0.0);
        assert!(f[0].r > 200, "{:?}", f[0]);
        let k = layer(Effect::Keyframes(Keyframes { trigger: Trigger::KeyPress, keys: vec![Keyframe { at: 0.0, level: 1.0 }, Keyframe { at: 1.0, level: 0.0 }], repeat: Repeat::Once, ..Default::default() }));
        let s = Scene { layers: vec![k], ..Default::default() };
        assert_eq!(e.render(&s, 1.0)[0], Rgb::WHITE, "idle shows the first keyframe");
        e.hit(0, 2.0);
        let mid = e.render(&s, 3.5)[0];
        assert!(mid.r > 100 && mid.r < 160, "{mid:?}");
    }

    #[test]
    fn monochrome_ambient_follows_white_area() {
        let keys = (0..4).map(|i| KeyPos { id: format!("k{i}"), label: String::new(), x: i as f32, y: 0.0, w: 1.0, h: 1.0, led: Some(0), shape: "key".into() }).collect();
        let l = Layout { width: 4.0, height: 1.0, led_slots: 1, keys, art: None, variants: Vec::new(), variant: String::new() };
        let mut e = Engine::new(&l);
        e.set_monochrome(true);
        let s = Scene { layers: vec![layer(Effect::Ambient(AmbientParams::default()))], ..Default::default() };
        let red = Arc::new(ScreenFrame::analyze(64, 36, &vec![Color::new(1.0, 0.0, 0.0); 64 * 36], 1).unwrap());
        assert_eq!(e.render_with(&s, 0.0, &|_| Some(red.clone()))[0], Rgb::BLACK, "saturated red: off");
        let mut e = Engine::new(&l);
        e.set_monochrome(true);
        let half: Vec<Color> = (0..36).flat_map(|_| (0..64).map(|x| if x < 32 { Color::new(1.0, 1.0, 1.0) } else { Color::BLACK })).collect();
        let half = Arc::new(ScreenFrame::analyze(64, 36, &half, 1).unwrap());
        let v = e.render_with(&s, 0.0, &|_| Some(half.clone()))[0];
        assert!((v.r as i32 - 128).abs() < 12 && v.r == v.g && v.g == v.b, "50 % white → about half: {v:?}");
    }

    #[test]
    fn placement_maps_effects_into_desk_coordinates() {
        let mut e = Engine::new(&layout());
        let wave = layer(Effect::Gradient { colors: vec![Rgb::BLACK, Rgb::WHITE], direction: Direction::Right });
        let alone = e.render(&Scene { layers: vec![wave.clone()], ..Default::default() }, 0.0);
        // Same device in the right half of a desk: the gradient starts half way.
        let placed = e.render(&Scene { layers: vec![wave], placement: Some(Placement { x: 0.5, y: 0.0, w: 0.5, h: 1.0, aspect: 4.0 }), ..Default::default() }, 0.0);
        assert!(placed[0].r > alone[0].r + 60, "{:?} vs {:?}", placed[0], alone[0]);
        assert!(placed[0].r >= 120, "{:?}", placed[0]);
    }

    #[test]
    fn pure_black_stays_rgb_0_0_0_through_the_whole_pipeline() {
        // Black screen → Ambient (max saturation, vibrance, min brightness) → compositing →
        // master brightness → calibration (strong white balance and hue edits) → 0,0,0.
        let mut e = Engine::new(&layout());
        let p = AmbientParams { saturation: 3.0, vibrance: 1.0, min_brightness: 0.5, contrast: 2.0, gamma: 0.4, intensity: 2.0, shadow_protection: 1.0, ..Default::default() };
        let scene = Scene { layers: vec![layer(Effect::Ambient(p))], brightness: 1.0, groups: vec![], placement: None };
        let black = Arc::new(ScreenFrame::analyze(64, 36, &vec![Color::BLACK; 64 * 36], 1).unwrap());
        let mut cal = Calibration::default();
        cal.white.temperature = 1.0;
        cal.white.tint = -1.0;
        cal.colors.red.saturation = 1.5;
        cal.tone = [0.3, 0.4, 0.6, 0.8, 1.0];
        let corr = cal.sanitized().compile();
        for i in 0..20 {
            let mut out = e.render_with(&scene, i as f32 * 0.05, &|_| Some(black.clone()));
            corr.apply_frame(&mut out);
            assert!(out.iter().all(|c| *c == Rgb::BLACK), "frame {i}: {out:?}");
        }
    }

    #[test]
    fn ambient_layer_composites_and_is_transparent_without_frames() {
        let mut e = Engine::new(&layout());
        let mut amb = layer(Effect::Ambient(AmbientParams { saturation: 1.0, vibrance: 0.0, ..Default::default() }));
        amb.id = "amb".into();
        amb.mask = Some([0u16, 1].into_iter().collect());
        let scene = Scene { layers: vec![layer(Effect::Static { color: RED }), amb], brightness: 1.0, groups: vec![], placement: None };
        assert_eq!(scene.ambient_layers().count(), 1);
        // No frames: the red base shows everywhere.
        assert_eq!(e.render(&scene, 0.0)[0], RED);
        // A blue screen: masked keys turn blue, the others stay red.
        let px = vec![Color::new(0.0, 0.0, 1.0); 64 * 36];
        let f = Arc::new(ScreenFrame::analyze(64, 36, &px, 1).unwrap());
        let out = e.render_with(&scene, 0.1, &|_| Some(f.clone()));
        assert_eq!(out[0], BLUE);
        assert_eq!(out[2], RED);
        // Master brightness applies after compositing.
        let dim = e.render_with(&Scene { brightness: 0.5, ..scene.clone() }, 0.2, &|_| Some(f.clone()));
        assert!(dim[0].r == 0 && dim[0].g == 0 && (127..=128).contains(&dim[0].b), "{:?}", dim[0]);
        let json = serde_json::to_string(&scene).unwrap();
        assert!(json.contains(r#""type":"ambient""#), "{json}");
        let back: Scene = serde_json::from_str(&json).unwrap();
        assert_eq!(back, scene);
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

    fn script(source: &str) -> Effect {
        Effect::Script(ScriptParams { package: None, name: "t".into(), source: source.into(), params: Default::default() })
    }

    #[test]
    fn community_effects_follow_position_keys_audio_and_the_desk() {
        let l = layout();
        let mut e = Engine::new(&l);
        // Left to right ramp.
        let f = e.render(&Scene { layers: vec![layer(script("color = rgb(x, 0, 0);"))], ..Default::default() }, 0.0);
        assert!(f[0].r < f[1].r && f[1].r < f[2].r && f[2].r < f[3].r, "{f:?}");
        // On a desk, x is the desk position: a device on the right half sees only bright reds.
        let placed = Scene { layers: vec![layer(script("color = rgb(x, 0, 0);"))], placement: Some(Placement { x: 0.5, y: 0.0, w: 0.5, h: 1.0, aspect: 2.0 }), ..Default::default() };
        assert!(e.render(&placed, 0.0)[..4].iter().all(|c| c.r >= 127), "desk position");
        let local = Scene { layers: vec![layer(script("color = rgb(lx, 0, 0);"))], ..placed.clone() };
        assert!(e.render(&local, 0.0)[0].r < 64, "device-local position");
        // Key presses: only the pressed LED lights, and it fades.
        let keys = Scene { layers: vec![layer(script("color = gray(1 - clamp(press, 0, 1));"))], ..Default::default() };
        assert!(keys.uses_keys());
        let mut e = Engine::new(&l);
        e.hit(2, 1.0);
        let f = e.render(&keys, 1.0);
        assert_eq!((f[1], f[2].r), (Rgb::BLACK, 255));
        assert!(e.render(&keys, 1.5)[2].r < 140);
        // Audio level.
        let audio = Scene { layers: vec![layer(script("color = gray(level);"))], ..Default::default() };
        assert!(audio.uses_audio());
        e.set_audio(0.5);
        assert_eq!(e.render(&audio, 0.0)[0].r, 128);
    }

    #[test]
    fn a_broken_community_effect_is_transparent_and_reported() {
        let l = layout();
        let mut e = Engine::new(&l);
        let mut bad = layer(script("color = nope;"));
        bad.id = "bad".into();
        let s = Scene { layers: vec![layer(Effect::Static { color: Rgb::new(0, 0, 255) }), bad], ..Default::default() };
        assert_eq!(e.render(&s, 0.0)[0], Rgb::new(0, 0, 255), "layers below still show");
        assert!(e.script_errors()["bad"].contains("unknown name"));
        // Alpha blends over the layers below.
        let half = Scene { layers: vec![layer(Effect::Static { color: Rgb::new(0, 0, 255) }), layer(script("color = #ff0000; alpha = 0.5;"))], ..Default::default() };
        let c = e.render(&half, 0.0)[0];
        assert!(c.r > 100 && c.b > 100, "{c:?}");
    }

    #[test]
    fn community_effect_parameters_are_read_from_the_layer() {
        let l = layout();
        let mut e = Engine::new(&l);
        let mut p = ScriptParams { package: Some("io.example.fx@1.0.0".into()), name: "Tint".into(), source: "color = tint * amount;".into(), params: Default::default() };
        p.params.insert("tint".into(), ScriptValue::Color(Rgb::new(255, 0, 0)));
        p.params.insert("amount".into(), ScriptValue::Num(0.5));
        let json = serde_json::to_string(&Effect::Script(p.clone())).unwrap();
        assert!(json.contains("\"type\":\"script\"") && json.contains("\"#ff0000\""), "{json}");
        let back: Effect = serde_json::from_str(&json).unwrap();
        assert_eq!(back, Effect::Script(p.clone()));
        assert_eq!(e.render(&Scene { layers: vec![layer(back)], ..Default::default() }, 0.0)[0], Rgb::new(128, 0, 0));
    }

}
