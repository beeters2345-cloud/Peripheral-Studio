//! The package manager: installs, updates, rolls back, disables and removes community packages.
//!
//! Packages live in `<root>/<id>/<version>/`, outside the program folder, so app updates keep
//! them. `<root>/state.json` records which version of each package is active, whether it is
//! enabled, which permissions the user approved and whether the registry revoked it.
//!
//! An install never half-happens: files are checked (size, paths, types, SHA-256 against the
//! registry), the manifest and every content file are validated, and only then is the package
//! written to a staging folder and renamed into place. A failed or interrupted install leaves the
//! previous version active and untouched.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::content::{self, ContentSummary};
use crate::{MANIFEST_FILE, Manifest, Permission, safe_relative};

/// Limits on a package's files.
pub const MAX_FILES: usize = 64;
pub const MAX_FILE_BYTES: usize = 512 * 1024;
pub const MAX_PACKAGE_BYTES: usize = 4 * 1024 * 1024;
/// File types a package may contain: data, scripts in the sandboxed effect language, text and
/// raster images. Nothing executable.
pub const ALLOWED_EXTENSIONS: &[&str] = &["json", "psfx", "md", "txt", "png", "jpg", "jpeg", "webp"];
/// Versions kept per package for rollback (the active one plus older ones).
pub const KEEP_VERSIONS: usize = 3;
const STATE_FILE: &str = "state.json";

/// Where a package came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The community registry (files verified against its checksums).
    #[default]
    Registry,
    /// A local folder (development; labelled as such everywhere).
    Development,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageState {
    pub active: String,
    pub enabled: bool,
    /// Installed versions, oldest first.
    pub versions: Vec<String>,
    /// Permissions the user approved.
    #[serde(default)]
    pub granted: BTreeSet<Permission>,
    #[serde(default)]
    pub source: Source,
    /// Set when the registry revokes the package: it is not loaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked: Option<String>,
    /// Seconds since the Unix epoch.
    #[serde(default)]
    pub installed: u64,
    #[serde(default)]
    pub updated: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub packages: BTreeMap<String, PackageState>,
}

/// A file handed to [`Store::install`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileIn {
    pub path: String,
    pub data: Vec<u8>,
}

/// What the registry says a file must be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Expected {
    pub path: String,
    pub sha256: String,
    pub size: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct InstallRequest {
    pub files: Vec<FileIn>,
    /// Registry checksums; required for registry installs.
    #[serde(default)]
    pub expected: Option<Vec<Expected>>,
    /// The id and version the registry listed (must match the manifest).
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    /// Permissions the user approved in this install dialog.
    #[serde(default)]
    pub approve: BTreeSet<Permission>,
    #[serde(default)]
    pub source: Source,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InstallError {
    /// The package breaks the rules (each line says what and how to fix it).
    Invalid { problems: Vec<String> },
    /// The package asks for permissions the user has not approved.
    NeedsPermissions { permissions: Vec<Permission> },
    /// Packages it depends on are missing or too old.
    MissingDependencies { dependencies: BTreeMap<String, String> },
    /// The disk refused.
    Io { message: String },
}

impl std::fmt::Display for InstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InstallError::Invalid { problems } => write!(f, "{}", problems.join("; ")),
            InstallError::NeedsPermissions { permissions } => {
                write!(f, "needs approval for: {}", permissions.iter().map(|p| p.label()).collect::<Vec<_>>().join(", "))
            }
            InstallError::MissingDependencies { dependencies } => {
                write!(f, "needs {}", dependencies.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", "))
            }
            InstallError::Io { message } => write!(f, "{message}"),
        }
    }
}

fn io(e: impl std::fmt::Display) -> InstallError {
    InstallError::Io { message: e.to_string() }
}

/// An installed package as the app shows it.
#[derive(Debug, Clone, Serialize)]
pub struct PackageView {
    pub id: String,
    pub state: PackageState,
    pub manifest: Option<Manifest>,
    pub dir: PathBuf,
    /// Why it is not loaded (invalid, revoked, disabled dependency …), if it is not.
    pub problem: Option<String>,
    /// Whether its content is in use now.
    pub active: bool,
    pub summary: Option<ContentSummary>,
}

