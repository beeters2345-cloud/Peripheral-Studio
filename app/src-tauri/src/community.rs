//! Community packages in the app: the package manager's commands, and loading installed device
//! definitions and layouts into the device database.
//!
//! The registry itself is fetched by the interface (it is a static JSON file; the web view's HTTP
//! cache makes the request conditional). Files it downloads are verified here against the
//! registry's SHA-256 checksums and every content file is validated before anything is written.
//! Nothing a package contains is executed: effects are PSFX scripts the engine interprets.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ps_extensions::content::{DeskFile, ProfileFile};
use ps_extensions::store::{EffectEntry, FileIn, InstallError, InstallRequest, PackageView, ProfileEntry, Source, Store};
use serde::Serialize;

const APP: &str = env!("CARGO_PKG_VERSION");

fn os() -> &'static str {
    std::env::consts::OS
}

fn store() -> Store {
    Store::new(ps_profiles::paths::extensions_root())
}

/// Problems found while loading device packages (shown on the Installed page).
static OVERLAY_PROBLEMS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Loads the device definitions and layouts of enabled packages into the device database and asks
/// discovery to identify connected devices again. Called at start-up (before the first scan) and
/// after every package change.
pub fn reload(rescan: bool) {
    let s = store();
    let views = s.list(APP, os());
    let (defs, problems) = s.device_overlay(&views);
    if !defs.is_empty() || !problems.is_empty() {
        log::info!("community: {} device definition(s) from packages, {} problem(s)", defs.len(), problems.len());
    }
    for p in &problems {
        log::warn!("community: {p}");
    }
    ps_devices::set_overlay(defs);
    if let Ok(mut o) = OVERLAY_PROBLEMS.lock() {
        *o = problems;
    }
    if rescan {
        ps_discovery::retry_all();
    }
}

#[derive(Serialize)]
pub struct Overview {
    packages: Vec<PackageView>,
    effects: Vec<EffectEntry>,
    profiles: Vec<ProfileEntry<ProfileFile>>,
    desks: Vec<ProfileEntry<DeskFile>>,
    /// Device packages that could not be loaded, and why.
    problems: Vec<String>,
    /// Community device definitions now in the device database.
    devices: Vec<String>,
    root: PathBuf,
}

#[tauri::command]
pub fn community_overview() -> Overview {
    let s = store();
    let packages = s.list(APP, os());
    let effects = s.effects(&packages);
    let (profiles, desks) = s.profiles(&packages);
    let devices = ps_devices::all_with_overlay().into_iter().filter(|d| ps_devices::is_community(&d.id)).map(|d| d.id.clone()).collect();
    Overview { effects, profiles, desks, problems: OVERLAY_PROBLEMS.lock().map(|p| p.clone()).unwrap_or_default(), devices, root: s.root().to_path_buf(), packages }
}

#[tauri::command]
pub async fn community_install(request: InstallRequest) -> Result<PackageView, InstallError> {
    let v = tauri::async_runtime::spawn_blocking(move || store().install(request, APP, os())).await.map_err(|e| InstallError::Io { message: e.to_string() })??;
    reload(true);
    Ok(v)
}

/// Checks files without installing them (developer tools, and the review step before install).
#[tauri::command]
pub fn community_check(files: Vec<FileIn>) -> Result<serde_json::Value, InstallError> {
    let (m, s) = ps_extensions::store::check_files(&files, None, APP, os())?;
    Ok(serde_json::json!({ "manifest": m, "summary": s }))
}

fn read_folder(dir: &Path) -> Result<Vec<FileIn>, String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))?.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(rel) = p.strip_prefix(dir) {
                out.push(FileIn { path: rel.to_string_lossy().replace('\\', "/"), data: std::fs::read(&p).map_err(|e| e.to_string())? });
            }
            if out.len() > ps_extensions::store::MAX_FILES * 2 {
                return Err("the folder holds too many files for a package".into());
            }
        }
    }
    Ok(out)
}

/// Reads a local package folder (developer tools: validate, preview, import).
#[tauri::command]
pub fn community_read_folder(path: PathBuf) -> Result<Vec<FileIn>, String> {
    read_folder(&path)
}

/// Installs a local package folder as a development package (labelled as such).
#[tauri::command]
pub async fn community_import_folder(path: PathBuf, approve: Vec<ps_extensions::Permission>) -> Result<PackageView, InstallError> {
    let files = read_folder(&path).map_err(|message| InstallError::Io { message })?;
    let req = InstallRequest { files, expected: None, id: None, version: None, approve: approve.into_iter().collect(), source: Source::Development };
    let v = tauri::async_runtime::spawn_blocking(move || store().install(req, APP, os())).await.map_err(|e| InstallError::Io { message: e.to_string() })??;
    reload(true);
    Ok(v)
}

#[tauri::command]
pub fn community_set_enabled(id: String, on: bool) -> Result<(), InstallError> {
    store().set_enabled(&id, on)?;
    reload(true);
    Ok(())
}

#[tauri::command]
pub fn community_activate(id: String, version: String) -> Result<(), InstallError> {
    store().activate(&id, &version)?;
    reload(true);
    Ok(())
}

#[tauri::command]
pub fn community_uninstall(id: String) -> Result<(), InstallError> {
    store().uninstall(&id)?;
    reload(true);
    Ok(())
}

/// The registry's revocations (id → reason), applied after each registry refresh.
#[tauri::command]
pub fn community_set_revoked(revoked: BTreeMap<String, String>) -> Result<bool, InstallError> {
    let changed = store().set_revoked(&revoked)?;
    if changed {
        reload(true);
    }
    Ok(changed)
}

/// Writes an installed version's files into a folder (to share it or submit it).
#[tauri::command]
pub fn community_export(id: String, version: String, to: PathBuf) -> Result<PathBuf, InstallError> {
    let s = store();
    let files = s.read_files(&id, &version)?;
    let dest = to.join(format!("{id}-{version}"));
    for f in files {
        let p = dest.join(&f.path);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| InstallError::Io { message: e.to_string() })?;
        }
        std::fs::write(&p, &f.data).map_err(|e| InstallError::Io { message: e.to_string() })?;
    }
    Ok(dest)
}

/// Writes files the interface generated (a new package from the Create page) into a folder.
#[tauri::command]
pub fn community_write_folder(to: PathBuf, files: Vec<FileIn>) -> Result<PathBuf, String> {
    if files.len() > ps_extensions::store::MAX_FILES {
        return Err("too many files".into());
    }
    for f in &files {
        let ok = !f.path.is_empty() && !f.path.contains("..") && !f.path.contains('\\') && !Path::new(&f.path).is_absolute();
        if !ok {
            return Err(format!("{}: not a package path", f.path));
        }
    }
    for f in files {
        let p = to.join(&f.path);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&p, &f.data).map_err(|e| e.to_string())?;
    }
    Ok(to)
}
