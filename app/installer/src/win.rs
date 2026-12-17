//! Windows: Peripheral Studio Setup installs the program itself. It unpacks the verified files
//! (real byte counts), moves them into place with a way back, creates the shortcuts, registers
//! the app in Settings › Apps with a copy of this program as its uninstaller, and applies the
//! start-up choice through the installed app. No second installer runs underneath.
//!
//! The same file is the package installed copies download to update themselves: the updater
//! starts it with `/UPDATE` (see `main.rs`), and it updates in place, keeping every setting.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ps_payload::Payload;

use crate::plan::{Action, Existing, Method, MethodId, Prefs};
use crate::report::{Outcome, Reporter};
use crate::sys;
use crate::app::{Request, SysInfo};

const PRODUCT: &str = "Peripheral Studio";
const PUBLISHER: &str = "Peripheral Studio contributors";
const HOMEPAGE: &str = "https://github.com/beeters2345-cloud/Peripheral-Studio";
const UNINST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Peripheral Studio";
/// Where 0.1.0's NSIS installer kept its folder; removed once this installer owns the copy.
const LEGACY_KEY: &str = r"Software\Peripheral Studio contributors\Peripheral Studio";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const EXE: &str = "peripheral-studio.exe";
const UNINSTALLER: &str = "uninstall.exe";
/// The payload folder holding the program files.
const APP: &str = "app/";
/// The list of installed files, so uninstalling removes exactly those.
const RECORD: &str = "install-record.json";
const STAGING: &str = ".setup-staging";
/// What 0.1.0's NSIS package installed (removed on uninstall when there is no record).
const LEGACY_FILES: &[&str] = &[EXE, UNINSTALLER, "NOTICE", "THIRD_PARTY_NOTICES.md", "THIRD_PARTY_LICENSES.html", "LICENSE", "udev/70-peripheral-studio.rules"];
const WEBVIEW2: &str = r"Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";

fn env_dir(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn reg_str(root: &windows_registry::Key, path: &str, name: &str) -> Option<String> {
    root.open(path).ok()?.get_string(name).ok().filter(|s| !s.is_empty())
}

fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.encode_wide().chain(Some(0)).collect()
}

pub fn system() -> SysInfo {
    let lm = windows_registry::LOCAL_MACHINE;
    let cv = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build: u32 = reg_str(lm, cv, "CurrentBuildNumber").and_then(|b| b.parse().ok()).unwrap_or(0);
    let display = reg_str(lm, cv, "DisplayVersion").unwrap_or_default();
    let name = if build >= 22000 { "Windows 11" } else if build >= 10240 { "Windows 10" } else { "Windows" };
    let native = reg_str(lm, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment", "PROCESSOR_ARCHITECTURE").unwrap_or_else(|| "AMD64".into());
    let (arch, arch_label, note) = match native.to_uppercase().as_str() {
        "ARM64" => ("aarch64", "ARM64", Some("Peripheral Studio is built for x64 and runs under Windows' x64 emulation on ARM64 (not tested yet).".to_string())),
        "X86" => ("x86", "x86 (32-bit)", None),
        _ => ("x86_64", "x64", None),
    };
    let mut supported = true;
    let mut reason = None;
    if build != 0 && build < 10240 {
        supported = false;
        reason = Some("Peripheral Studio needs Windows 10 or Windows 11.".into());
    } else if arch == "x86" {
        supported = false;
        reason = Some("Peripheral Studio needs 64-bit Windows.".into());
    }
    SysInfo {
        os: "windows",
        os_label: format!("{name}{}{}", if display.is_empty() { String::new() } else { format!(" {display}") }, if build > 0 { format!(" (build {build})") } else { String::new() }),
        arch: arch.into(),
        arch_label: arch_label.into(),
        beta: false,
        supported,
        reason,
        note,
        data_dir: data_dir().display().to_string(),
    }
}

pub fn data_dir() -> PathBuf {
    env_dir("APPDATA").unwrap_or_default().join("PeripheralStudio")
}

fn default_dir() -> PathBuf {
    env_dir("LOCALAPPDATA").unwrap_or_default().join(PRODUCT)
}

fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::SHGetKnownFolderPath;
    let mut p: windows_sys::core::PWSTR = std::ptr::null_mut();
    let hr = unsafe { SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p) };
    if hr != 0 || p.is_null() {
        return None;
    }
    let len = (0..).take_while(|&i| unsafe { *p.add(i) } != 0).count();
    let s = std::ffi::OsString::from_wide(unsafe { std::slice::from_raw_parts(p, len) });
    unsafe { CoTaskMemFree(p as _) };
    Some(PathBuf::from(s))
}

