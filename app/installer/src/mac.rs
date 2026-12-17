//! macOS (beta): copies the universal app (Apple silicon and Intel) into Applications, or into
//! ~/Applications when Applications cannot be written, and lets the app register its login item.
//! Gatekeeper is never bypassed: this installer is checked by macOS like any downloaded app.

use std::path::{Path, PathBuf};

use ps_payload::Payload;

use crate::plan::{Action, Existing, Method, MethodId, Prefs};
use crate::report::{Outcome, Reporter};
use crate::sys::{self, TempDir};
use crate::{Request, SysInfo};

const APP: &str = "Peripheral Studio.app";
const PREFIX: &str = "macos/Peripheral Studio.app/";
const BIN: &str = "peripheral-studio";

/// A key's string value in an app's Info.plist (XML form, as Tauri writes it).
fn plist_value(app: &Path, key: &str) -> Option<String> {
    let plist = std::fs::read_to_string(app.join("Contents/Info.plist")).ok()?;
    let i = plist.find(&format!("<key>{key}</key>"))?;
    let rest = &plist[i..];
    let s = rest.find("<string>")? + 8;
    let e = rest[s..].find("</string>")? + s;
    Some(rest[s..e].trim().to_string())
}

/// The app's executable, as its Info.plist names it.
fn exe(app: &Path) -> PathBuf {
    app.join("Contents/MacOS").join(plist_value(app, "CFBundleExecutable").unwrap_or_else(|| BIN.into()))
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}
/// The app keeps its settings in ~/.config like on Linux (see ps-profiles' paths).
pub fn data_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".config")).join("PeripheralStudio")
}

fn default_dir() -> PathBuf {
    let system = PathBuf::from("/Applications");
    if sys::writable(&system) { system } else { home().join("Applications") }
}

fn sw_vers() -> String {
    let v = sys::command("sw_vers").arg("-productVersion").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if v.is_empty() { "macOS".into() } else { format!("macOS {v}") }
}

pub fn system() -> SysInfo {
    // A universal installer runs natively, so this is the real processor.
    let arch = std::env::consts::ARCH;
    let major: u32 = sw_vers().trim_start_matches("macOS ").split('.').next().and_then(|m| m.parse().ok()).unwrap_or(0);
    let supported = major == 0 || major >= 11;
    SysInfo {
        os: "macos",
        os_label: sw_vers(),
        arch: arch.into(),
        arch_label: if arch == "aarch64" { "Apple silicon".into() } else { "Intel".into() },
        beta: true,
        supported,
        reason: (!supported).then(|| "Peripheral Studio needs macOS 11 Big Sur or later.".into()),
        note: Some("macOS support is a beta: the app is built and installs, but no peripheral has been tested on a Mac yet. Ambient Awareness and audio-reactive effects are Windows-only for now.".into()),
        data_dir: data_dir().display().to_string(),
    }
}

fn installed_version(app: &Path) -> Option<String> {
    plist_value(app, "CFBundleShortVersionString")
}

pub fn existing() -> Option<Existing> {
    let data = data_dir();
    [PathBuf::from("/Applications"), home().join("Applications")].into_iter().map(|d| d.join(APP)).find(|a| exe(a).exists()).map(|app| Existing {
        version: installed_version(&app).unwrap_or_default(),
        location: app.display().to_string(),
        method: MethodId::App,
        has_settings: data.join("settings.json").exists() || data.join("profiles").exists(),
        data_dir: data.display().to_string(),
        desktop_shortcut: false,
        menu_shortcut: true,
    })
}

