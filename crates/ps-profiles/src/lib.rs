//! Local lighting profiles (brief §14): JSON files under the user's app-data folder. No account,
//! no network. One folder per adapter; one file per profile; `active.json` names the active one.
//!
//! A profile holds the adapter's own hardware settings (opaque JSON the adapter validates, e.g.
//! `aula_f75::lighting::HardwareLighting`), a device-independent Studio scene, and which is in use.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ps_rgb::{AdaptiveState, Calibration, Scene};
use serde::{Deserialize, Serialize};

/// Which of a profile's lighting setups is in use.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightingSource {
    /// Settings stored in the device and rendered by its firmware.
    #[default]
    Hardware,
    /// Software layers rendered by Peripheral Studio and streamed while it runs.
    Studio,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileLighting {
    #[serde(default)]
    pub source: LightingSource,
    /// The adapter's own hardware settings (opaque here; the adapter validates them).
    #[serde(default)]
    pub hardware: Option<serde_json::Value>,
    #[serde(default)]
    pub studio: Option<Scene>,
    /// Synapse's BRIGHTNESS toggle: `false` switches the lighting off without losing the effect.
    #[serde(default = "lights_on_default")]
    pub lights_on: bool,
    /// Synapse's SWITCH OFF LIGHTING card (handled by Peripheral Studio while it runs).
    #[serde(default)]
    pub switch_off: SwitchOff,
}

fn lights_on_default() -> bool {
    true
}

impl Default for ProfileLighting {
    fn default() -> Self {
        Self { source: LightingSource::default(), hardware: None, studio: None, lights_on: true, switch_off: SwitchOff::default() }
    }
}

/// When Peripheral Studio turns the lighting off by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchOff {
    #[serde(default)]
    pub display_off: bool,
    #[serde(default)]
    pub idle: bool,
    /// 1..=15, as in Synapse.
    #[serde(default = "idle_minutes_default")]
    pub idle_minutes: u8,
    /// Battery rules (laptops): apply while the computer runs on battery.
    #[serde(default)]
    pub battery: bool,
    /// Brightness cap on battery, percent (0..=100).
    #[serde(default = "battery_brightness_default")]
    pub battery_brightness: u8,
    /// Shorter idle timeout on battery, minutes (1..=15); used when `battery` is on.
    #[serde(default = "battery_idle_default")]
    pub battery_idle_minutes: u8,
}

fn battery_brightness_default() -> u8 {
    50
}

fn battery_idle_default() -> u8 {
    1
}

fn idle_minutes_default() -> u8 {
    5
}

impl Default for SwitchOff {
    fn default() -> Self {
        Self {
            display_off: false,
            idle: false,
            idle_minutes: idle_minutes_default(),
            battery: false,
            battery_brightness: battery_brightness_default(),
            battery_idle_minutes: battery_idle_default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LightingProfile {
    pub id: String,
    pub name: String,
    pub adapter: String,
    /// Seconds since the Unix epoch.
    pub modified: u64,
    pub lighting: ProfileLighting,
}

/// File format version, written into exports.
pub const FORMAT: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
struct Export {
    format: u32,
    app: String,
    profile: LightingProfile,
}

#[derive(Debug)]
pub struct ProfileError(pub String);

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ProfileError {}

type Result<T> = std::result::Result<T, ProfileError>;

fn err<E: std::fmt::Display>(ctx: &str) -> impl Fn(E) -> ProfileError + '_ {
    move |e| ProfileError(format!("{ctx}: {e}"))
}

pub struct ProfileStore {
    root: PathBuf,
}

impl ProfileStore {
    /// `root` is e.g. `%APPDATA%\PeripheralStudio\profiles`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The default location: `%APPDATA%\PeripheralStudio\profiles` (or `$HOME/.config/...`).
    pub fn default_root() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("PeripheralStudio").join("profiles")
    }

    fn dir(&self, adapter: &str) -> Result<PathBuf> {
        if adapter.is_empty() || !adapter.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(ProfileError(format!("invalid adapter id {adapter:?}")));
        }
        Ok(self.root.join("lighting").join(adapter))
    }