fn desktop_link() -> Option<PathBuf> {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Desktop).map(|d| d.join(format!("{PRODUCT}.lnk")))
}

/// Start menu › Peripheral Studio (the folder 0.1.0 used, so an update keeps the same entry).
fn menu_link() -> Option<PathBuf> {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Programs).map(|d| d.join(PRODUCT).join(format!("{PRODUCT}.lnk")))
}

pub fn webview2_present() -> bool {
    let found = |root: &windows_registry::Key, path: &str| reg_str(root, path, "pv").is_some_and(|v| v != "0.0.0.0");
    found(windows_registry::LOCAL_MACHINE, &format!(r"SOFTWARE\WOW6432Node\{WEBVIEW2}"))
        || found(windows_registry::LOCAL_MACHINE, &format!(r"SOFTWARE\{WEBVIEW2}"))
        || found(windows_registry::CURRENT_USER, &format!(r"Software\{WEBVIEW2}"))
}

/// The registered installation folder, even when its program is missing (for uninstalling).
fn registered() -> Option<(String, PathBuf)> {
    let root = windows_registry::CURRENT_USER;
    let version = reg_str(root, UNINST, "DisplayVersion").unwrap_or_default();
    let location = reg_str(root, UNINST, "InstallLocation")?.trim_matches('"').to_string();
    (!location.is_empty()).then(|| (version, PathBuf::from(location)))
}

/// The installation registered in Windows (per user, by this installer or by 0.1.0's NSIS one).
pub fn existing() -> Option<Existing> {
    let (version, location) = registered()?;
    if !location.join(EXE).exists() {
        return None; // a stale registry entry without the program
    }
    let data = data_dir();
    Some(Existing {
        version,
        location: location.display().to_string(),
        method: MethodId::Standard,
        has_settings: data.join("settings.json").exists() || data.join("profiles").exists() || data.join("shell.json").exists(),
        data_dir: data.display().to_string(),
        desktop_shortcut: desktop_link().is_some_and(|p| p.exists()),
        menu_shortcut: menu_link().is_some_and(|p| p.exists()),
    })
}

pub fn methods(p: Option<&Payload>) -> Vec<Method> {
    let available = p.is_some_and(|p| p.entry(&format!("{APP}{EXE}")).is_some());
    vec![Method {
        id: MethodId::Standard,
        label: "Peripheral Studio",
        description: "Installed for you only, without administrator rights.".into(),
        recommended: true,
        available,
        reason: (!available).then(|| "This installer was built without the program files.".to_string()),
        default_dir: Some(default_dir().display().to_string()),
        choose_dir: true,
        installed_size: p.map(|p| Payload::total(p.under(APP))).unwrap_or(0),
        needs_admin: false,
        groups: vec!["shortcuts", "startup"],
    }]
}

/// Starts the installed program (detached, no console).
pub fn launch(target: &str, args: &[String]) -> Result<(), String> {
    let mut c = std::process::Command::new(target);
    c.args(args);
    if let Some(d) = Path::new(target).parent() {
        c.current_dir(d);
    }
    c.spawn().map(|_| ()).map_err(|e| format!("Could not start Peripheral Studio: {e}"))
}

