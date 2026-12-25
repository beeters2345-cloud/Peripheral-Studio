//! Saved button profiles of one physical mouse, and turning a profile into bindings.
//!
//! A profile lists only the buttons the owner changed. A button it does not mention goes back to
//! what the mouse had before Peripheral Studio first touched it ([`Original`]), so leaving a
//! profile leaves nothing behind. `Action::Default` is the factory assignment, which can differ.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::action::{Action, Binding, Layer, MouseButton, TRIGGER_KEYS};
use crate::protocol::Stages;
use crate::registry::{Model, Panel};
use crate::session::{Entry, OnBoard, Original};

pub const FORMAT: u32 = 1;

pub type Assignments = BTreeMap<Layer, BTreeMap<u8, Action>>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ButtonProfile {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub modified: u64,
    #[serde(default)]
    pub layers: Assignments,
    /// Programs (file names such as `game.exe`) this profile is used for while they are in front.
    #[serde(default)]
    pub apps: Vec<String>,
}

impl ButtonProfile {
    pub fn get(&self, layer: Layer, button: u8) -> Option<&Action> {
        self.layers.get(&layer)?.get(&button)
    }

    pub fn set(&mut self, layer: Layer, button: u8, a: Option<Action>) {
        let l = self.layers.entry(layer).or_default();
        match a {
            Some(a) => drop(l.insert(button, a)),
            None => drop(l.remove(&button)),
        }
    }

    fn entries(&self) -> impl Iterator<Item = (Layer, u8, &Action)> {
        self.layers.iter().flat_map(|(l, m)| m.iter().map(|(b, a)| (*l, *b, a)))
    }
}

/// Everything kept about one mouse's buttons and on-board settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Buttons {
    pub format: u32,
    pub model: String,
    pub active: Option<String>,
    pub profiles: Vec<ButtonProfile>,
    /// The side plate the owner chose, used when the mouse does not report one.
    pub panel: Option<Panel>,
    /// Also store assignments in the mouse's memory, so they work without this app.
    pub onboard: bool,
    /// Buttons this app changed, which a profile without them has to put back.
    pub touched: BTreeSet<(u8, Layer)>,
    /// The mouse before the first change.
    pub original: Option<Original>,
}

/// A question for the owner before an apply goes ahead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Caution {
    pub code: &'static str,
    pub text: String,
}

/// A program a trigger key stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trigger {
    pub usage: u8,
    pub path: String,
    pub args: String,
}

#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub entries: Vec<Entry>,
    pub triggers: Vec<Trigger>,
}

impl Buttons {
    pub fn profile(&self, id: &str) -> Option<&ButtonProfile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn active_profile(&self) -> Option<&ButtonProfile> {
        self.profile(self.active.as_deref()?)
    }

    /// The profile for the program in front, else the active one.
    pub fn profile_for(&self, exe: Option<&str>) -> Option<&ButtonProfile> {
        exe.and_then(|e| self.profiles.iter().find(|p| p.apps.iter().any(|a| a.eq_ignore_ascii_case(e)))).or_else(|| self.active_profile())
    }

    pub fn has_app_rules(&self) -> bool {
        self.profiles.iter().any(|p| !p.apps.is_empty())
    }

    /// Adds or replaces a profile. An empty id makes a new one.
    pub fn save(&mut self, mut p: ButtonProfile, model: &Model, max_dpi: u32) -> Result<ButtonProfile, String> {
        p.name = p.name.trim().chars().take(60).collect();
        if p.name.is_empty() {
            return Err("Give the profile a name.".into());
        }
        p.apps = p.apps.iter().map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect();
        if let Some(a) = p.apps.iter().find(|a| a.contains(['\\', '/'])) {
            return Err(format!("Use the program's file name only, without its folder: {a}"));
        }
        if let Some(other) = self.profiles.iter().find(|o| o.id != p.id && o.apps.iter().any(|a| p.apps.iter().any(|b| a.eq_ignore_ascii_case(b)))) {
            return Err(format!("\"{}\" is already used for one of these programs.", other.name));
        }
        for m in p.layers.values_mut() {
            m.retain(|b, _| model.control(*b).is_some());
        }
        check(&p, model, max_dpi)?;
        p.modified = now();
        if p.id.is_empty() {
            p.id = ps_profiles::new_id();
        }
        match self.profiles.iter_mut().find(|o| o.id == p.id) {
            Some(o) => *o = p.clone(),
            None => self.profiles.push(p.clone()),
        }
        Ok(p)
    }

    pub fn duplicate(&mut self, id: &str) -> Result<ButtonProfile, String> {
        let mut p = self.profile(id).ok_or("That profile does not exist.")?.clone();
        p.id = ps_profiles::new_id();
        p.name = format!("{} copy", p.name).chars().take(60).collect();
        // Two profiles cannot answer to one program.
        p.apps.clear();
        self.profiles.push(p.clone());
        Ok(p)
    }

