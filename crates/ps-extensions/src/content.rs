//! The content files of a package, and the checks each kind must pass before it is installed.
//!
//! Every kind is data. Effects are PSFX scripts (sandboxed maths, see `ps-fx`); device
//! definitions and layouts are checked by the device database with its community rules; lighting
//! and desk profiles are scenes the engine already renders.

use std::collections::{BTreeMap, BTreeSet};

use ps_core::Rgb;
use ps_rgb::{Effect, Layer, Scene, ScriptParams, ScriptValue};
use serde::{Deserialize, Serialize};

use crate::{ContentKind, Permission};

// ---- lighting-effect ----------------------------------------------------------------------------

/// `lighting-effect` content: a PSFX script and the settings it offers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectFile {
    /// `psfx/1`.
    pub format: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Path of the `.psfx` script inside the package…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    /// …or the script itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default)]
    pub params: Vec<ParamDef>,
}

/// One setting of an effect. The editor builds its controls from these.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamDef {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(flatten)]
    pub kind: ParamKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParamKind {
    Number { min: f32, max: f32, #[serde(default, skip_serializing_if = "Option::is_none")] step: Option<f32>, default: f32 },
    Color { default: Rgb },
    Palette { default: Vec<Rgb> },
    Toggle { default: bool },
    Choice { options: Vec<ChoiceOption>, default: f32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChoiceOption {
    pub value: f32,
    pub label: String,
}

impl ParamDef {
    pub fn default_value(&self) -> ScriptValue {
        match &self.kind {
            ParamKind::Number { default, .. } | ParamKind::Choice { default, .. } => ScriptValue::Num(*default),
            ParamKind::Color { default } => ScriptValue::Color(*default),
            ParamKind::Palette { default } => ScriptValue::Palette(default.clone()),
            ParamKind::Toggle { default } => ScriptValue::Bool(*default),
        }
    }
}

impl EffectFile {
    /// The script, from the file or inline. `read` reads a package file.
    pub fn script_text(&self, read: &dyn Fn(&str) -> Option<String>) -> Result<String, String> {
        match (&self.script, &self.source) {
            (Some(p), None) => read(p).ok_or_else(|| format!("script file {p} is missing")),
            (None, Some(s)) => Ok(s.clone()),
            _ => Err("give either script (a file) or source (inline), not both or neither".into()),
        }
    }

    /// A layer parameters object with every setting at its default.
    pub fn script_params(&self, source: String, package: Option<String>) -> ScriptParams {
        ScriptParams { package, name: self.name.clone(), source, params: self.params.iter().map(|p| (p.id.clone(), p.default_value())).collect() }
    }
}

fn check_params(defs: &[ParamDef], e: &mut Vec<String>) {
    let mut ids = BTreeSet::new();
    for p in defs {
        if !ids.insert(p.id.clone()) {
            e.push(format!("parameter {} is declared twice", p.id));
        }
        if p.label.trim().is_empty() || p.label.len() > 40 {
            e.push(format!("parameter {}: label must be 1 to 40 characters", p.id));
        }
        match &p.kind {
            ParamKind::Number { min, max, step, default } => {
                if !(min.is_finite() && max.is_finite() && min < max) {
                    e.push(format!("parameter {}: min must be below max", p.id));
                } else if !(*min..=*max).contains(default) {
                    e.push(format!("parameter {}: default {default} is outside {min}..{max}", p.id));
                }
                if step.is_some_and(|s| !(s > 0.0 && s.is_finite())) {
                    e.push(format!("parameter {}: step must be positive", p.id));
                }
            }
            ParamKind::Palette { default } => {
                if default.is_empty() || default.len() > ps_fx::LIMITS.palette_colors {
                    e.push(format!("parameter {}: a palette has 1 to {} colours", p.id, ps_fx::LIMITS.palette_colors));
                }
            }
            ParamKind::Choice { options, default } => {
                if options.len() < 2 {
                    e.push(format!("parameter {}: a choice needs at least two options", p.id));
                }
                if !options.iter().any(|o| o.value == *default) {
                    e.push(format!("parameter {}: default is not one of the options", p.id));
                }
            }
            ParamKind::Color { .. } | ParamKind::Toggle { .. } => {}
        }
    }
}

/// What a scene or effect reads, as the permissions it must declare.
fn needs(uses_keys: bool, uses_audio: bool, uses_screen: bool) -> BTreeSet<Permission> {
    let mut s = BTreeSet::new();
    if uses_keys {
        s.insert(Permission::KeyPresses);
    }
    if uses_audio {
        s.insert(Permission::AudioCapture);
    }
    if uses_screen {
        s.insert(Permission::ScreenCapture);
    }
    s
}

/// Checks an effect file; returns the permissions its script needs.
pub fn check_effect(text: &str, read: &dyn Fn(&str) -> Option<String>) -> Result<(EffectFile, String, BTreeSet<Permission>), Vec<String>> {
    let f: EffectFile = serde_json::from_str(text).map_err(|x| vec![format!("not a valid effect file: {x}")])?;
    let mut e = Vec::new();
    if f.format != ps_fx::FORMAT {
        e.push(format!("format must be {:?}", ps_fx::FORMAT));
    }
    if f.name.trim().is_empty() || f.name.len() > 60 {
        e.push("name must be 1 to 60 characters".into());
    }
    check_params(&f.params, &mut e);
    let src = match f.script_text(read) {
        Ok(s) => s,
        Err(x) => {
            e.push(x);
            return Err(e);
        }
    };
    if !e.is_empty() {
        return Err(e);
    }
    let sp = f.script_params(src.clone(), None);
    match sp.compile() {
        Ok(p) => Ok((f, src, needs(p.uses_keys, p.uses_audio, false))),
        Err(x) => Err(vec![format!("script: {x}")]),
    }
}

// ---- lighting-profile and desk-profile ----------------------------------------------------------

/// `lighting-profile` content: a device-independent Studio scene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileFile {
    pub format: u32,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub scene: Scene,
}

/// Where a kind of device sits in a desk profile, as fractions-free desk units.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeskSlot {
    /// `keyboard`, `mouse`, `mousepad`, `laptop` or `other`.
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default)]
    pub label: String,
}