/// Closes a running Peripheral Studio the polite way (it releases the devices and saves), via
/// the app's own single-instance channel. Never killed.
fn close_running(rep: &Reporter, installed: Option<&Path>) -> Result<(), String> {
    if !sys::running(EXE) {
        return Ok(());
    }
    rep.insert_stage("Closing Peripheral Studio");
    rep.stage("Closing Peripheral Studio", "Asking the running Peripheral Studio to exit (your devices return to their own lighting)", false);
    match installed.map(|d| d.join(EXE)).filter(|p| p.exists()) {
        Some(exe) => {
            let _ = sys::command(&exe).arg("--quit").spawn();
        }
        None => rep.line("No installed copy to ask; waiting for it to be closed"),
    }
    if sys::wait_gone(EXE, Duration::from_secs(20)) {
        rep.op("Peripheral Studio has exited");
        Ok(())
    } else {
        Err("Peripheral Studio is still running. Exit it from its tray menu (Exit Peripheral Studio), then try again. Nothing was changed.".into())
    }
}

fn write_install_prefs(prefs: &Prefs, data: &Path) -> Result<(), String> {
    std::fs::create_dir_all(data).map_err(|e| format!("Could not create the settings folder: {e}"))?;
    let body = serde_json::to_vec_pretty(&prefs.to_app_json(MethodId::Standard)).map_err(|e| e.to_string())?;
    std::fs::write(data.join("install-prefs.json"), body).map_err(|e| format!("Could not save your choices: {e}"))
}

pub fn run(req: &Request, payload: Option<&Payload>, rep: &Reporter) -> Result<Outcome, String> {
    match req.action {
        Action::Uninstall => uninstall(req, rep),
        Action::Modify => modify(req, rep),
        _ => install(req, payload.ok_or("This installer has no Peripheral Studio files inside (damaged download). Download it again.")?, rep),
    }
}

pub fn stages(req: &Request) -> Vec<&'static str> {
    match req.action {
        Action::Uninstall => vec!["Preparing", "Removing program files", "Removing shortcuts and start-up entry", "Removing the Windows registration", "Finishing"],
        Action::Modify => vec!["Preparing", "Updating shortcuts", "Configuring start-up", "Finishing"],
        _ => vec![
            "Checking system compatibility",
            "Detecting existing installations",
            "Checking available storage",
            "Unpacking and verifying files",
            "Installing Peripheral Studio",
            "Creating shortcuts",
            "Registering with Windows",
            "Configuring start-up",
            "Verifying installation",
            "Finishing",
        ],
    }
}

/// Every file below `dir`, relative, '/'-separated.
fn files_under(dir: &Path) -> Vec<String> {
    fn walk(root: &Path, d: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                walk(root, &p, out);
            } else if let Ok(r) = p.strip_prefix(root) {
                out.push(r.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut v = Vec::new();
    walk(dir, dir, &mut v);
    v.sort();
    v
}

/// Moves the staged files over the installation. Each replaced file is first renamed to
/// `.old`; on any failure everything moved so far is put back, so the previous version keeps
/// working. Returns the relative names placed.
fn place(staging: &Path, dir: &Path, rep: &Reporter) -> Result<Vec<String>, String> {
    let names = files_under(staging);
    let total = names.len() as u64;
    let mut moved: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let rollback = |moved: &[(PathBuf, Option<PathBuf>)]| {
        for (target, old) in moved.iter().rev() {
            let _ = std::fs::remove_file(target);
            if let Some(o) = old {
                let _ = std::fs::rename(o, target);
            }
        }
    };
    for (i, name) in names.iter().enumerate() {
        let from = staging.join(name);
        let target = dir.join(name);
        let step = || -> std::io::Result<Option<PathBuf>> {
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p)?;
            }
            let old = if target.exists() {
                let o = target.with_file_name(format!("{}.old", target.file_name().and_then(|n| n.to_str()).unwrap_or("file")));
                let _ = std::fs::remove_file(&o);
                std::fs::rename(&target, &o)?;
                Some(o)
            } else {
                None
            };
            match std::fs::rename(&from, &target) {
                Ok(()) => Ok(old),
                Err(e) => {
                    if let Some(o) = &old {
                        let _ = std::fs::rename(o, &target);
                    }
                    Err(e)
                }
            }
        };
        match step() {
            Ok(old) => moved.push((target, old)),
            Err(e) => {
                rollback(&moved);
                return Err(format!("Could not replace {name} ({e}). The previous files were put back, so nothing changed."));
            }
        }
        rep.amount(i as u64 + 1, Some(total), "files");
    }
    for (_, old) in &moved {
        if let Some(o) = old
            && std::fs::remove_file(o).is_err()
        {
            rep.line(&format!("{} is still in use; it is removed next time", o.display()));
        }
    }
    Ok(names)
}

