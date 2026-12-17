//! Windows: Standard and Custom installations run the project's own NSIS package (the format the
//! automatic updater already installs, so installs, updates, the uninstaller in Windows Settings
//! and the app's "installed" detection stay exactly as they are), silently, under this window.
//! Portable copies are extracted directly and never touch the registry.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ps_payload::Payload;

use crate::plan::{Action, Existing, Method, MethodId, Prefs};
use crate::report::{Outcome, Reporter};
use crate::sys::{self, TempDir};
use crate::{Request, SysInfo};

const PRODUCT: &str = "Peripheral Studio";
const UNINST: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Peripheral Studio";
const EXE: &str = "peripheral-studio.exe";
const PORTABLE_EXE: &str = "Peripheral Studio.exe";
const SETUP: &str = "windows/setup.exe";
const PORTABLE: &str = "windows/portable/";
const WEBVIEW2: &str = r"Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";

fn env_dir(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn reg_str(root: &windows_registry::Key, path: &str, name: &str) -> Option<String> {
    root.open(path).ok()?.get_string(name).ok().filter(|s| !s.is_empty())
}

pub fn system() -> SysInfo {
    let lm = windows_registry::LOCAL_MACHINE;
    let cv = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build: u32 = reg_str(lm, cv, "CurrentBuildNumber").and_then(|b| b.parse().ok()).unwrap_or(0);
    let display = reg_str(lm, cv, "DisplayVersion").unwrap_or_default();
    let name = if build >= 22000 { "Windows 11" } else if build >= 10240 { "Windows 10" } else { "Windows" };
    let native = reg_str(lm, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment", "PROCESSOR_ARCHITECTURE").unwrap_or_else(|| "AMD64".into());
    let (arch, arch_label, note) = match native.to_uppercase().as_str() {
        "ARM64" => ("aarch64", "ARM64", Some("Peripheral Studio is built for x64 and runs under Windows' x64 emulation on ARM64.".to_string())),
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
        reason = Some("Peripheral Studio needs 64-bit Windows (x64, or ARM64 with x64 emulation).".into());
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

fn portable_default() -> PathBuf {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Downloads).or_else(|| env_dir("USERPROFILE")).unwrap_or_default().join(PRODUCT)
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

fn menu_folder() -> Option<PathBuf> {
    known_folder(&windows_sys::Win32::UI::Shell::FOLDERID_Programs).map(|d| d.join(PRODUCT))
}

pub fn webview2_present() -> bool {
    let found = |root: &windows_registry::Key, path: &str| reg_str(root, path, "pv").is_some_and(|v| v != "0.0.0.0");
    found(windows_registry::LOCAL_MACHINE, &format!(r"SOFTWARE\WOW6432Node\{WEBVIEW2}"))
        || found(windows_registry::LOCAL_MACHINE, &format!(r"SOFTWARE\{WEBVIEW2}"))
        || found(windows_registry::CURRENT_USER, &format!(r"Software\{WEBVIEW2}"))
}

/// The installation registered in Windows (per user, as Peripheral Studio installs itself).
pub fn existing() -> Option<Existing> {
    let (root, version) = [windows_registry::CURRENT_USER, windows_registry::LOCAL_MACHINE]
        .into_iter()
        .find_map(|r| reg_str(r, UNINST, "DisplayVersion").map(|v| (r, v)))?;
    let location = reg_str(root, UNINST, "InstallLocation").map(|l| l.trim_matches('"').to_string()).unwrap_or_default();
    if location.is_empty() || !Path::new(&location).join(EXE).exists() {
        return None; // a stale registry entry without the program
    }
    let data = data_dir();
    Some(Existing {
        version,
        location,
        method: MethodId::Standard,
        has_settings: data.join("settings.json").exists() || data.join("profiles").exists(),
        data_dir: data.display().to_string(),
        desktop_shortcut: desktop_link().is_some_and(|p| p.exists()),
        menu_shortcut: menu_folder().is_some_and(|p| p.join(format!("{PRODUCT}.lnk")).exists()),
    })
}

pub fn methods(p: Option<&Payload>) -> Vec<Method> {
    let size = |k: &str| p.and_then(|p| p.manifest.installed_size.get(k).copied()).unwrap_or(0);
    let has_setup = p.is_some_and(|p| p.entry(SETUP).is_some());
    let has_portable = p.is_some_and(|p| p.under(PORTABLE).next().is_some());
    let missing = |ok: bool| (!ok).then(|| "This installer was built without these files.".to_string());
    vec![
        Method {
            id: MethodId::Standard,
            label: "Standard installation",
            description: "For you only, without administrator rights. Shortcuts, start at sign-in in the background, automatic updates and an entry in Windows Settings › Apps.".into(),
            recommended: true,
            available: has_setup,
            reason: missing(has_setup),
            default_dir: Some(default_dir().display().to_string()),
            choose_dir: false,
            installed_size: size("standard"),
            needs_admin: false,
            groups: vec!["shortcuts", "startup", "updates"],
        },
        Method {
            id: MethodId::Custom,
            label: "Custom installation",
            description: "The same installation, with the folder, shortcuts, start-up and updates chosen by you.".into(),
            recommended: false,
            available: has_setup,
            reason: missing(has_setup),
            default_dir: Some(default_dir().display().to_string()),
            choose_dir: true,
            installed_size: size("standard"),
            needs_admin: false,
            groups: vec!["shortcuts", "startup", "updates"],
        },
        Method {
            id: MethodId::Portable,
            label: "Portable",
            description: "A folder you can move or keep on a USB drive. Settings stay inside it, Windows is not changed, and it never updates itself: it tells you when a new version is out.".into(),
            recommended: false,
            available: has_portable,
            reason: missing(has_portable),
            default_dir: Some(portable_default().display().to_string()),
            choose_dir: true,
            installed_size: size("portable"),
            needs_admin: false,
            groups: vec!["updates-check"],
        },
    ]
}

/// The installed program for "Open Peripheral Studio".
fn launch_target(dir: &Path, method: MethodId) -> PathBuf {
    if method == MethodId::Portable { dir.join(PORTABLE_EXE) } else { dir.join(EXE) }
}

pub fn launch(target: &str, background: bool) -> Result<(), String> {
    let mut c = std::process::Command::new(target);
    if background {
        c.arg("--background");
    }
    if let Some(d) = Path::new(target).parent() {
        c.current_dir(d);
    }
    c.spawn().map(|_| ()).map_err(|e| format!("Could not start Peripheral Studio: {e}"))
}

/// Closes a running Peripheral Studio the polite way (it releases the devices and saves), via
/// the app's own single-instance channel. Never killed.
fn close_running(rep: &Reporter, installed: Option<&Path>) -> Result<(), String> {
    if !sys::running(EXE) && !sys::running(PORTABLE_EXE) {
        return Ok(());
    }
    rep.insert_stage("Closing Peripheral Studio");
    rep.stage("Closing Peripheral Studio", "Asking the running Peripheral Studio to exit (your devices return to their own lighting)", false);
    let asker = installed.map(|d| d.join(EXE)).filter(|p| p.exists());
    match asker {
        Some(exe) => {
            let _ = sys::command(&exe).arg("--quit").spawn();
        }
        None => rep.line("No installed copy to ask; waiting for it to be closed"),
    }
    if sys::wait_gone(EXE, Duration::from_secs(20)) && sys::wait_gone(PORTABLE_EXE, Duration::from_secs(2)) {
        rep.op("Peripheral Studio has exited");
        Ok(())
    } else {
        Err("Peripheral Studio is still running. Exit it from its tray menu (Exit Peripheral Studio), then try again. Nothing was changed.".into())
    }
}

fn write_install_prefs(prefs: &Prefs, method: MethodId, data: &Path) -> Result<(), String> {
    std::fs::create_dir_all(data).map_err(|e| format!("Could not create the settings folder: {e}"))?;
    let body = serde_json::to_vec_pretty(&prefs.to_app_json(method)).map_err(|e| e.to_string())?;
    std::fs::write(data.join("install-prefs.json"), body).map_err(|e| format!("Could not save your choices: {e}"))
}

pub fn run(req: &Request, payload: Option<&Payload>, rep: &Reporter) -> Result<Outcome, String> {
    match req.action {
        Action::Uninstall => uninstall(req, rep),
        Action::Modify => modify(req, payload, rep),
        _ => {
            let p = payload.ok_or("This installer has no Peripheral Studio files inside (damaged download).")?;
            if req.method == MethodId::Portable { portable(req, p, rep) } else { standard(req, p, rep) }
        }
    }
}

pub fn stages(req: &Request) -> Vec<&'static str> {
    match (req.action, req.method) {
        (Action::Uninstall, _) => vec!["Preparing", "Removing Peripheral Studio", "Removing shortcuts and start-up entry", "Finalising"],
        (Action::Modify, _) => vec!["Preparing", "Registering application shortcuts", "Configuring background startup", "Configuring automatic updates", "Finalising installation"],
        (_, MethodId::Portable) => vec!["Checking system compatibility", "Checking available storage", "Verifying and extracting files", "Verifying installation", "Finalising installation"],
        _ => vec![
            "Checking system compatibility",
            "Detecting existing installations",
            "Checking available storage",
            "Verifying installation files",
            "Installing Peripheral Studio",
            "Registering application shortcuts",
            "Configuring background startup",
            "Configuring automatic updates",
            "Verifying installation",
            "Finalising installation",
        ],
    }
}

fn standard(req: &Request, p: &Payload, rep: &Reporter) -> Result<Outcome, String> {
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

    rep.stage("Checking available storage", &format!("Target folder {}", dir.display()), true);
    let installed = p.manifest.installed_size.get("standard").copied().unwrap_or(0);
    let need = crate::plan::space_needed(installed, existing.is_some());
    let free = sys::free_space(&dir).unwrap_or(u64::MAX);
    rep.op(&format!("{} needed, {} available", sys::mb(need), sys::mb(free)));
    if free < need {
        return Err(format!("Not enough disk space on this drive: {} needed, {} available. Free some space or choose another folder. Nothing was changed.", sys::mb(need), sys::mb(free)));
    }
    if !sys::writable(&dir) {
        return Err(format!("{} cannot be written without administrator rights. Peripheral Studio installs for you only: choose a folder in your user profile. Nothing was changed.", dir.display()));
    }

    rep.stage("Verifying installation files", "Checking the package's integrity while unpacking it", true);
    let tmp = TempDir::new("setup")?;
    let entry = p.entry(SETUP).ok_or("The Windows package is missing from this installer.")?;
    let setup = tmp.0.join("setup.exe");
    {
        let mut f = std::io::BufWriter::new(std::fs::File::create(&setup).map_err(|e| e.to_string())?);
        let mut done = 0u64;
        let total = entry.size;
        p.extract_to(entry, &mut f, &mut |n| {
            done += n;
            rep.amount(done, Some(total), "bytes");
        }, &|| !rep.cancelled())
        .map_err(|e| if e.kind() == std::io::ErrorKind::Interrupted { crate::report::CANCELLED.to_string() } else { e.to_string() })?;
        std::io::Write::flush(&mut f).map_err(|e| e.to_string())?;
    }
    rep.check()?;
    close_running(rep, existing.as_ref().map(|e| Path::new(&e.location)))?;

    // From here files change: no more cancelling. A copy of the old program is kept until the
    // new one is verified, and put back if anything fails.
    rep.stage("Installing Peripheral Studio", "Copying program files", false);
    let backup = match &existing {
        Some(e) if Path::new(&e.location).is_dir() => {
            let b = tmp.0.join("previous");
            sys::copy_tree(Path::new(&e.location), &b).map_err(|e| format!("Could not back up the current installation first, so nothing was changed: {e}"))?;
            rep.line(&format!("Backed up the current installation to {}", b.display()));
            Some((PathBuf::from(&e.location), b))
        }
        _ => None,
    };
    let before = sys::dir_size(&dir);
    let mut cmd = sys::command(&setup);
    cmd.arg("/S");
    if !req.prefs.desktop_shortcut {
        cmd.arg("/NS");
    }
    // NSIS wants /D= last and unquoted, even with spaces.
    {
        use std::os::windows::process::CommandExt;
        cmd.raw_arg(format!("/D={}", dir.display()));
    }
    let fresh = existing.is_none();
    let code = sys::run(cmd, rep, &mut || {
        // Measured: bytes of the new installation on disk so far (an update rewrites the files
        // in place, so only a fresh installation can be counted against its final size).
        if fresh && installed > 0 {
            let now = sys::dir_size(&dir).saturating_sub(before);
            rep.amount(now.min(installed.saturating_sub(1)), Some(installed), "bytes");
        }
    })?;
    let installed_ok = code == 0 && dir.join(EXE).exists();
    if !installed_ok {
        let why = match code {
            2 => "The package refused to install (a newer version may be installed).".to_string(),
            1 => "The package installation was interrupted.".to_string(),
            c => format!("The package installation failed (code {c})."),
        };
        if let Some((loc, b)) = &backup {
            rep.op("Restoring the previous installation");
            let _ = sys::copy_tree(b, loc);
            return Err(format!("{why} Your previous installation and settings were restored."));
        }
        return Err(format!("{why} Your settings were not touched."));
    }

    rep.stage("Registering application shortcuts", "Start menu and desktop", false);
    if !req.prefs.menu_shortcut
        && let Some(m) = menu_folder()
    {
        let _ = std::fs::remove_file(m.join(format!("{PRODUCT}.lnk")));
        let _ = std::fs::remove_dir(&m);
        rep.op("Start menu shortcut left out, as chosen");
    }
    if !req.prefs.desktop_shortcut {
        // /NS skips it, but an earlier installation may have made one.
        if let Some(d) = desktop_link().filter(|d| d.exists()) {
            let _ = std::fs::remove_file(d);
        }
    }

    rep.stage("Configuring background startup", "Saving your start-up choices", false);
    let data = data_dir();
    write_install_prefs(&req.prefs, req.method, &data)?;
    rep.stage("Configuring automatic updates", "Applying your choices with the installed Peripheral Studio", false);
    let exe = dir.join(EXE);
    let code = sys::run({ let mut c = sys::command(&exe); c.arg("--apply-install-settings"); c }, rep, &mut || {})?;
    if code != 0 {
        rep.line("The app could not apply the choices now; it applies them at its first start.");
    }

    rep.stage("Verifying installation", "Checking the installed program and its registration", false);
    let reg = existing_version();
    if reg.as_deref() != Some(p.manifest.version.as_str()) {
        return Err(format!("The installation finished, but Windows lists version {} instead of {}. Run this installer again and choose Repair.", reg.unwrap_or_else(|| "none".into()), p.manifest.version));
    }

    rep.stage("Finalising installation", "Removing temporary files", false);
    drop(tmp);
    Ok(Outcome {
        ok: true,
        message: "Peripheral Studio is ready.".into(),
        version: p.manifest.version.clone(),
        location: Some(dir.display().to_string()),
        launch: Some(launch_target(&dir, MethodId::Standard).display().to_string()),
    })
}

fn existing_version() -> Option<String> {
    reg_str(windows_registry::CURRENT_USER, UNINST, "DisplayVersion")
}

fn portable(req: &Request, p: &Payload, rep: &Reporter) -> Result<Outcome, String> {
    let sysinfo = system();
    rep.stage("Checking system compatibility", &format!("{} · {}", sysinfo.os_label, sysinfo.arch_label), true);
    if !sysinfo.supported {
        return Err(sysinfo.reason.unwrap_or_default());
    }
    let dir = req.dir.clone().map(PathBuf::from).unwrap_or_else(portable_default);
    rep.stage("Checking available storage", &format!("Folder {}", dir.display()), true);
    let total = Payload::total(p.under(PORTABLE));
    let free = sys::free_space(&dir).unwrap_or(u64::MAX);
    if free < total + total / 4 {
        return Err(format!("Not enough disk space: {} needed, {} available. Nothing was changed.", sys::mb(total + total / 4), sys::mb(free)));
    }
    if !sys::writable(&dir) {
        return Err(format!("{} cannot be written. Choose another folder. Nothing was changed.", dir.display()));
    }
    if dir.join(PORTABLE_EXE).exists() && sys::running(PORTABLE_EXE) {
        return Err("A portable Peripheral Studio is running from this folder. Exit it from its tray menu, then try again.".into());
    }
    rep.stage("Verifying and extracting files", "Unpacking and checking every file", true);
    let mut done = 0u64;
    let written = p
        .extract_dir(PORTABLE, &dir, &mut |n| {
            done += n;
            rep.amount(done, Some(total), "bytes");
        }, &|| !rep.cancelled())
        .map_err(|e| if e.kind() == std::io::ErrorKind::Interrupted { crate::report::CANCELLED.to_string() } else { e.to_string() })?;
    rep.stage("Verifying installation", &format!("{} files in place", written.len()), false);
    if !dir.join(PORTABLE_EXE).exists() || !dir.join("portable.txt").exists() {
        return Err("The portable files are incomplete.".into());
    }
    // Choices the portable copy keeps in its own data folder (no login entry, no shortcuts).
    write_install_prefs(&req.prefs.clone().for_portable(), MethodId::Portable, &dir.join("data"))?;
    rep.stage("Finalising installation", "Done", false);
    Ok(Outcome {
        ok: true,
        message: "Peripheral Studio is ready.".into(),
        version: p.manifest.version.clone(),
        location: Some(dir.display().to_string()),
        launch: Some(launch_target(&dir, MethodId::Portable).display().to_string()),
    })
}

fn modify(req: &Request, payload: Option<&Payload>, rep: &Reporter) -> Result<Outcome, String> {
    let e = existing().ok_or("Peripheral Studio is not installed.")?;
    rep.stage("Preparing", &format!("Version {} in {}", e.version, e.location), false);
    let dir = PathBuf::from(&e.location);
    rep.stage("Registering application shortcuts", "Start menu and desktop", false);
    let want_menu = req.prefs.menu_shortcut && !e.menu_shortcut;
    let want_desktop = req.prefs.desktop_shortcut && !e.desktop_shortcut;
    if want_menu || want_desktop {
        // Shortcuts are made by the package: run it again for the installed version (a repair).
        let p = payload.filter(|p| p.manifest.version == e.version).ok_or("Adding shortcuts needs the installer of the installed version. Use Repair or Update instead.")?;
        let tmp = TempDir::new("modify")?;
        let entry = p.entry(SETUP).ok_or("The Windows package is missing from this installer.")?;
        let setup = tmp.0.join("setup.exe");
        let mut f = std::fs::File::create(&setup).map_err(|e| e.to_string())?;
        p.extract_to(entry, &mut f, &mut |_| {}, &|| true).map_err(|e| e.to_string())?;
        drop(f);
        close_running(rep, Some(&dir))?;
        let mut cmd = sys::command(&setup);
        cmd.arg("/S");
        if !req.prefs.desktop_shortcut {
            cmd.arg("/NS");
        }
        {
            use std::os::windows::process::CommandExt;
            cmd.raw_arg(format!("/D={}", dir.display()));
        }
        if sys::run(cmd, rep, &mut || {})? != 0 {
            return Err("The shortcuts could not be created.".into());
        }
    }
    if !req.prefs.menu_shortcut
        && let Some(m) = menu_folder()
    {
        let _ = std::fs::remove_file(m.join(format!("{PRODUCT}.lnk")));
        let _ = std::fs::remove_dir(&m);
    }
    if !req.prefs.desktop_shortcut
        && let Some(d) = desktop_link().filter(|d| d.exists())
    {
        let _ = std::fs::remove_file(d);
    }
    rep.stage("Configuring background startup", "Saving your choices", false);
    write_install_prefs(&req.prefs, MethodId::Standard, &data_dir())?;
    rep.stage("Configuring automatic updates", "Applying them with the installed Peripheral Studio", false);
    if sys::running(EXE) {
        rep.line("Peripheral Studio is running: it applies the choices at its next start.");
    } else {
        let _ = sys::run({ let mut c = sys::command(dir.join(EXE)); c.arg("--apply-install-settings"); c }, rep, &mut || {});
    }
    rep.stage("Finalising installation", "Done", false);
    Ok(Outcome { ok: true, message: "Your changes are saved.".into(), version: e.version, location: Some(e.location.clone()), launch: Some(launch_target(&dir, MethodId::Standard).display().to_string()) })
}

fn uninstall(req: &Request, rep: &Reporter) -> Result<Outcome, String> {
    let e = existing().ok_or("Peripheral Studio is not installed.")?;
    let dir = PathBuf::from(&e.location);
    rep.stage("Preparing", &format!("Version {} in {}", e.version, e.location), false);
    close_running(rep, Some(&dir))?;
    rep.stage("Removing Peripheral Studio", "Running the uninstaller", false);
    let un = dir.join("uninstall.exe");
    if !un.exists() {
        return Err("The uninstaller is missing. Use Repair first, then uninstall.".into());
    }
    let mut cmd = sys::command(&un);
    cmd.arg("/S");
    if req.remove_data {
        cmd.arg("/DELETEAPPDATA");
    }
    {
        // Run in place (not from a temporary copy) so the result can be checked.
        use std::os::windows::process::CommandExt;
        cmd.raw_arg(format!("_?={}", dir.display()));
    }
    let code = sys::run(cmd, rep, &mut || {})?;
    if code != 0 {
        return Err(format!("The uninstaller stopped (code {code}). Peripheral Studio may still be installed; try again."));
    }
    // `_?=` leaves the uninstaller itself and the folder behind.
    let _ = std::fs::remove_file(&un);
    let _ = std::fs::remove_dir(&dir);
    rep.stage("Removing shortcuts and start-up entry", "Checking that nothing was left behind", false);
    if let Some(d) = desktop_link().filter(|d| d.exists()) {
        let _ = std::fs::remove_file(d);
    }
    if req.remove_data {
        let _ = std::fs::remove_dir_all(data_dir());
        if let Some(l) = env_dir("LOCALAPPDATA") {
            let _ = std::fs::remove_dir_all(l.join("PeripheralStudio"));
        }
    }
    rep.stage("Finalising", if req.remove_data { "Settings and profiles were removed" } else { "Your settings and profiles were kept" }, false);
    if existing_version().is_some() {
        return Err("Windows still lists Peripheral Studio as installed. Remove it from Settings › Apps.".into());
    }
    Ok(Outcome {
        ok: true,
        message: if req.remove_data { "Peripheral Studio and its settings were removed.".into() } else { "Peripheral Studio was removed. Your settings and profiles were kept for a later installation.".into() },
        version: e.version,
        location: None,
        launch: None,
    })
}

/// Without the WebView2 runtime this window cannot be drawn: the package's own installer (which
/// brings the runtime with it) is started instead. Returns true when it handled the start.
pub fn fallback_without_webview(payload: Option<&Payload>) -> bool {
    if webview2_present() {
        return false;
    }
    let Some(p) = payload else { return false };
    let Some(entry) = p.entry(SETUP) else { return false };
    let Ok(tmp) = TempDir::new("setup-fallback") else { return false };
    let setup = tmp.0.join("PeripheralStudio-Setup.exe");
    let ok = std::fs::File::create(&setup).ok().and_then(|mut f| p.extract_to(entry, &mut f, &mut |_| {}, &|| true).ok()).is_some();
    if ok {
        log::warn!("WebView2 is missing: starting the package installer, which installs it");
        let _ = std::process::Command::new(&setup).status();
    }
    ok
}