pub fn methods(p: Option<&Payload>) -> Vec<Method> {
    let has = p.is_some_and(|p| p.under(PREFIX).next().is_some());
    let dir = default_dir();
    vec![Method {
        id: MethodId::App,
        label: "Install in Applications",
        description: format!(
            "One app for Apple silicon and Intel Macs, in {}. Starts at login in the menu bar if you want, and updates itself.",
            if dir.starts_with("/Applications") { "Applications".to_string() } else { "your own Applications folder (Applications is not writable for your account)".to_string() }
        ),
        recommended: true,
        available: has,
        reason: (!has).then(|| "Not included in this installer.".into()),
        default_dir: Some(dir.display().to_string()),
        choose_dir: false,
        installed_size: p.and_then(|p| p.manifest.installed_size.get("app").copied()).unwrap_or(0),
        needs_admin: false,
        groups: vec!["startup", "updates"],
    }]
}

pub fn launch(target: &str, background: bool) -> Result<(), String> {
    let mut c = std::process::Command::new("open");
    c.arg("-a").arg(target);
    if background {
        c.args(["--args", "--background"]);
    }
    c.spawn().map(|_| ()).map_err(|e| format!("Could not start Peripheral Studio: {e}"))
}

pub fn stages(req: &Request) -> Vec<&'static str> {
    match req.action {
        Action::Uninstall => vec!["Preparing", "Removing Peripheral Studio", "Finalising"],
        Action::Modify => vec!["Preparing", "Configuring background startup", "Finalising installation"],
        _ => vec![
            "Checking system compatibility",
            "Detecting existing installations",
            "Checking available storage",
            "Verifying and extracting files",
            "Installing Peripheral Studio",
            "Configuring background startup",
            "Verifying installation",
            "Finalising installation",
        ],
    }
}

fn close_running(rep: &Reporter, app: &Path) -> Result<(), String> {
    let name = exe(app).file_name().and_then(|n| n.to_str()).unwrap_or(BIN).to_string();
    if !sys::running(&name) {
        return Ok(());
    }
    rep.insert_stage("Closing Peripheral Studio");
    rep.stage("Closing Peripheral Studio", "Asking the running Peripheral Studio to exit", false);
    let bin = exe(app);
    if bin.exists() {
        let _ = sys::command(&bin).arg("--quit").spawn();
    }
    if sys::wait_gone(&name, std::time::Duration::from_secs(15)) {
        Ok(())
    } else {
        Err("Peripheral Studio is still running. Quit it from its menu bar icon, then try again. Nothing was changed.".into())
    }
}