/// Creates a Windows shortcut (.lnk) with the shell's own COM object.
fn shortcut(link: &Path, target: &Path, description: &str) -> Result<(), String> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::{HSTRING, Interface};
    if let Some(p) = link.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = (|| -> windows::core::Result<()> {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetPath(&HSTRING::from(target.as_os_str()))?;
            if let Some(d) = target.parent() {
                l.SetWorkingDirectory(&HSTRING::from(d.as_os_str()))?;
            }
            l.SetDescription(&HSTRING::from(description))?;
            l.SetIconLocation(&HSTRING::from(target.as_os_str()), 0)?;
            l.cast::<IPersistFile>()?.Save(&HSTRING::from(link.as_os_str()), true)
        })();
        if init.is_ok() {
            CoUninitialize();
        }
        r.map_err(|e| e.message().to_string())
    }
}

fn set_shortcuts(dir: &Path, prefs: &Prefs, rep: &Reporter) {
    let exe = dir.join(EXE);
    let desc = "Lighting and device control for your peripherals";
    if let Some(m) = menu_link() {
        if prefs.menu_shortcut {
            match shortcut(&m, &exe, desc) {
                Ok(()) => rep.op("Start menu shortcut created"),
                Err(e) => rep.line(&format!("The Start menu shortcut could not be created: {e}")),
            }
        } else {
            let _ = std::fs::remove_file(&m);
            let _ = std::fs::remove_dir(m.parent().unwrap_or(&m));
            rep.line("No Start menu shortcut, as chosen");
        }
    }
    if let Some(d) = desktop_link() {
        if prefs.desktop_shortcut {
            match shortcut(&d, &exe, desc) {
                Ok(()) => rep.op("Desktop shortcut created"),
                Err(e) => rep.line(&format!("The desktop shortcut could not be created: {e}")),
            }
        } else if d.exists() {
            let _ = std::fs::remove_file(&d);
            rep.line("Desktop shortcut removed, as chosen");
        }
    }
}

/// The Settings › Apps entry, with this installer (copied in as `uninstall.exe`) as uninstaller.
fn register(dir: &Path, version: &str, bytes: u64) -> Result<(), String> {
    let root = windows_registry::CURRENT_USER;
    let _ = root.remove_tree(UNINST); // drop values 0.1.0's NSIS package left (ModifyPath and so on)
    let k = root.create(UNINST).map_err(|e| format!("Could not register Peripheral Studio with Windows: {e}"))?;
    let q = |p: &Path| format!("\"{}\"", p.display());
    let un = dir.join(UNINSTALLER);
    let r = (|| -> windows_registry::Result<()> {
        k.set_string("DisplayName", PRODUCT)?;
        k.set_string("DisplayVersion", version)?;
        k.set_string("Publisher", PUBLISHER)?;
        k.set_string("DisplayIcon", format!("{},0", q(&dir.join(EXE))))?;
        k.set_string("InstallLocation", dir.display().to_string())?;
        k.set_string("UninstallString", q(&un))?;
        k.set_string("QuietUninstallString", format!("{} --silent --uninstall", q(&un)))?;
        k.set_string("URLInfoAbout", HOMEPAGE)?;
        k.set_string("HelpLink", format!("{HOMEPAGE}/issues"))?;
        k.set_u32("EstimatedSize", (bytes / 1024) as u32)?;
        k.set_u32("NoModify", 1)?;
        k.set_u32("NoRepair", 1)?;
        Ok(())
    })();
    r.map_err(|e| format!("Could not register Peripheral Studio with Windows: {e}"))?;
    let _ = root.remove_tree(LEGACY_KEY);
    Ok(())
}