    fn file(&self, adapter: &str, id: &str) -> Result<PathBuf> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(ProfileError(format!("invalid profile id {id:?}")));
        }
        Ok(self.dir(adapter)?.join(format!("{id}.json")))
    }

    pub fn list(&self, adapter: &str) -> Result<Vec<LightingProfile>> {
        let dir = self.dir(adapter)?;
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir(&dir) else { return Ok(out) };
        for e in rd.flatten() {
            let path = e.path();
            if path.extension().and_then(|x| x.to_str()) != Some("json") || path.file_stem().and_then(|x| x.to_str()) == Some("active") {
                continue;
            }
            match std::fs::read(&path).map_err(err("read")).and_then(|b| serde_json::from_slice::<LightingProfile>(&b).map_err(err("parse"))) {
                Ok(p) => out.push(p),
                Err(e) => eprintln!("skipping profile {}: {e}", path.display()),
            }
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.id.cmp(&b.id)));
        Ok(out)
    }

    pub fn get(&self, adapter: &str, id: &str) -> Result<LightingProfile> {
        let b = std::fs::read(self.file(adapter, id)?).map_err(err("read profile"))?;
        serde_json::from_slice(&b).map_err(err("parse profile"))
    }

    /// Creates or replaces a profile. An empty id creates a new one. Returns the stored profile.
    pub fn save(&self, mut p: LightingProfile) -> Result<LightingProfile> {
        p.name = clean_name(&p.name)?;
        if p.id.is_empty() {
            p.id = new_id();
        }
        p.modified = now();
        let path = self.file(&p.adapter, &p.id)?;
        write_atomic(&path, &serde_json::to_vec_pretty(&p).expect("profile json"))?;
        Ok(p)
    }

    pub fn delete(&self, adapter: &str, id: &str) -> Result<()> {
        std::fs::remove_file(self.file(adapter, id)?).map_err(err("delete profile"))?;
        if self.active(adapter)?.as_deref() == Some(id) {
            let _ = std::fs::remove_file(self.dir(adapter)?.join("active.json"));
        }
        Ok(())
    }

    pub fn duplicate(&self, adapter: &str, id: &str) -> Result<LightingProfile> {
        let mut p = self.get(adapter, id)?;
        p.id = String::new();
        p.name = format!("{} copy", p.name);
        self.save(p)
    }

    pub fn rename(&self, adapter: &str, id: &str, name: &str) -> Result<LightingProfile> {
        let mut p = self.get(adapter, id)?;
        p.name = name.to_string();
        self.save(p)
    }

    // ---- desk configurations (unified Chroma Studio) ----
    // A desk is stored as the app sends it (layers, device placement); only `id`, `name` and
    // `modified` are interpreted here, so the format can grow without a migration.

    fn desk_file(&self, id: &str) -> Result<PathBuf> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(ProfileError(format!("invalid desk id {id:?}")));
        }
        Ok(self.root.join("desks").join(format!("{id}.json")))
    }

    pub fn desks(&self) -> Result<Vec<serde_json::Value>> {
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir(self.root.join("desks")) else { return Ok(out) };
        for e in rd.flatten() {
            let path = e.path();
            if path.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            match std::fs::read(&path).map_err(err("read")).and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).map_err(err("parse"))) {
                Ok(v) if v.is_object() => out.push(v),
                Ok(_) => eprintln!("skipping desk {}: not an object", path.display()),
                Err(e) => eprintln!("skipping desk {}: {e}", path.display()),
            }
        }
        out.sort_by_key(|v| v["name"].as_str().unwrap_or("").to_lowercase());
        Ok(out)
    }

    /// Creates or replaces a desk; an empty id creates a new one. Returns the stored desk.
    pub fn save_desk(&self, mut desk: serde_json::Value) -> Result<serde_json::Value> {
        let obj = desk.as_object_mut().ok_or_else(|| ProfileError("a desk must be an object".into()))?;
        let name = clean_name(obj.get("name").and_then(|n| n.as_str()).unwrap_or(""))?;
        let id = match obj.get("id").and_then(|i| i.as_str()) {
            Some(i) if !i.is_empty() => i.to_string(),
            _ => new_id(),
        };
        obj.insert("name".into(), name.into());
        obj.insert("id".into(), id.clone().into());
        obj.insert("modified".into(), now().into());
        let path = self.desk_file(&id)?;
        write_atomic(&path, &serde_json::to_vec_pretty(&desk).expect("desk json"))?;
        Ok(desk)
    }

    pub fn delete_desk(&self, id: &str) -> Result<()> {
        std::fs::remove_file(self.desk_file(id)?).map_err(err("delete desk"))
    }

    pub fn active(&self, adapter: &str) -> Result<Option<String>> {
        let path = self.dir(adapter)?.join("active.json");
        let Ok(b) = std::fs::read(&path) else { return Ok(None) };
        let v: serde_json::Value = serde_json::from_slice(&b).map_err(err("parse active.json"))?;
        Ok(v["active"].as_str().map(String::from).filter(|id| self.file(adapter, id).map(|f| f.exists()).unwrap_or(false)))
    }

    pub fn set_active(&self, adapter: &str, id: Option<&str>) -> Result<()> {
        let path = self.dir(adapter)?.join("active.json");
        match id {
            Some(id) => {
                self.get(adapter, id)?;
                write_atomic(&path, serde_json::json!({ "active": id }).to_string().as_bytes())
            }
            None => {
                let _ = std::fs::remove_file(path);
                Ok(())
            }
        }
    }

    pub fn export(&self, adapter: &str, id: &str, to: &Path) -> Result<()> {
        let e = Export { format: FORMAT, app: "Peripheral Studio".into(), profile: self.get(adapter, id)? };
        write_atomic(to, &serde_json::to_vec_pretty(&e).expect("export json"))
    }

    /// Imports a profile file as a new profile for `adapter`. Refuses files made for another device.
    pub fn import(&self, adapter: &str, from: &Path) -> Result<LightingProfile> {
        let b = std::fs::read(from).map_err(err("read import"))?;
        let e: Export = serde_json::from_slice(&b).map_err(err("not a Peripheral Studio profile"))?;
        if e.format > FORMAT {
            return Err(ProfileError(format!("profile format {} is newer than this app supports", e.format)));
        }
        if e.profile.adapter != adapter {
            return Err(ProfileError(format!("this profile is for {}, not {adapter}", e.profile.adapter)));
        }
        let mut p = e.profile;
        p.id = String::new();
        self.save(p)
    }
}