/// `desk-profile` content: shared layers and where each kind of device sits, so one effect runs
/// across keyboard, mouse, mousepad and laptop as one picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeskFile {
    pub format: u32,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub width: f32,
    pub height: f32,
    #[serde(default = "one")]
    pub brightness: f32,
    pub layers: Vec<Layer>,
    pub slots: Vec<DeskSlot>,
}

fn one() -> f32 {
    1.0
}

pub const DESK_KINDS: &[&str] = &["keyboard", "mouse", "mousepad", "laptop", "other"];

fn check_layers(layers: &[Layer], e: &mut Vec<String>) -> BTreeSet<Permission> {
    let mut perms = BTreeSet::new();
    if layers.is_empty() || layers.len() > 32 {
        e.push("a profile has 1 to 32 layers".into());
    }
    let mut ids = BTreeSet::new();
    for l in layers {
        if !ids.insert(&l.id) {
            e.push(format!("layer id {} appears twice", l.id));
        }
        if l.mask.is_some() {
            e.push(format!("layer {}: masks select LEDs of one device model; community profiles must work on every device", l.name));
        }
        if !(0.0..=1.0).contains(&l.opacity) {
            e.push(format!("layer {}: opacity must be 0 to 1", l.name));
        }
        match &l.effect {
            Effect::Paint { .. } => e.push(format!("layer {}: hand-painted LEDs belong to one device model", l.name)),
            Effect::Script(s) => match s.compile() {
                Ok(p) => perms.extend(needs(p.uses_keys, p.uses_audio, false)),
                Err(x) => e.push(format!("layer {}: script: {x}", l.name)),
            },
            fx => perms.extend(needs(fx.uses_keys(), fx.uses_audio(), fx.uses_screen())),
        }
    }
    perms
}

pub fn check_profile(text: &str) -> Result<(ProfileFile, BTreeSet<Permission>), Vec<String>> {
    let f: ProfileFile = serde_json::from_str(text).map_err(|x| vec![format!("not a valid lighting profile: {x}")])?;
    let mut e = Vec::new();
    if f.format != 1 {
        e.push("format must be 1".into());
    }
    if f.name.trim().is_empty() || f.name.len() > 60 {
        e.push("name must be 1 to 60 characters".into());
    }
    if f.scene.placement.is_some() {
        e.push("a lighting profile has no desk placement (use a desk profile)".into());
    }
    let perms = check_layers(&f.scene.layers, &mut e);
    if e.is_empty() { Ok((f, perms)) } else { Err(e) }
}

pub fn check_desk(text: &str) -> Result<(DeskFile, BTreeSet<Permission>), Vec<String>> {
    let f: DeskFile = serde_json::from_str(text).map_err(|x| vec![format!("not a valid desk profile: {x}")])?;
    let mut e = Vec::new();
    if f.format != 1 {
        e.push("format must be 1".into());
    }
    if f.name.trim().is_empty() || f.name.len() > 60 {
        e.push("name must be 1 to 60 characters".into());
    }
    if !(10.0..=1000.0).contains(&f.width) || !(10.0..=1000.0).contains(&f.height) {
        e.push("desk width and height must be 10 to 1000 units".into());
    }
    if f.slots.is_empty() || f.slots.len() > 12 {
        e.push("a desk profile places 1 to 12 devices".into());
    }
    for s in &f.slots {
        if !DESK_KINDS.contains(&s.kind.as_str()) {
            e.push(format!("slot kind {:?} must be one of {}", s.kind, DESK_KINDS.join(", ")));
        }
        let inside = s.w > 0.0 && s.h > 0.0 && s.x >= 0.0 && s.y >= 0.0 && s.x + s.w <= f.width + 0.01 && s.y + s.h <= f.height + 0.01;
        if !inside {
            e.push(format!("slot {} lies outside the desk", if s.label.is_empty() { &s.kind } else { &s.label }));
        }
    }
    let perms = check_layers(&f.layers, &mut e);
    if e.is_empty() { Ok((f, perms)) } else { Err(e) }
}