fn install(req: &Request, p: &Payload, rep: &Reporter) -> Result<Outcome, String> {
    let sysinfo = system();
    rep.stage("Checking system compatibility", &format!("{} · {}", sysinfo.os_label, sysinfo.arch_label), true);
    if !sysinfo.supported {
        return Err(sysinfo.reason.unwrap_or_default());
    }

    rep.stage("Detecting existing installations", "Reading Windows' list of installed apps", true);
    let existing = existing();
    let dir = match (&existing, req.action) {
        (Some(e), Action::Update | Action::Repair) => PathBuf::from(&e.location),
        _ => req.dir.clone().map(PathBuf::from).unwrap_or_else(default_dir),
    };
    match &existing {
        Some(e) => {
            rep.op(&format!("Found version {} in {}", e.version, e.location));
            if crate::plan::newer(&e.version, &p.manifest.version) {
                return Err(format!("Version {} is installed, which is newer than this installer ({}). It was left unchanged.", e.version, p.manifest.version));
            }
        }
        None => rep.op("No existing installation"),
    }

    let entries: Vec<_> = p.under(APP).collect();
    let total = Payload::total(entries.iter().copied());
    rep.stage("Checking available storage", &format!("Target folder {}", dir.display()), true);
    let need = crate::plan::space_needed(total, existing.is_some());
    let free = sys::free_space(&dir).unwrap_or(u64::MAX);
    rep.op(&format!("{} needed, {} available", sys::mb(need), sys::mb(free)));
    if free < need {
        return Err(format!("Not enough disk space on this drive: {} needed, {} available. Free some space or choose another folder. Nothing was changed.", sys::mb(need), sys::mb(free)));
    }
    if !sys::writable(&dir) {
        return Err(format!("{} cannot be written without administrator rights. Peripheral Studio installs for you only: choose a folder in your user profile. Nothing was changed.", dir.display()));
    }

    // Unpack into a staging folder inside the installation (same drive, so moving is instant).
    let created = !dir.exists();
    let staging = dir.join(STAGING);
    let cleanup = || {
        let _ = std::fs::remove_dir_all(&staging);
        if created {
            let _ = std::fs::remove_dir(&dir);
        }
    };
    rep.stage("Unpacking and verifying files", &format!("{} files, each checked against its SHA-256", entries.len()), true);
    let _ = std::fs::remove_dir_all(&staging);
    let mut done = 0u64;
    let unpacked = p.extract_dir(APP, &staging, &mut |n| {
        done += n;
        rep.amount(done, Some(total), "bytes");
    }, &|| !rep.cancelled());
    if let Err(e) = unpacked {
        cleanup();
        return Err(if e.kind() == std::io::ErrorKind::Interrupted { crate::report::CANCELLED.to_string() } else { format!("{e}. Nothing was changed.") });
    }
    if let Err(e) = rep.check() {
        cleanup();
        return Err(e);
    }
    if let Err(e) = close_running(rep, existing.as_ref().map(|e| Path::new(&e.location))) {
        cleanup();
        return Err(e);
    }

    // From here files change: no more cancelling, and a failure puts the old files back.
    rep.stage("Installing Peripheral Studio", &format!("Moving files into {}", dir.display()), false);
    let placed = match place(&staging, &dir, rep) {
        Ok(v) => v,
        Err(e) => {
            cleanup();
            return Err(e);
        }
    };
    let _ = std::fs::remove_dir_all(&staging);
    let record = serde_json::json!({ "version": p.manifest.version, "files": placed });
    if let Err(e) = std::fs::write(dir.join(RECORD), serde_json::to_vec_pretty(&record).unwrap_or_default()) {
        rep.line(&format!("Could not save the list of installed files: {e}"));
    }

    rep.stage("Creating shortcuts", "Start menu and desktop", false);
    set_shortcuts(&dir, &req.prefs, rep);

    rep.stage("Registering with Windows", "Adding Peripheral Studio to Settings › Apps", false);
    register(&dir, &p.manifest.version, total)?;

    if matches!(req.action, Action::Install | Action::Reinstall) {
        rep.stage("Configuring start-up", if req.prefs.launch_at_login { "Starting with Windows, in the background" } else { "Not starting with Windows" }, false);
        write_install_prefs(&req.prefs, &data_dir())?;
        let code = sys::run({ let mut c = sys::command(dir.join(EXE)); c.arg("--apply-install-settings"); c }, rep, &mut || {})?;
        if code != 0 {
            rep.line("The app could not apply the choices now; it applies them at its first start.");
        }
    } else {
        // An update or repair never changes what the user set in the app.
        rep.stage("Configuring start-up", "Your start-up and update settings are kept as they are", false);
    }

    rep.stage("Verifying installation", "Checking the installed program and its registration", false);
    if !dir.join(EXE).exists() || !dir.join(UNINSTALLER).exists() {
        return Err("The program files are incomplete after installing. Run this installer again.".into());
    }
    let reg = reg_str(windows_registry::CURRENT_USER, UNINST, "DisplayVersion");
    if reg.as_deref() != Some(p.manifest.version.as_str()) {
        return Err(format!("Windows lists version {} instead of {}. Run this installer again.", reg.unwrap_or_else(|| "none".into()), p.manifest.version));
    }
    rep.op(&format!("{} files in place, version {} registered", placed.len(), p.manifest.version));

    rep.stage("Finishing", "Done", false);
    Ok(Outcome {
        ok: true,
        message: "Peripheral Studio is ready.".into(),
        version: p.manifest.version.clone(),
        location: Some(dir.display().to_string()),
        launch: Some(dir.join(EXE).display().to_string()),
    })
}