/// A saved keyboard colour calibration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CalibrationPreset {
    /// Empty when the UI creates a preset; the store assigns one.
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub modified: u64,
    pub calibration: Calibration,
}

/// A device model's calibration presets and which one is applied. Starts empty: there are no
/// built-in presets.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CalibrationState {
    /// Calibration is applied only when enabled and a preset is active.
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub presets: Vec<CalibrationPreset>,
}

impl CalibrationState {
    /// The calibration to apply, if any.
    pub fn applied(&self) -> Option<Calibration> {
        if !self.enabled {
            return None;
        }
        let id = self.active.as_deref()?;
        self.presets.iter().find(|p| p.id == id).map(|p| p.calibration.sanitized())
    }
}

impl ProfileStore {
    fn calibration_file(&self, adapter: &str) -> Result<PathBuf> {
        self.dir(adapter)?;
        Ok(self.root.join("calibration").join(format!("{adapter}.json")))
    }

    /// The adapter's calibration presets (empty when none were saved).
    pub fn calibration(&self, adapter: &str) -> Result<CalibrationState> {
        let path = self.calibration_file(adapter)?;
        let Ok(b) = std::fs::read(&path) else { return Ok(CalibrationState::default()) };
        let mut s: CalibrationState = serde_json::from_slice(&b).map_err(err("parse calibration"))?;
        for p in &mut s.presets {
            p.calibration = p.calibration.sanitized();
        }
        Ok(s)
    }