    pub fn delete(&mut self, id: &str) {
        self.profiles.retain(|p| p.id != id);
        if self.active.as_deref() == Some(id) {
            self.active = None;
        }
    }

    fn found(&self, button: u8, layer: Layer) -> Option<Binding> {
        self.original.as_ref()?.entries.iter().find(|e| e.button == button && e.layer == layer).map(|e| e.binding)
    }

    /// What a button does under `p`.
    pub fn effective(&self, p: Option<&ButtonProfile>, model: &Model, button: u8, layer: Layer) -> Option<Action> {
        match p.and_then(|p| p.get(layer, button)) {
            Some(Action::Default) => model.factory(button).or_else(|| self.found(button, layer)).map(Action::decode),
            Some(a) => Some(a.clone()),
            None => self.found(button, layer).or_else(|| model.factory(button)).map(Action::decode),
        }
    }

    /// The bindings that make the mouse behave like `p` (`None`: as it was found).
    pub fn plan(&self, p: Option<&ButtonProfile>, model: &Model, max_dpi: u32) -> Result<Plan, String> {
        let mut plan = Plan::default();
        let mut wanted: BTreeMap<(u8, Layer), Binding> = BTreeMap::new();
        for (button, layer) in &self.touched {
            if let Some(b) = self.found(*button, *layer).or_else(|| model.factory(*button)) {
                wanted.insert((*button, *layer), b);
            }
        }
        if let Some(p) = p {
            check(p, model, max_dpi)?;
            let mut keys = TRIGGER_KEYS;
            for (layer, button, a) in p.entries() {
                let b = match a {
                    Action::Default => model.factory(button).or_else(|| self.found(button, layer)).ok_or_else(|| {
                        format!("The factory assignment of \"{}\" is not known for this mouse.", model.control(button).map_or("this button", |c| c.label.as_str()))
                    })?,
                    Action::Launch { path, args } => {
                        let usage = keys.next().ok_or("A profile can open at most 12 programs.")?;
                        plan.triggers.push(Trigger { usage, path: path.clone(), args: args.clone() });
                        Binding::new(0x02, [0, usage, 0, 0, 0])
                    }
                    a => a.encode().ok_or("This assignment cannot be stored.")?,
                };
                wanted.insert((button, layer), b);
                // The button that holds the layer must do so on both, or letting go is missed.
                if *a == Action::SecondaryLayer && layer == Layer::Standard {
                    wanted.insert((button, Layer::Secondary), b);
                }
            }
        }
        plan.entries = wanted.into_iter().map(|((button, layer), binding)| Entry { button, layer, binding }).collect();
        Ok(plan)
    }

    /// Things the owner should know before `p` is applied.
    pub fn cautions(&self, p: &ButtonProfile, model: &Model) -> Vec<Caution> {
        let mut out = Vec::new();
        let left = Action::Mouse { button: MouseButton::Left };
        if self.effective(Some(p), model, 0x01, Layer::Standard).is_some_and(|a| a != left) {
            out.push(Caution { code: "left_click", text: "The left button will no longer click. Another button does, but it is easy to lose control this way.".into() });
        }
        let holds = model.controls.iter().any(|c| self.effective(Some(p), model, c.id, Layer::Standard) == Some(Action::SecondaryLayer));
        if !holds && p.layers.get(&Layer::Secondary).is_some_and(|m| !m.is_empty()) {
            out.push(Caution { code: "layer", text: "No button switches to the second layer, so its assignments cannot be reached.".into() });
        }
        out
    }

    /// Refuses a profile that leaves no button for the left click. A side plate can be taken off,
    /// so its buttons do not count.
    pub fn guard(&self, p: &ButtonProfile, model: &Model) -> Result<(), String> {
        let left = Action::Mouse { button: MouseButton::Left };
        let ok = model.controls.iter().filter(|c| c.panel.is_none() && !matches!(c.id, 0x09 | 0x0A)).any(|c| self.effective(Some(p), model, c.id, Layer::Standard).as_ref() == Some(&left));
        if ok { Ok(()) } else { Err("One button on the mouse itself must stay the left click. Assign it to another button first.".into()) }
    }
}

