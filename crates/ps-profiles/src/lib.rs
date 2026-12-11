//! Local lighting profiles (brief §14): JSON files under the user's app-data folder. No account,
//! no network. One folder per adapter; one file per profile; `active.json` names the active one.
//!
//! A profile holds the adapter's own hardware settings (opaque JSON the adapter validates, e.g.
//! `aula_f75::lighting::HardwareLighting`), a device-independent Studio scene, and which is in use.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use ps_rgb::Scene;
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

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProfileLighting {
    #[serde(default)]
    pub source: LightingSource,
    /// The adapter's own hardware settings (opaque here; the adapter validates them).
    #[serde(default)]
    pub hardware: Option<serde_json::Value>,
    #[serde(default)]
    pub studio: Option<Scene>,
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
            lighting: ProfileLighting { source: LightingSource::Studio, hardware: None, studio: Some(Scene::default()) },
        }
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