    /// Replaces the adapter's calibration state: names are cleaned, new presets get ids, values
    /// are clamped, and an `active` id that names no preset is cleared. Returns what was stored.
    pub fn save_calibration(&self, adapter: &str, mut s: CalibrationState) -> Result<CalibrationState> {
        let path = self.calibration_file(adapter)?;
        let t = now();
        let mut seen = std::collections::HashSet::new();
        for p in &mut s.presets {
            p.name = clean_name(&p.name)?;
            if p.id.is_empty() || !p.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') || !seen.insert(p.id.clone()) {
                p.id = new_id();
                seen.insert(p.id.clone());
            }
            if p.modified == 0 {
                p.modified = t;
            }
            p.calibration = p.calibration.sanitized();
        }
        if s.active.as_ref().is_some_and(|a| !s.presets.iter().any(|p| &p.id == a)) {
            s.active = None;
        }
        write_atomic(&path, &serde_json::to_vec_pretty(&s).expect("calibration json"))?;
        Ok(s)
    }

    fn adaptive_file(&self, adapter: &str) -> Result<PathBuf> {
        self.dir(adapter)?;
        Ok(self.root.join("calibration").join(format!("{adapter}.adaptive.json")))
    }

    /// The adapter's adaptive hardware compensation profiles (empty when none were saved). A
    /// file that cannot be parsed is reported, never silently replaced.
    pub fn adaptive(&self, adapter: &str) -> Result<AdaptiveState> {
        let path = self.adaptive_file(adapter)?;
        let Ok(b) = std::fs::read(&path) else { return Ok(AdaptiveState::default()) };
        let v: serde_json::Value = serde_json::from_slice(&b).map_err(err("parse adaptive calibration"))?;
        let s = if v.get("version").is_none() {
            // Written before zones were chosen explicitly: keep every value, apply to no zone
            // until the owner assigns it. The original file is kept next to it, untouched.
            let old: ps_rgb::LegacyAdaptiveState = serde_json::from_value(v).map_err(err("parse adaptive calibration"))?;
            let backup = path.with_extension("v1-backup.json");
            if !backup.exists() {
                write_atomic(&backup, &b)?;
            }
            old.migrate()
        } else {
            serde_json::from_value(v).map_err(err("parse adaptive calibration"))?
        };
        Ok(s.sanitized())
    }

    /// Replaces the adapter's adaptive state: names cleaned, new profiles get ids, values
    /// clamped, a dangling `active` id cleared. Returns what was stored.
    pub fn save_adaptive(&self, adapter: &str, mut s: AdaptiveState) -> Result<AdaptiveState> {
        let path = self.adaptive_file(adapter)?;
        let t = now();
        let mut seen = std::collections::HashSet::new();
        for p in &mut s.profiles {
            p.name = clean_name(&p.name)?;
            if p.id.is_empty() || !p.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') || !seen.insert(p.id.clone()) {
                p.id = new_id();
                seen.insert(p.id.clone());
            }
            if p.modified == 0 {
                p.modified = t;
            }
        }
        let mut s = s.sanitized();
        if s.active.as_ref().is_some_and(|a| !s.profiles.iter().any(|p| &p.id == a)) {
            s.active = None;
        }
        write_atomic(&path, &serde_json::to_vec_pretty(&s).expect("adaptive json"))?;
        Ok(s)
    }
}