// ---- whole package ------------------------------------------------------------------------------

/// What a package's contents need and provide, found while checking it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ContentSummary {
    /// Permissions the content needs (the manifest must declare them).
    pub needs: BTreeSet<Permission>,
    /// Device definition ids it adds and device ids it draws layouts for.
    pub definitions: Vec<String>,
    pub layouts: Vec<String>,
    /// Effect, profile and desk names.
    pub effects: Vec<String>,
    pub profiles: Vec<String>,
    pub desks: Vec<String>,
}

/// Content kinds this build installs.
pub fn supported(kind: ContentKind) -> bool {
    matches!(kind, ContentKind::DeviceDefinition | ContentKind::DeviceLayout | ContentKind::LightingEffect | ContentKind::LightingProfile | ContentKind::DeskProfile)
}

/// Checks every content file of a package. `read` returns a package file's text.
pub fn check_contents(m: &crate::Manifest, read: &dyn Fn(&str) -> Option<String>) -> Result<ContentSummary, Vec<String>> {
    let mut e = Vec::new();
    let mut s = ContentSummary::default();
    let mut own_defs: BTreeMap<String, ps_devices::Definition> = BTreeMap::new();
    // Definitions first, so a layout in the same package can draw a device the package adds.
    let mut order: Vec<&crate::Content> = m.contents.iter().collect();
    order.sort_by_key(|c| c.kind != ContentKind::DeviceDefinition);
    for c in order {
        if !supported(c.kind) {
            e.push(format!("{}: {:?} content is not supported by this version of Peripheral Studio", c.path, c.kind));
            continue;
        }
        let Some(text) = read(&c.path) else {
            e.push(format!("{}: file missing", c.path));
            continue;
        };
        let at = |v: Vec<String>| v.into_iter().map(|x| format!("{}: {x}", c.path)).collect::<Vec<_>>();
        match c.kind {
            ContentKind::DeviceDefinition => match ps_devices::parse_external(&text) {
                Ok(d) => {
                    let matched = d.usb.iter().all(|u| m.devices.iter().any(|x| x.vid.eq_ignore_ascii_case(&u.vid) && x.pid.eq_ignore_ascii_case(&u.pid)));
                    if !matched {
                        e.push(format!("{}: list every USB id of the definition in the manifest's devices", c.path));
                    }
                    s.definitions.push(d.id.clone());
                    own_defs.insert(d.id.clone(), d);
                }
                Err(x) => e.push(format!("{}: {x}", c.path)),
            },
            ContentKind::DeviceLayout => match serde_json::from_str::<ps_devices::LayoutPackage>(&text) {
                Ok(l) => match own_defs.get(&l.device).or_else(|| ps_devices::get(&l.device)) {
                    Some(base) => match ps_devices::apply_layout(base, &l) {
                        Ok(_) => s.layouts.push(l.device.clone()),
                        Err(x) => e.push(format!("{}: {x}", c.path)),
                    },
                    None => e.push(format!("{}: no device with id {:?} (built in or in this package)", c.path, l.device)),
                },
                Err(x) => e.push(format!("{}: not a valid layout: {x}", c.path)),
            },
            ContentKind::LightingEffect => match check_effect(&text, read) {
                Ok((f, _, needs)) => {
                    s.needs.extend(needs);
                    s.effects.push(f.name);
                }
                Err(x) => e.extend(at(x)),
            },
            ContentKind::LightingProfile => match check_profile(&text) {
                Ok((f, needs)) => {
                    s.needs.extend(needs);
                    s.profiles.push(f.name);
                }
                Err(x) => e.extend(at(x)),
            },
            ContentKind::DeskProfile => match check_desk(&text) {
                Ok((f, needs)) => {
                    s.needs.extend(needs);
                    s.desks.push(f.name);
                }
                Err(x) => e.extend(at(x)),
            },
            _ => unreachable!(),
        }
    }
    let declared: BTreeSet<Permission> = m.permissions.iter().copied().collect();
    for p in s.needs.difference(&declared) {
        e.push(format!("the content needs the {} permission; declare it in permissions", p.label()));
    }
    if e.is_empty() { Ok(s) } else { Err(e) }
}