fn modify(req: &Request, rep: &Reporter) -> Result<Outcome, String> {
    let e = existing().ok_or("Peripheral Studio is not installed.")?;
    let dir = PathBuf::from(&e.location);
    rep.stage("Preparing", &format!("Version {} in {}", e.version, e.location), false);
    rep.stage("Updating shortcuts", "Start menu and desktop", false);
    set_shortcuts(&dir, &req.prefs, rep);
    rep.stage("Configuring start-up", "Saving your choices", false);
    write_install_prefs(&req.prefs, &data_dir())?;
    if sys::running(EXE) {
        rep.line("Peripheral Studio is running: it applies the choices at its next start.");
    } else {
        let _ = sys::run({ let mut c = sys::command(dir.join(EXE)); c.arg("--apply-install-settings"); c }, rep, &mut || {});
    }
    rep.stage("Finishing", "Done", false);
    Ok(Outcome { ok: true, message: "Your changes are saved.".into(), version: e.version, location: Some(e.location), launch: Some(dir.join(EXE).display().to_string()) })
}

fn uninstall(req: &Request, rep: &Reporter) -> Result<Outcome, String> {
    let (version, dir) = registered().ok_or("Peripheral Studio is not installed.")?;
    rep.stage("Preparing", &format!("Version {version} in {}", dir.display()), false);
    close_running(rep, Some(&dir))?;

    rep.stage("Removing program files", &dir.display().to_string(), false);
    let mut names: Vec<String> = std::fs::read(dir.join(RECORD))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v["files"].as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()))
        .unwrap_or_default();
    names.extend(LEGACY_FILES.iter().map(|s| s.to_string()));
    names.push(RECORD.into());
    names.sort();
    names.dedup();
    let me = std::env::current_exe().ok().and_then(|p| p.canonicalize().ok());
    let mut removed = 0;
    let mut left = Vec::new();
    for n in &names {
        if !ps_payload::safe_name(n) {
            continue; // only names inside the folder, never `..` or absolute paths
        }
        let f = dir.join(n);
        let _ = std::fs::remove_file(f.with_file_name(format!("{}.old", f.file_name().and_then(|x| x.to_str()).unwrap_or(""))));
        if !f.exists() {
            continue;
        }
        if me.as_ref().is_some_and(|m| f.canonicalize().ok().as_ref() == Some(m)) || std::fs::remove_file(&f).is_err() {
            left.push(f); // this program when started in place, or a file still in use
        } else {
            removed += 1;
        }
    }
    let _ = std::fs::remove_dir_all(dir.join(STAGING));
    let _ = std::fs::remove_dir(dir.join("udev"));
    rep.op(&format!("{removed} files removed"));

    rep.stage("Removing shortcuts and start-up entry", "Start menu, desktop and sign-in", false);
    if let Some(m) = menu_link() {
        let _ = std::fs::remove_file(&m);
        let _ = std::fs::remove_dir(m.parent().unwrap_or(&m));
    }
    if let Some(d) = desktop_link() {
        let _ = std::fs::remove_file(d);
    }
    if let Ok(k) = windows_registry::CURRENT_USER.create(RUN_KEY) {
        let _ = k.remove_value(PRODUCT);
    }

    rep.stage("Removing the Windows registration", "Settings › Apps", false);
    let _ = windows_registry::CURRENT_USER.remove_tree(UNINST);
    let _ = windows_registry::CURRENT_USER.remove_tree(LEGACY_KEY);
    if req.remove_data {
        let _ = std::fs::remove_dir_all(data_dir());
        if let Some(l) = env_dir("LOCALAPPDATA") {
            let _ = std::fs::remove_dir_all(l.join("PeripheralStudio"));
        }
    }

    rep.stage("Finishing", if req.remove_data { "Settings and profiles were removed" } else { "Your settings and profiles were kept" }, false);
    if left.is_empty() {
        let _ = std::fs::remove_dir(&dir); // only when empty: never a folder with other files
    } else {
        for f in &left {
            rep.line(&format!("Removed once this window closes: {}", f.display()));
        }
        remove_after_exit(&left, Some(&dir));
    }
    if registered().is_some() {
        return Err("Windows still lists Peripheral Studio as installed. Run the uninstaller again.".into());
    }
    Ok(Outcome {
        ok: true,
        message: if req.remove_data { "Peripheral Studio and its settings were removed.".into() } else { "Peripheral Studio was removed. Your settings and profiles were kept for a later installation.".into() },
        version,
        location: None,
        launch: None,
    })
}