fn clean_name(n: &str) -> Result<String> {
    let n: String = n.trim().chars().filter(|c| !c.is_control()).take(60).collect();
    if n.is_empty() {
        return Err(ProfileError("a profile needs a name".into()));
    }
    Ok(n)
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn new_id() -> String {
    static N: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{:x}-{:x}", nanos as u64, N.fetch_add(1, Ordering::Relaxed))
}

fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(err("create profile folder"))?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data).map_err(err("write"))?;
    std::fs::rename(&tmp, path).map_err(err("replace"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn desks_round_trip_and_reject_bad_ids() {
        let dir = std::env::temp_dir().join(format!("ps-desk-test-{}", std::process::id()));
        let store = super::ProfileStore::new(&dir);
        let saved = store.save_desk(serde_json::json!({ "id": "", "name": "  My desk ", "layers": [], "devices": [{ "device": "x" }] })).unwrap();
        let id = saved["id"].as_str().unwrap().to_string();
        assert_eq!(saved["name"], "My desk");
        let all = store.desks().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0]["devices"][0]["device"], "x");
        assert!(store.save_desk(serde_json::json!({ "id": "../evil", "name": "x" })).is_err());
        assert!(store.save_desk(serde_json::json!(["not", "an", "object"])).is_err());
        store.delete_desk(&id).unwrap();
        assert!(store.desks().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    use super::*;

    fn store(tag: &str) -> (ProfileStore, PathBuf) {
        let d = std::env::temp_dir().join(format!("ps-profiles-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        (ProfileStore::new(&d), d)
    }

    fn profile(name: &str) -> LightingProfile {
        LightingProfile {
            id: String::new(),
            name: name.into(),
            adapter: "aula-f75".into(),
            modified: 0,
            lighting: ProfileLighting { source: LightingSource::Studio, studio: Some(Scene::default()), ..Default::default() },
        }
    }

    #[test]
    fn adaptive_profiles_persist_per_adapter() {
        use ps_rgb::{SidePanelProfile, ZoneCalibration};
        let (s, d) = store("adaptive");
        assert!(s.adaptive("razer-naga-pro").unwrap().profiles.is_empty());
        let mut zone = ZoneCalibration::new(2);
        zone.points[0].max = 0.4;
        zone.margin = 5.0; // clamped
        let prof = SidePanelProfile { name: "  12-button plate ".into(), zones: vec![zone, ZoneCalibration::new(0)], ..Default::default() };
        let names = [(2u16, "Thumb panel".to_string())].into_iter().collect();
        let saved = s.save_adaptive("razer-naga-pro", AdaptiveState { enabled: true, active: Some("missing".into()), profiles: vec![prof], zone_names: names, ..Default::default() }).unwrap();
        assert_eq!(saved.active, None, "dangling active id cleared");
        assert_eq!(saved.profiles[0].name, "12-button plate");
        let mut st = saved.clone();
        st.active = Some(st.profiles[0].id.clone());
        s.save_adaptive("razer-naga-pro", st).unwrap();
        let again = ProfileStore::new(&d).adaptive("razer-naga-pro").unwrap();
        assert_eq!(again.zone_names.get(&2).map(String::as_str), Some("Thumb panel"));
        let applied = again.applied().unwrap();
        let z2 = applied.zone(2).unwrap();
        assert_eq!(z2.points[0].max, 0.4);
        assert_eq!(z2.margin, ps_rgb::adaptive::MAX_MARGIN);
        assert_eq!(applied.zone(0).unwrap().points[0].max, 1.0, "zone 0 keeps its own settings");
        assert!(applied.zone(1).is_none());
        assert!(s.adaptive("aula-f75").unwrap().profiles.is_empty(), "other devices unaffected");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn legacy_adaptive_file_is_migrated_kept_and_applies_nowhere() {
        let (s, d) = store("adaptive-legacy");
        let dir = d.join("calibration");
        std::fs::create_dir_all(&dir).unwrap();
        // The format written by the 2026-12-15 build: one calibration per profile with zone slots.
        let old = r#"{"enabled":true,"active":"p1","profiles":[{"id":"p1","name":"Third panel","modified":5,"zones":[0,1,2],"margin":0.1,"points":[{"id":"red","name":"Red","hue":0,"saturation":1,"max":0.35,"channels":[1,1,1],"status":"faulty","builtin":true}]}]}"#;
        std::fs::write(dir.join("razer-naga-pro.adaptive.json"), old).unwrap();
        let st = s.adaptive("razer-naga-pro").unwrap();
        let p = &st.profiles[0];
        assert!(p.zones.is_empty(), "requires an explicit zone");
        let pend = p.pending.as_ref().unwrap();
        assert_eq!(pend.former_zones, vec![0, 1, 2]);
        assert_eq!(pend.points.iter().find(|x| x.id == "red").unwrap().max, 0.35);
        assert!(st.applied().unwrap().compile().is_identity());
        assert_eq!(std::fs::read_to_string(dir.join("razer-naga-pro.adaptive.v1-backup.json")).unwrap(), old, "original kept");
        // Saving writes the new format; reading it again does not migrate twice.
        s.save_adaptive("razer-naga-pro", st.clone()).unwrap();
        let again = s.adaptive("razer-naga-pro").unwrap();
        assert_eq!(again.profiles[0].pending, st.profiles[0].pending);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn calibration_starts_empty_and_persists() {
        let (s, d) = store("calibration");
        let empty = s.calibration("aula-f75").unwrap();
        assert!(empty.presets.is_empty() && empty.applied().is_none());
        let mut cal = Calibration::default();
        cal.white.blue = 0.7;
        cal.white.red = 7.0; // clamped on save
        let state = CalibrationState {
            enabled: true,
            active: None,
            presets: vec![CalibrationPreset { id: String::new(), name: "  Desk  ".into(), modified: 0, calibration: cal }],
        };
        let mut saved = s.save_calibration("aula-f75", state).unwrap();
        assert_eq!(saved.presets[0].name, "Desk");
        assert!(!saved.presets[0].id.is_empty());
        assert!(saved.applied().is_none(), "no active preset yet");
        saved.active = Some(saved.presets[0].id.clone());
        s.save_calibration("aula-f75", saved.clone()).unwrap();
        // A new store on the same folder (app restart) reads it back.
        let again = ProfileStore::new(&d).calibration("aula-f75").unwrap();
        let applied = again.applied().unwrap();
        assert_eq!((applied.white.blue, applied.white.red), (0.7, 1.0));
        // Disabled keeps the presets but applies nothing; other adapters are unaffected.
        let mut off = again.clone();
        off.enabled = false;
        assert!(off.applied().is_none());
        assert!(s.calibration("razer-naga-pro").unwrap().presets.is_empty());
        // An active id that names no preset is cleared.
        let mut bad = again;
        bad.active = Some("nope".into());
        assert!(s.save_calibration("aula-f75", bad).unwrap().active.is_none());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn save_list_activate_duplicate_rename_delete() {
        let (s, d) = store("crud");
        let a = s.save(profile("Work")).unwrap();
        let b = s.save(profile("  Gaming  ")).unwrap();
        assert_eq!(b.name, "Gaming");
        assert_ne!(a.id, b.id);
        let names: Vec<_> = s.list("aula-f75").unwrap().into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["Gaming", "Work"]);

        s.set_active("aula-f75", Some(&a.id)).unwrap();
        assert_eq!(s.active("aula-f75").unwrap(), Some(a.id.clone()));

        let c = s.duplicate("aula-f75", &a.id).unwrap();
        assert_eq!(c.name, "Work copy");
        let r = s.rename("aula-f75", &c.id, "Night").unwrap();
        assert_eq!(s.get("aula-f75", &c.id).unwrap().name, "Night");
        assert_eq!(r.id, c.id);

        s.delete("aula-f75", &a.id).unwrap();
        assert_eq!(s.active("aula-f75").unwrap(), None);
        assert_eq!(s.list("aula-f75").unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn export_import_round_trip_and_device_check() {
        let (s, d) = store("io");
        let a = s.save(profile("Share me")).unwrap();
        let f = d.join("share.json");
        s.export("aula-f75", &a.id, &f).unwrap();
        let b = s.import("aula-f75", &f).unwrap();
        assert_ne!(a.id, b.id);
        assert_eq!(a.lighting, b.lighting);
        assert!(s.import("razer-naga-pro", &f).is_err(), "profile for another device must be refused");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ids_and_names_are_sanitised() {
        let (s, d) = store("bad");
        assert!(s.get("aula-f75", "../evil").is_err());
        assert!(s.list("../x").is_err());
        assert!(s.save(profile("   ")).is_err());
        let _ = std::fs::remove_dir_all(d);
    }
}