/// A community effect, as the effect picker lists it.
#[derive(Debug, Clone, Serialize)]
pub struct EffectEntry {
    pub package: String,
    pub version: String,
    pub path: String,
    pub name: String,
    pub description: String,
    pub params: Vec<content::ParamDef>,
    pub source: String,
    pub needs: Vec<Permission>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileEntry<T> {
    pub package: String,
    pub version: String,
    pub path: String,
    pub file: T,
}

pub fn sha256_hex(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Checks the files of a package without installing it (also the developer "Validate" action).
pub fn check_files(files: &[FileIn], expected: Option<&[Expected]>, app_version: &str, platform: &str) -> Result<(Manifest, ContentSummary), InstallError> {
    let mut e = Vec::new();
    if files.len() > MAX_FILES {
        e.push(format!("a package has at most {MAX_FILES} files"));
    }
    let total: usize = files.iter().map(|f| f.data.len()).sum();
    if total > MAX_PACKAGE_BYTES {
        e.push(format!("a package is at most {} MB", MAX_PACKAGE_BYTES / 1024 / 1024));
    }
    let mut paths = BTreeSet::new();
    for f in files {
        if !safe_relative(&f.path) {
            e.push(format!("{}: paths must be relative, with / and no ..", f.path));
        }
        if !paths.insert(f.path.to_ascii_lowercase()) {
            e.push(format!("{}: appears twice", f.path));
        }
        let ext = f.path.rsplit_once('.').map(|(_, x)| x.to_ascii_lowercase()).unwrap_or_default();
        if !ALLOWED_EXTENSIONS.contains(&ext.as_str()) {
            e.push(format!("{}: .{ext} files are not allowed (allowed: {})", f.path, ALLOWED_EXTENSIONS.join(", ")));
        }
        if f.data.len() > MAX_FILE_BYTES {
            e.push(format!("{}: larger than {} KB", f.path, MAX_FILE_BYTES / 1024));
        }
        // Executables in disguise (PE / ELF / Mach-O / scripts with a shebang).
        let d = &f.data;
        if d.starts_with(b"MZ") || d.starts_with(b"\x7fELF") || d.starts_with(&[0xCF, 0xFA, 0xED, 0xFE]) || d.starts_with(b"#!") {
            e.push(format!("{}: looks like an executable", f.path));
        }
        let text = matches!(ext.as_str(), "json" | "psfx" | "md" | "txt");
        if text && std::str::from_utf8(d).is_err() {
            e.push(format!("{}: text files must be UTF-8", f.path));
        }
    }
    if let Some(exp) = expected {
        let listed: BTreeMap<&str, &Expected> = exp.iter().map(|x| (x.path.as_str(), x)).collect();
        for f in files {
            match listed.get(f.path.as_str()) {
                None => e.push(format!("{}: not listed in the registry", f.path)),
                Some(x) if x.size != f.data.len() || !sha256_hex(&f.data).eq_ignore_ascii_case(x.sha256.trim()) => {
                    e.push(format!("{}: does not match the registry's checksum (corrupted or altered download)", f.path))
                }
                Some(_) => {}
            }
        }
        for x in exp {
            if !files.iter().any(|f| f.path == x.path) {
                e.push(format!("{}: missing from the download", x.path));
            }
        }
    }
    if !e.is_empty() {
        return Err(InstallError::Invalid { problems: e });
    }
    let read = |p: &str| files.iter().find(|f| f.path == p).and_then(|f| String::from_utf8(f.data.clone()).ok());
    let Some(text) = read(MANIFEST_FILE) else { return Err(InstallError::Invalid { problems: vec![format!("{MANIFEST_FILE} is missing")] }) };
    let m = Manifest::parse(&text).map_err(|x| InstallError::Invalid { problems: x.0 })?;
    m.validate(app_version, platform).map_err(|x| InstallError::Invalid { problems: x.0 })?;
    let summary = content::check_contents(&m, &read).map_err(|problems| InstallError::Invalid { problems })?;
    Ok((m, summary))
}

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn state(&self) -> State {
        std::fs::read(self.root.join(STATE_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn save(&self, s: &State) -> Result<(), InstallError> {
        std::fs::create_dir_all(&self.root).map_err(io)?;
        let tmp = self.root.join(format!("{STATE_FILE}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(s).expect("state json")).map_err(io)?;
        std::fs::rename(&tmp, self.root.join(STATE_FILE)).map_err(io)
    }

    fn dir(&self, id: &str, version: &str) -> PathBuf {
        self.root.join(id).join(version)
    }

    /// Reads every file of an installed version (export, and the developer view).
    pub fn read_files(&self, id: &str, version: &str) -> Result<Vec<FileIn>, InstallError> {
        let base = self.dir(id, version);
        let mut out = Vec::new();
        let mut stack = vec![base.clone()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).map_err(io)?.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Ok(rel) = p.strip_prefix(&base) {
                    let rel = rel.to_string_lossy().replace('\\', "/");
                    out.push(FileIn { path: rel, data: std::fs::read(&p).map_err(io)? });
                }
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// Installs (or updates to) a version. It becomes the active version and is enabled.
    pub fn install(&self, req: InstallRequest, app_version: &str, platform: &str) -> Result<PackageView, InstallError> {
        if req.source == Source::Registry && req.expected.is_none() {
            return Err(InstallError::Invalid { problems: vec!["registry installs need the registry's checksums".into()] });
        }
        let (m, _) = check_files(&req.files, req.expected.as_deref(), app_version, platform)?;
        let mut e = Vec::new();
        if req.id.as_ref().is_some_and(|i| *i != m.id) || req.version.as_ref().is_some_and(|v| *v != m.version) {
            e.push(format!("the download is {} {}, not what the registry listed", m.id, m.version));
        }
        if !e.is_empty() {
            return Err(InstallError::Invalid { problems: e });
        }
        let mut state = self.state();
        // Dependencies must be installed, enabled and new enough.
        let mut missing = BTreeMap::new();
        for (dep, want) in &m.dependencies {
            let ok = state.packages.get(dep).filter(|p| p.enabled && p.revoked.is_none()).is_some_and(|p| {
                VersionReq::parse(want).ok().zip(Version::parse(&p.active).ok()).is_some_and(|(r, v)| r.matches(&v))
            });
            if !ok {
                missing.insert(dep.clone(), want.clone());
            }
        }
        if !missing.is_empty() {
            return Err(InstallError::MissingDependencies { dependencies: missing });
        }
        // New permissions need the user's approval: an update never gains them silently.
        let granted: BTreeSet<Permission> = state.packages.get(&m.id).map(|p| p.granted.clone()).unwrap_or_default();
        let lacking: Vec<Permission> = m.permissions.iter().copied().filter(|p| !granted.contains(p) && !req.approve.contains(p)).collect();
        if !lacking.is_empty() {
            return Err(InstallError::NeedsPermissions { permissions: lacking });
        }
        // Stage, then rename into place.
        let final_dir = self.dir(&m.id, &m.version);
        let staging = self.root.join(format!(".staging-{}-{}-{}", m.id, m.version, std::process::id()));
        let _ = std::fs::remove_dir_all(&staging);
        let write = || -> Result<(), InstallError> {
            for f in &req.files {
                let p = staging.join(&f.path);
                if let Some(parent) = p.parent() {
                    std::fs::create_dir_all(parent).map_err(io)?;
                }
                std::fs::write(&p, &f.data).map_err(io)?;
            }
            if final_dir.exists() {
                std::fs::remove_dir_all(&final_dir).map_err(io)?;
            }
            std::fs::create_dir_all(final_dir.parent().expect("id folder")).map_err(io)?;
            std::fs::rename(&staging, &final_dir).map_err(io)
        };
        if let Err(x) = write() {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(x);
        }
        let t = now();
        let entry = state.packages.entry(m.id.clone()).or_insert_with(|| PackageState {
            active: m.version.clone(),
            enabled: true,
            versions: Vec::new(),
            granted: BTreeSet::new(),
            source: req.source,
            revoked: None,
            installed: t,
            updated: t,
        });
        entry.versions.retain(|v| *v != m.version);
        entry.versions.push(m.version.clone());
        entry.versions.sort_by(|a, b| Version::parse(a).ok().cmp(&Version::parse(b).ok()));
        entry.active = m.version.clone();
        entry.enabled = true;
        entry.source = req.source;
        entry.updated = t;
        entry.granted.extend(m.permissions.iter().copied());
        // Keep the newest few versions for rollback.
        while entry.versions.len() > KEEP_VERSIONS {
            let old = entry.versions.remove(0);
            let _ = std::fs::remove_dir_all(self.dir(&m.id, &old));
        }
        self.save(&state)?;
        self.view(&m.id, app_version, platform).ok_or_else(|| io("installed package not found"))
    }

    /// Makes an installed version the active one (rollback or restore).
    pub fn activate(&self, id: &str, version: &str) -> Result<(), InstallError> {
        let mut s = self.state();
        let p = s.packages.get_mut(id).ok_or_else(|| io(format!("{id} is not installed")))?;
        if !p.versions.iter().any(|v| v == version) || !self.dir(id, version).join(MANIFEST_FILE).is_file() {
            return Err(io(format!("{id} {version} is not installed")));
        }
        p.active = version.into();
        p.updated = now();
        self.save(&s)
    }

    pub fn set_enabled(&self, id: &str, on: bool) -> Result<(), InstallError> {
        let mut s = self.state();
        let p = s.packages.get_mut(id).ok_or_else(|| io(format!("{id} is not installed")))?;
        p.enabled = on;
        self.save(&s)
    }

    /// Removes every installed version of a package.
    pub fn uninstall(&self, id: &str) -> Result<(), InstallError> {
        if !crate::valid_id(id) {
            return Err(io("invalid package id"));
        }
        let mut s = self.state();
        if s.packages.remove(id).is_none() && !self.root.join(id).exists() {
            return Err(io(format!("{id} is not installed")));
        }
        let _ = std::fs::remove_dir_all(self.root.join(id));
        self.save(&s)
    }

    /// Applies the registry's revocations (id → reason). Revoked packages stop loading; ones the
    /// registry no longer revokes load again.
    pub fn set_revoked(&self, revoked: &BTreeMap<String, String>) -> Result<bool, InstallError> {
        let mut s = self.state();
        let mut changed = false;
        for (id, p) in s.packages.iter_mut() {
            if p.source != Source::Registry {
                continue;
            }
            let r = revoked.get(id).cloned();
            if p.revoked != r {
                p.revoked = r;
                changed = true;
            }
        }
        if changed {
            self.save(&s)?;
        }
        Ok(changed)
    }

    fn view(&self, id: &str, app_version: &str, platform: &str) -> Option<PackageView> {
        let state = self.state();
        let st = state.packages.get(id)?.clone();
        let dir = self.dir(id, &st.active);
        let files = self.read_files(id, &st.active).unwrap_or_default();
        let checked = check_files(&files, None, app_version, platform);
        let (manifest, summary, mut problem) = match checked {
            Ok((m, s)) => (Some(m), Some(s), None),
            Err(e) => {
                let m = files.iter().find(|f| f.path == MANIFEST_FILE).and_then(|f| Manifest::parse(&String::from_utf8_lossy(&f.data)).ok());
                (m, None, Some(e.to_string()))
            }
        };
        if problem.is_none() && manifest.as_ref().is_some_and(|m| m.id != id || m.version != st.active) {
            problem = Some("folder does not match the manifest's id and version".into());
        }
        if problem.is_none()
            && let Some(m) = &manifest
            && let Some(p) = m.permissions.iter().find(|p| !st.granted.contains(p))
        {
            problem = Some(format!("the {} permission was never approved", p.label()));
        }
        if problem.is_none()
            && let Some(r) = &st.revoked
        {
            problem = Some(format!("revoked by the community registry: {r}"));
        }
        let active = problem.is_none() && st.enabled;
        Some(PackageView { id: id.into(), state: st, manifest, dir, problem, active, summary })
    }

    /// Every installed package. Dependencies of loaded packages must themselves be loaded.
    pub fn list(&self, app_version: &str, platform: &str) -> Vec<PackageView> {
        let ids: Vec<String> = self.state().packages.keys().cloned().collect();
        let mut v: Vec<PackageView> = ids.iter().filter_map(|id| self.view(id, app_version, platform)).collect();
        // A package whose dependency is not loaded does not load either (repeat for chains).
        loop {
            let on: BTreeMap<String, String> = v.iter().filter(|p| p.active).map(|p| (p.id.clone(), p.state.active.clone())).collect();
            let mut changed = false;
            for p in v.iter_mut().filter(|p| p.active) {
                let Some(m) = &p.manifest else { continue };
                if let Some((dep, want)) = m.dependencies.iter().find(|(dep, want)| {
                    !on.get(*dep).is_some_and(|have| VersionReq::parse(want).ok().zip(Version::parse(have).ok()).is_some_and(|(r, v)| r.matches(&v)))
                }) {
                    p.active = false;
                    p.problem = Some(format!("needs {dep} {want}, which is not installed and enabled"));
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        v
    }

    /// Text of a file of an installed version.
    pub fn read_text(&self, id: &str, version: &str, path: &str) -> Option<String> {
        if !safe_relative(path) {
            return None;
        }
        std::fs::read_to_string(self.dir(id, version).join(path)).ok()
    }

    fn contents_of<'a>(&self, views: &'a [PackageView], kind: crate::ContentKind) -> Vec<(&'a PackageView, &'a Manifest, String, String)> {
        let mut out = Vec::new();
        for v in views.iter().filter(|v| v.active) {
            let Some(m) = &v.manifest else { continue };
            for c in m.contents.iter().filter(|c| c.kind == kind) {
                if let Some(text) = self.read_text(&v.id, &v.state.active, &c.path) {
                    out.push((v, m, c.path.clone(), text));
                }
            }
        }
        out
    }

    /// Device definitions to overlay on the built-in database: new devices from active packages,
    /// then devices redrawn by community layouts. Conflicts are reported, never merged silently.
    pub fn device_overlay(&self, views: &[PackageView]) -> (Vec<ps_devices::Definition>, Vec<String>) {
        let mut defs: Vec<(String, ps_devices::Definition)> = Vec::new();
        let mut problems = Vec::new();
        for (v, _, path, text) in self.contents_of(views, crate::ContentKind::DeviceDefinition) {
            match ps_devices::parse_external(&text) {
                Ok(d) => {
                    if let Some((other, _)) = defs.iter().find(|(_, x)| x.id == d.id) {
                        problems.push(format!("{} ({path}): device id {} is already provided by {other}", v.id, d.id));
                        continue;
                    }
                    let clash = defs.iter().find(|(_, x)| x.usb.iter().any(|a| d.usb.iter().any(|b| a.ids() == b.ids() && !(a.generic && b.generic))));
                    if let Some((other, x)) = clash {
                        problems.push(format!("{} ({path}): USB ids of {} are already used by {} from {other}", v.id, d.id, x.id));
                        continue;
                    }
                    defs.push((v.id.clone(), d));
                }
                Err(e) => problems.push(format!("{} ({path}): {e}", v.id)),
            }
        }
        for (v, _, path, text) in self.contents_of(views, crate::ContentKind::DeviceLayout) {
            let Ok(l) = serde_json::from_str::<ps_devices::LayoutPackage>(&text) else {
                problems.push(format!("{} ({path}): not a valid layout", v.id));
                continue;
            };
            let base = defs.iter().find(|(_, d)| d.id == l.device).map(|(_, d)| d.clone()).or_else(|| ps_devices::all().into_iter().find(|d| d.id == l.device).cloned());
            let Some(base) = base else {
                problems.push(format!("{} ({path}): no device {}", v.id, l.device));
                continue;
            };
            match ps_devices::apply_layout(&base, &l) {
                Ok(d) => match defs.iter_mut().find(|(_, x)| x.id == d.id) {
                    Some(slot) => slot.1 = d,
                    None => defs.push((v.id.clone(), d)),
                },
                Err(e) => problems.push(format!("{} ({path}): {e}", v.id)),
            }
        }
        (defs.into_iter().map(|(_, d)| d).collect(), problems)
    }

    /// Effects of active packages, ready for the effect picker.
    pub fn effects(&self, views: &[PackageView]) -> Vec<EffectEntry> {
        let mut out = Vec::new();
        for (v, _, path, text) in self.contents_of(views, crate::ContentKind::LightingEffect) {
            let read = |p: &str| self.read_text(&v.id, &v.state.active, p);
            if let Ok((f, source, needs)) = content::check_effect(&text, &read) {
                out.push(EffectEntry { package: v.id.clone(), version: v.state.active.clone(), path, name: f.name.clone(), description: f.description.clone(), params: f.params.clone(), source, needs: needs.into_iter().collect() });
            }
        }
        out
    }

    /// Lighting and desk profiles of active packages.
    pub fn profiles(&self, views: &[PackageView]) -> (Vec<ProfileEntry<content::ProfileFile>>, Vec<ProfileEntry<content::DeskFile>>) {
        let lighting = self
            .contents_of(views, crate::ContentKind::LightingProfile)
            .into_iter()
            .filter_map(|(v, _, path, text)| content::check_profile(&text).ok().map(|(f, _)| ProfileEntry { package: v.id.clone(), version: v.state.active.clone(), path, file: f }))
            .collect();
        let desks = self
            .contents_of(views, crate::ContentKind::DeskProfile)
            .into_iter()
            .filter_map(|(v, _, path, text)| content::check_desk(&text).ok().map(|(f, _)| ProfileEntry { package: v.id.clone(), version: v.state.active.clone(), path, file: f }))
            .collect();
        (lighting, desks)
    }

}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