fn write_install_prefs(prefs: &Prefs) -> Result<(), String> {
    let d = data_dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::fs::write(d.join("install-prefs.json"), serde_json::to_vec_pretty(&prefs.to_app_json(MethodId::App)).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

pub fn run(req: &Request, payload: Option<&Payload>, rep: &Reporter) -> Result<Outcome, String> {
    match req.action {
        Action::Uninstall => return uninstall(req, rep),
        Action::Modify => {
            let e = existing().ok_or("Peripheral Studio is not installed.")?;
            rep.stage("Preparing", &e.location, false);
            rep.stage("Configuring background startup", "Saving your choices", false);
            write_install_prefs(&req.prefs)?;
            let _ = sys::run({ let mut c = sys::command(exe(Path::new(&e.location))); c.arg("--apply-install-settings"); c }, rep, &mut || {});
            rep.stage("Finalising installation", "Done", false);
            return Ok(Outcome { ok: true, message: "Your changes are saved.".into(), version: e.version, location: Some(e.location.clone()), launch: Some(e.location) });
        }
        _ => {}
    }
    let p = payload.ok_or("This installer has no Peripheral Studio files inside (damaged download).")?;
    let info = system();
    rep.stage("Checking system compatibility", &format!("{} · {}", info.os_label, info.arch_label), true);
    if !info.supported {
        return Err(info.reason.unwrap_or_default());
    }
    rep.stage("Detecting existing installations", "Looking in Applications", true);
    let existing = existing();
    if let Some(e) = &existing {
        rep.op(&format!("Found version {} at {}", e.version, e.location));
        if crate::plan::newer(&e.version, &p.manifest.version) {
            return Err(format!("Version {} is installed, which is newer than this installer ({}). It was left unchanged.", e.version, p.manifest.version));
        }
    }
    let target = existing.as_ref().map(|e| PathBuf::from(&e.location)).unwrap_or_else(|| default_dir().join(APP));
    let parent = target.parent().map(Path::to_path_buf).unwrap_or_else(default_dir);
    rep.stage("Checking available storage", &format!("Folder {}", parent.display()), true);
    let total = Payload::total(p.under(PREFIX));
    let free = sys::free_space(&parent).unwrap_or(u64::MAX);
    if free < total * 2 {
        return Err(format!("Not enough disk space: {} needed, {} available.", sys::mb(total * 2), sys::mb(free)));
    }
    if !sys::writable(&parent) {
        return Err(format!("{} cannot be written by your account.", parent.display()));
    }
    rep.stage("Verifying and extracting files", "Unpacking and checking every file", true);
    let tmp = TempDir::new("app")?;
    let staged = tmp.0.join(APP);
    let mut done = 0u64;
    p.extract_dir(PREFIX, &staged, &mut |n| {
        done += n;
        rep.amount(done, Some(total), "bytes");
    }, &|| !rep.cancelled())
    .map_err(|e| if e.kind() == std::io::ErrorKind::Interrupted { crate::report::CANCELLED.to_string() } else { e.to_string() })?;
    close_running(rep, &target)?;
    rep.stage("Installing Peripheral Studio", &format!("Copying to {}", parent.display()), false);
    rep.cancellable(false);
    // The old app is moved aside, the new one copied in (ditto keeps the bundle intact), and the
    // old one deleted only when the new one is in place.
    let aside = parent.join(".Peripheral Studio.app.previous");
    let _ = std::fs::remove_dir_all(&aside);
    if target.exists() {
        std::fs::rename(&target, &aside).map_err(|e| format!("Could not replace the installed app: {e}"))?;
    }
    let code = sys::run({ let mut c = sys::command("ditto"); c.arg(&staged).arg(&target); c }, rep, &mut || {})?;
    if code != 0 || !exe(&target).exists() {
        let _ = std::fs::remove_dir_all(&target);
        if aside.exists() {
            let _ = std::fs::rename(&aside, &target);
        }
        return Err("Copying the app failed. The previous version was put back.".into());
    }
    let _ = std::fs::remove_dir_all(&aside);
    rep.stage("Configuring background startup", "Saving your choices", false);
    write_install_prefs(&req.prefs)?;
    let _ = sys::run({ let mut c = sys::command(exe(&target)); c.arg("--apply-install-settings"); c }, rep, &mut || {});
    rep.stage("Verifying installation", "Checking the installed app", false);
    if installed_version(&target).as_deref() != Some(p.manifest.version.as_str()) {
        return Err("The installed app does not report the expected version.".into());
    }
    rep.stage("Finalising installation", "Done", false);
    Ok(Outcome { ok: true, message: "Peripheral Studio is ready.".into(), version: p.manifest.version.clone(), location: Some(target.display().to_string()), launch: Some(target.display().to_string()) })
}

fn uninstall(req: &Request, rep: &Reporter) -> Result<Outcome, String> {
    let e = existing().ok_or("Peripheral Studio is not installed.")?;
    rep.stage("Preparing", &e.location, false);
    close_running(rep, Path::new(&e.location))?;
    rep.stage("Removing Peripheral Studio", "Removing the app and its login item", false);
    std::fs::remove_dir_all(&e.location).map_err(|err| format!("Could not remove {}: {err}", e.location))?;
    let _ = std::fs::remove_file(home().join("Library/LaunchAgents/Peripheral Studio.plist"));
    if req.remove_data {
        let _ = std::fs::remove_dir_all(data_dir());
        let _ = std::fs::remove_dir_all(home().join(".cache/PeripheralStudio"));
    }
    rep.stage("Finalising", if req.remove_data { "Settings and profiles were removed" } else { "Your settings and profiles were kept" }, false);
    Ok(Outcome { ok: true, message: "Peripheral Studio was removed.".into(), version: e.version, location: None, launch: None })
}