/// Deletes files this process still holds a few seconds after it exits (a hidden `cmd`), then
/// the folder if it is empty.
fn remove_after_exit(files: &[PathBuf], dir: Option<&Path>) {
    let mut script = String::from("ping -n 4 127.0.0.1 >nul");
    for f in files {
        script.push_str(&format!(" & del /f /q \"{}\"", f.display()));
    }
    if let Some(d) = dir {
        script.push_str(&format!(" & rmdir \"{}\"", d.display()));
    }
    let mut c = sys::command("cmd.exe");
    {
        use std::os::windows::process::CommandExt;
        c.raw_arg(format!("/d /c \"{script}\""));
    }
    let _ = c.spawn();
}

/// `uninstall.exe` cannot delete itself or its folder while it runs from there: it starts a
/// copy of itself from the temporary folder and exits. Returns the exit code to end with when
/// it did; `None` to carry on here.
pub fn relocate_uninstaller(args: &[String]) -> Option<i32> {
    let me = std::env::current_exe().ok()?;
    let is_uninstaller = me.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(UNINSTALLER));
    if !is_uninstaller || args.iter().any(|a| a == "--relocated") {
        return None;
    }
    let tmp = std::env::temp_dir().join(format!("peripheral-studio-uninstall-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).ok()?;
    let copy = tmp.join(UNINSTALLER);
    std::fs::copy(&me, &copy).ok()?;
    let mut c = std::process::Command::new(&copy);
    c.args(args.iter().skip(1)).arg("--relocated");
    if !args.iter().any(|a| a == "--uninstall") {
        c.arg("--uninstall");
    }
    let silent = crate::plan::silent(args);
    match c.spawn() {
        Ok(mut child) if silent => Some(child.wait().ok().and_then(|s| s.code()).unwrap_or(1)),
        Ok(_) => Some(0),
        Err(_) => None,
    }
}

/// The relocated uninstaller removes its own temporary copy once it exits.
pub fn cleanup_relocated(args: &[String]) {
    if args.iter().any(|a| a == "--relocated")
        && let Ok(me) = std::env::current_exe()
    {
        remove_after_exit(std::slice::from_ref(&me), me.parent());
    }
}

/// This window needs the Microsoft Edge WebView2 Runtime (part of Windows 11 and of current
/// Windows 10). When it is missing, offer to install it from Microsoft. Returns true when the
/// caller should stop.
pub fn ensure_webview2() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNO, MessageBoxW};
    if webview2_present() {
        return false;
    }
    let msg = |text: &str, flags| unsafe { MessageBoxW(std::ptr::null_mut(), wide(text.as_ref()).as_ptr(), wide("Peripheral Studio Setup".as_ref()).as_ptr(), flags) };
    let ask = "Peripheral Studio needs the Microsoft Edge WebView2 Runtime, which this computer does not have yet.\n\nInstall it now? It is downloaded from Microsoft (about 2 MB) and installs in about a minute.";
    if msg(ask, MB_YESNO | MB_ICONINFORMATION) != IDYES {
        return true;
    }
    let tmp = std::env::temp_dir().join(format!("peripheral-studio-webview2-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp);
    let boot = tmp.join("MicrosoftEdgeWebview2Setup.exe");
    // Microsoft's own download link for the Evergreen bootstrapper, over HTTPS only.
    let url = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
    let sysdir = env_dir("SystemRoot").unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32");
    let got = sys::command(sysdir.join("curl.exe")).args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "-o"]).arg(&boot).arg(url).status().is_ok_and(|s| s.success());
    // Only a file validly signed by Microsoft is run.
    let signed = got
        && sys::command(sysdir.join(r"WindowsPowerShell\v1.0\powershell.exe"))
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg(format!("$s = Get-AuthenticodeSignature -LiteralPath '{}'; if ($s.Status -eq 'Valid' -and $s.SignerCertificate.Subject -match 'O=Microsoft Corporation') {{ exit 0 }} else {{ exit 1 }}", boot.display()))
            .status()
            .is_ok_and(|s| s.success());
    let installed = signed && std::process::Command::new(&boot).args(["/silent", "/install"]).status().is_ok_and(|s| s.success());
    let _ = std::fs::remove_dir_all(&tmp);
    if installed && webview2_present() {
        return false;
    }
    let why = if !got {
        "The WebView2 Runtime could not be downloaded. Check the internet connection and start the installer again."
    } else if !signed {
        "The downloaded WebView2 installer was not signed by Microsoft, so it was not run. Try again later."
    } else {
        "The WebView2 Runtime could not be installed. Install it from Microsoft (search for \"WebView2 Runtime\"), then start this installer again."
    };
    msg(why, MB_OK | MB_ICONWARNING);
    true
}