fn check(p: &ButtonProfile, model: &Model, max_dpi: u32) -> Result<(), String> {
    for (_, button, a) in p.entries() {
        let label = model.control(button).map_or("Button", |c| c.label.as_str());
        a.validate(max_dpi).map_err(|e| format!("{label}: {e}"))?;
        match a {
            Action::Raw { .. } => return Err(format!("{label}: assignments made by other software can be kept, but not copied into a profile.")),
            Action::ScrollMode if !model.controls.iter().any(|c| c.key == "scroll_mode") => return Err(format!("{label}: this mouse has one scroll mode only.")),
            _ => {}
        }
    }
    Ok(())
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Wanted on-board settings with exceptions per connection.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wanted {
    #[serde(flatten)]
    pub all: OnBoard,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub only: BTreeMap<String, OnBoard>,
}

impl Wanted {
    pub fn on(&self, connection: &str) -> OnBoard {
        let o = self.only.get(connection).cloned().unwrap_or_default();
        OnBoard {
            stages: o.stages.or_else(|| self.all.stages.clone()),
            polling: o.polling.or(self.all.polling),
            sleep: o.sleep.or(self.all.sleep),
            low_battery: o.low_battery.or(self.all.low_battery),
        }
    }

    pub fn check(&self, max_dpi: u32) -> Result<(), String> {
        for s in std::iter::once(&self.all).chain(self.only.values()) {
            s.stages.as_ref().map_or(Ok(()), |x: &Stages| x.check(max_dpi))?;
            if s.polling.is_some_and(|h| razer_chroma::protocol::poll_code(h).is_none()) {
                return Err("That polling rate is not available here.".into());
            }
            if s.sleep.is_some_and(|v| !crate::protocol::SLEEP_SECONDS.contains(&v)) {
                return Err("The mouse can sleep after 1 to 15 minutes.".into());
            }
            if s.low_battery.is_some_and(|v| !crate::protocol::LOW_BATTERY_PERCENT.contains(&v)) {
                return Err("The low battery level must be between 5 and 25 %.".into());
            }
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Export {
    format: u32,
    kind: String,
    model: String,
    profile: ButtonProfile,
}

const KIND: &str = "peripheral-studio-buttons";

/// Files of one physical device: `<root>/<device uuid>/buttons.json` and `settings.json`.
pub struct ButtonStore {
    root: PathBuf,
}

impl ButtonStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn dir(&self, uuid: &str) -> Result<PathBuf, String> {
        if uuid.is_empty() || !uuid.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err("invalid device id".into());
        }
        Ok(self.root.join(uuid))
    }

    /// Reads a file; a damaged one is set aside, never overwritten.
    fn read<T: serde::de::DeserializeOwned + Default>(&self, path: &Path) -> T {
        let Ok(b) = std::fs::read(path) else { return T::default() };
        serde_json::from_slice(&b).unwrap_or_else(|_| {
            let _ = std::fs::copy(path, path.with_extension("damaged.json"));
            T::default()
        })
    }

    pub fn load(&self, uuid: &str, model: &str) -> Result<Buttons, String> {
        let mut b: Buttons = self.read(&self.dir(uuid)?.join("buttons.json"));
        if b.format > FORMAT {
            return Err("These button profiles were saved by a newer version of Peripheral Studio.".into());
        }
        b.format = FORMAT;
        if b.model.is_empty() {
            b.model = model.to_string();
        }
        Ok(b)
    }

    pub fn save(&self, uuid: &str, b: &Buttons) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(b).map_err(|e| e.to_string())?;
        ps_profiles::write_atomic(&self.dir(uuid)?.join("buttons.json"), &json).map_err(|e| e.to_string())
    }

    pub fn wanted(&self, uuid: &str) -> Result<Wanted, String> {
        Ok(self.read(&self.dir(uuid)?.join("settings.json")))
    }

    pub fn save_wanted(&self, uuid: &str, w: &Wanted) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(w).map_err(|e| e.to_string())?;
        ps_profiles::write_atomic(&self.dir(uuid)?.join("settings.json"), &json).map_err(|e| e.to_string())
    }

    pub fn export(&self, b: &Buttons, id: &str, to: &Path) -> Result<(), String> {
        let profile = b.profile(id).ok_or("That profile does not exist.")?.clone();
        let e = Export { format: FORMAT, kind: KIND.into(), model: b.model.clone(), profile };
        ps_profiles::write_atomic(to, &serde_json::to_vec_pretty(&e).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }

    /// Imports a profile as a new one. From another model, only the buttons both have are kept.
    /// Programs a stranger's file would open are dropped: the owner chooses those.
    /// Returns the profile and how many assignments were left out.
    pub fn import(&self, b: &mut Buttons, model: &Model, max_dpi: u32, from: &Path) -> Result<(ButtonProfile, usize), String> {
        if std::fs::metadata(from).map_err(|e| e.to_string())?.len() > 1 << 20 {
            return Err("That file is too large to be a button profile.".into());
        }
        let raw = std::fs::read(from).map_err(|e| e.to_string())?;
        let e: Export = serde_json::from_slice(&raw).map_err(|_| "That is not a Peripheral Studio button profile.".to_string())?;
        if e.kind != KIND {
            return Err("That is not a Peripheral Studio button profile.".into());
        }
        if e.format > FORMAT {
            return Err("That profile was made by a newer version of Peripheral Studio.".into());
        }
        let mut p = e.profile;
        let before = p.entries().count();
        for m in p.layers.values_mut() {
            m.retain(|id, a| model.control(*id).is_some() && !matches!(a, Action::Raw { .. } | Action::Launch { .. }) && a.validate(max_dpi).is_ok() && (*a != Action::ScrollMode || model.controls.iter().any(|c| c.key == "scroll_mode")));
        }
        let dropped = before - p.entries().count();
        p.id = String::new();
        p.apps.clear();
        Ok((b.save(p, model, max_dpi)?, dropped))
    }
}
