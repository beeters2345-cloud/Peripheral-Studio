//! Linux (beta): the AppImage for every distribution, the DEB for Debian, Ubuntu and Linux Mint,
//! the RPM for Fedora and openSUSE. Packages go through the system's package manager (so it owns
//! their files and updates them), asking for the password once with pkexec; nothing else runs
//! as root, and the app itself never does.

use std::path::{Path, PathBuf};

use ps_payload::Payload;

use crate::plan::{Action, Existing, LinuxSystem, Method, MethodId, Prefs};
use crate::report::{Outcome, Reporter};
use crate::sys::{self, TempDir};
use crate::{Request, SysInfo};

const APPIMAGE: &str = "linux/PeripheralStudio.AppImage";
const DEB: &str = "linux/peripheral-studio.deb";
const RPM: &str = "linux/peripheral-studio.rpm";
const RULES: &str = "linux/70-peripheral-studio.rules";
const ICON: &str = "linux/peripheral-studio.png";
const PACKAGE: &str = "peripheral-studio";
const BIN: &str = "/usr/bin/peripheral-studio";
const RULES_DEST: &str = "/etc/udev/rules.d/70-peripheral-studio.rules";

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}
fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(fallback))
}
pub fn data_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("PeripheralStudio")
}
fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("PeripheralStudio")
}
fn appimage_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("PeripheralStudio")
}
fn record() -> PathBuf {
    appimage_dir().join("install.json")
}
fn desktop_file() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("applications/peripheral-studio.desktop")
}
fn icon_file() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("icons/hicolor/128x128/apps/peripheral-studio.png")
}

fn which(cmd: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file()))
}

/// AppImages mount themselves with FUSE 2, which newer Ubuntu-based systems leave out; without
/// it they run by unpacking to a temporary folder instead (slower to start, otherwise the same).
fn has_fuse2() -> bool {
    ["/usr/lib/x86_64-linux-gnu/libfuse.so.2", "/lib/x86_64-linux-gnu/libfuse.so.2", "/usr/lib64/libfuse.so.2", "/usr/lib/libfuse.so.2"].iter().any(|p| Path::new(p).exists())
}

pub fn detect() -> LinuxSystem {
    let text = std::fs::read_to_string("/etc/os-release").or_else(|_| std::fs::read_to_string("/usr/lib/os-release")).unwrap_or_default();
    let (id, id_like, pretty) = LinuxSystem::parse_os_release(&text);
    LinuxSystem {
        id,
        id_like,
        pretty,
        has_apt: which("apt-get"),
        has_dpkg: which("dpkg"),
        has_dnf: which("dnf"),
        has_zypper: which("zypper"),
        has_rpm: which("rpm"),
        has_pkexec: which("pkexec"),
        desktop: std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        session: std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
    }
}

pub fn system() -> SysInfo {
    let s = detect();
    let arch = std::env::consts::ARCH;
    let mut label = if s.pretty.is_empty() { "Linux".to_string() } else { s.pretty.clone() };
    if !s.desktop.is_empty() {
        label.push_str(&format!(" · {}", s.desktop.replace(':', " / ")));
    }
    if !s.session.is_empty() {
        label.push_str(&format!(" ({})", if s.session == "x11" { "X11".to_string() } else if s.session == "wayland" { "Wayland".to_string() } else { s.session.clone() }));
    }
    let supported = arch == "x86_64";
    SysInfo {
        os: "linux",
        os_label: label,
        arch: arch.into(),
        arch_label: if arch == "x86_64" { "x64".into() } else { arch.into() },
        beta: true,
        supported,
        reason: (!supported).then(|| format!("The Linux beta is built for x64 only; this computer is {arch}.")),
        note: Some("Linux support is a beta: Ambient Awareness and audio-reactive effects are not available on Linux yet, and devices need the access rule installed below.".into()),
        data_dir: data_dir().display().to_string(),
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Record {
    version: String,
    path: String,
}

pub fn existing() -> Option<Existing> {
    let data = data_dir();
    let has_settings = data.join("settings.json").exists() || data.join("profiles").exists();
    let mk = |version: String, location: String, method: MethodId| Existing { version, location, method, has_settings, data_dir: data.display().to_string(), desktop_shortcut: false, menu_shortcut: desktop_file().exists() || method != MethodId::Appimage };
    // A package installed through the package manager.
    if let Ok(o) = sys::command("dpkg-query").args(["-W", "-f=${Status}|${Version}", PACKAGE]).output() {
        let s = String::from_utf8_lossy(&o.stdout);
        if o.status.success() && s.contains("install ok installed") {
            let v = s.split('|').nth(1).unwrap_or("").split('-').next().unwrap_or("").to_string();
            return Some(mk(v, BIN.into(), MethodId::Deb));
        }
    }
    if let Ok(o) = sys::command("rpm").args(["-q", "--qf", "%{VERSION}", PACKAGE]).output() {
        if o.status.success() {
            return Some(mk(String::from_utf8_lossy(&o.stdout).trim().to_string(), BIN.into(), MethodId::Rpm));
        }
    }
    let r: Record = serde_json::from_slice(&std::fs::read(record()).ok()?).ok()?;
    Path::new(&r.path).exists().then(|| mk(r.version, r.path, MethodId::Appimage))
}

pub fn methods(p: Option<&Payload>) -> Vec<Method> {
    let s = detect();
    let rec = s.recommended();
    let size = |k: &str| p.and_then(|p| p.manifest.installed_size.get(k).copied()).unwrap_or(0);
    let has = |n: &str| p.is_some_and(|p| p.entry(n).is_some());
    let mut out = vec![
        Method {
            id: MethodId::Appimage,
            label: "AppImage",
            description: format!("One file for your user, on any distribution. Updates itself, adds an application menu entry, and needs no password except for the device-access rule.{}", if has_fuse2() { "" } else { " FUSE 2 is not installed, so it starts by unpacking itself (a little slower)." }),
            recommended: rec == MethodId::Appimage,
            available: has(APPIMAGE),
            reason: (!has(APPIMAGE)).then(|| "Not included in this installer.".into()),
            default_dir: Some(appimage_dir().display().to_string()),
            choose_dir: true,
            installed_size: size("appimage"),
            needs_admin: false,
            groups: vec!["menu", "startup", "updates", "udev"],
        },
        Method {
            id: MethodId::Deb,
            label: "DEB package",
            description: "Installed with APT for all users (Debian, Ubuntu, Linux Mint). The device-access rule comes with it; APT can remove it later. Asks for your password.".into(),
            recommended: rec == MethodId::Deb,
            available: has(DEB) && s.deb_ok().is_ok(),
            reason: s.deb_ok().err().or_else(|| (!has(DEB)).then(|| "Not included in this installer.".into())),
            default_dir: None,
            choose_dir: false,
            installed_size: size("deb"),
            needs_admin: true,
            groups: vec!["startup", "updates"],
        },
        Method {
            id: MethodId::Rpm,
            label: "RPM package",
            description: "Installed with DNF or Zypper for all users (Fedora, openSUSE). The device-access rule comes with it. Asks for your password.".into(),
            recommended: rec == MethodId::Rpm,
            available: has(RPM) && s.rpm_ok().is_ok(),
            reason: s.rpm_ok().err().or_else(|| (!has(RPM)).then(|| "Not included in this installer.".into())),
            default_dir: None,
            choose_dir: false,
            installed_size: size("rpm"),
            needs_admin: true,
            groups: vec!["startup", "updates"],
        },
    ];
    // Recommended first, then what can be installed.
    out.sort_by_key(|m| (!m.recommended, !m.available));
    out
}

pub fn launch(target: &str, background: bool) -> Result<(), String> {
    let mut c = std::process::Command::new(target);
    if target.ends_with(".AppImage") && !has_fuse2() {
        c.env("APPIMAGE_EXTRACT_AND_RUN", "1");
    }
    if background {
        c.arg("--background");
    }
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    c.spawn().map(|_| ()).map_err(|e| format!("Could not start Peripheral Studio: {e}"))
}

pub fn stages(req: &Request) -> Vec<&'static str> {
    match (req.action, req.method) {
        (Action::Uninstall, _) => vec!["Preparing", "Removing Peripheral Studio", "Finalising"],
        (Action::Modify, _) => vec!["Preparing", "Configuring device permissions", "Configuring background startup", "Finalising installation"],
        (_, MethodId::Appimage) => vec![
            "Checking system compatibility",
            "Detecting existing installations",
            "Checking available storage",
            "Verifying and extracting files",
            "Registering application shortcuts",
            "Configuring device permissions",
            "Configuring background startup",
            "Verifying installation",
            "Finalising installation",
        ],
        _ => vec![
            "Checking system compatibility",
            "Detecting existing installations",
            "Checking available storage",
            "Verifying installation files",
            "Installing Peripheral Studio",
            "Configuring background startup",
            "Verifying installation",
            "Finalising installation",
        ],
    }
}

fn close_running(rep: &Reporter, exe: Option<&str>) -> Result<(), String> {
    let names = ["peripheral-studio", "PeripheralStudio.AppImage"];
    if !names.iter().any(|n| sys::running(n)) {
        return Ok(());
    }
    rep.insert_stage("Closing Peripheral Studio");
    rep.stage("Closing Peripheral Studio", "Asking the running Peripheral Studio to exit", false);
    if let Some(e) = exe.filter(|e| Path::new(e).exists()) {
        let _ = sys::command(e).arg("--quit").spawn();
    }
    if names.iter().all(|n| sys::wait_gone(n, std::time::Duration::from_secs(15))) {
        Ok(())
    } else {
        Err("Peripheral Studio is still running. Exit it from its tray menu, then try again. Nothing was changed.".into())
    }
}

fn write_install_prefs(prefs: &Prefs, method: MethodId) -> Result<(), String> {
    let d = data_dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    std::fs::write(d.join("install-prefs.json"), serde_json::to_vec_pretty(&prefs.to_app_json(method)).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn extract_one(p: &Payload, name: &str, to: &Path, rep: &Reporter) -> Result<(), String> {
    let e = p.entry(name).ok_or(format!("{name} is missing from this installer."))?;
    let mut f = std::io::BufWriter::new(std::fs::File::create(to).map_err(|e| e.to_string())?);
    let mut done = 0u64;
    p.extract_to(e, &mut f, &mut |n| {
        done += n;
        rep.amount(done, Some(e.size), "bytes");
    }, &|| !rep.cancelled())
    .map_err(|e| if e.kind() == std::io::ErrorKind::Interrupted { crate::report::CANCELLED.to_string() } else { e.to_string() })?;
    std::io::Write::flush(&mut f).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(to, std::fs::Permissions::from_mode(if e.mode & 0o111 != 0 { 0o755 } else { 0o644 }));
    }
    Ok(())
}

/// Runs a root command through pkexec (a graphical password prompt from the desktop's polkit
/// agent). Arguments are passed as `$1`… so paths are never re-parsed by the shell.
fn as_root(script: &str, args: &[&str], rep: &Reporter, what: &str) -> Result<(), String> {
    rep.op(&format!("{what}: your system asks for your password"));
    let mut c = sys::command("pkexec");
    c.args(["sh", "-c", script, "sh"]).args(args);
    match sys::run(c, rep, &mut || {})? {
        0 => Ok(()),
        126 | 127 => Err("The password prompt was cancelled or refused. Nothing was changed.".into()),
        code => Err(format!("{what} failed (code {code}). The installation details show why.")),
    }
}

pub fn run(req: &Request, payload: Option<&Payload>, rep: &Reporter) -> Result<Outcome, String> {
    if req.action == Action::Uninstall {
        return uninstall(req, rep);
    }
    if req.action == Action::Modify {
        return modify(req, payload, rep);
    }
    let p = payload.ok_or("This installer has no Peripheral Studio files inside (damaged download).")?;
    let info = system();
    rep.stage("Checking system compatibility", &info.os_label, true);
    if !info.supported {
        return Err(info.reason.unwrap_or_default());
    }
    rep.stage("Detecting existing installations", "Asking the package manager", true);
    let existing = existing();
    if let Some(e) = &existing {
        rep.op(&format!("Found version {} ({:?}) at {}", e.version, e.method, e.location));
        if crate::plan::newer(&e.version, &p.manifest.version) {
            return Err(format!("Version {} is installed, which is newer than this installer ({}). It was left unchanged.", e.version, p.manifest.version));
        }
        if e.method != req.method && req.action == Action::Install {
            return Err(format!("Peripheral Studio is already installed as {:?}. Uninstall it first to switch to another method.", e.method));
        }
    } else {
        rep.op("No existing installation");
    }
    match req.method {
        MethodId::Appimage => appimage(req, p, rep, existing.as_ref()),
        MethodId::Deb | MethodId::Rpm => package(req, p, rep),
        _ => Err("This method is not available on Linux.".into()),
    }
}

fn appimage(req: &Request, p: &Payload, rep: &Reporter, existing: Option<&Existing>) -> Result<Outcome, String> {
    let dir = match existing {
        Some(e) if e.method == MethodId::Appimage && req.action != Action::Reinstall => Path::new(&e.location).parent().map(Path::to_path_buf).unwrap_or_else(appimage_dir),
        _ => req.dir.clone().map(PathBuf::from).unwrap_or_else(appimage_dir),
    };
    let target = dir.join("PeripheralStudio.AppImage");
    rep.stage("Checking available storage", &format!("Folder {}", dir.display()), true);
    let size = p.entry(APPIMAGE).map(|e| e.size).unwrap_or(0);
    let free = sys::free_space(&dir).unwrap_or(u64::MAX);
    if free < size * 2 {
        return Err(format!("Not enough disk space: {} needed, {} available. Nothing was changed.", sys::mb(size * 2), sys::mb(free)));
    }
    if !sys::writable(&dir) {
        return Err(format!("{} cannot be written. Choose a folder in your home folder.", dir.display()));
    }
    rep.stage("Verifying and extracting files", "Unpacking and checking the AppImage", true);
    let created = !dir.exists();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let staging = dir.join(".PeripheralStudio.AppImage.new");
    // Until the new AppImage is in place, a failure leaves the computer as it was.
    let undo = |staging: &Path| {
        let _ = std::fs::remove_file(staging);
        if created {
            let _ = std::fs::remove_dir(&dir);
        }
    };
    extract_one(p, APPIMAGE, &staging, rep).inspect_err(|_| undo(&staging))?;
    if rep.cancelled() {
        undo(&staging);
        return Err(crate::report::CANCELLED.into());
    }
    close_running(rep, existing.map(|e| e.location.as_str())).inspect_err(|_| undo(&staging))?;
    rep.cancellable(false);
    // Replaced in one step: the old AppImage stays until the new one is complete.
    std::fs::rename(&staging, &target).map_err(|e| format!("Could not put the AppImage in place: {e}"))?;
    if let Some(parent) = record().parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(record(), serde_json::to_vec(&Record { version: p.manifest.version.clone(), path: target.display().to_string() }).unwrap_or_default()).map_err(|e| e.to_string())?;

    rep.stage("Registering application shortcuts", "Application menu entry", false);
    if req.prefs.menu_shortcut {
        if let Some(parent) = icon_file().parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if p.entry(ICON).is_some() {
            let _ = extract_one(p, ICON, &icon_file(), rep);
        }
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Peripheral Studio\nComment=Lighting and device control for gaming peripherals\nExec={}\"{}\" %U\nIcon=peripheral-studio\nCategories=Utility;Settings;HardwareSettings;\nTerminal=false\nStartupWMClass=peripheral-studio\n",
            if has_fuse2() { "" } else { "env APPIMAGE_EXTRACT_AND_RUN=1 " },
            target.display()
        );
        if let Some(parent) = desktop_file().parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(desktop_file(), entry).map_err(|e| e.to_string())?;
        let _ = sys::command("update-desktop-database").arg(desktop_file().parent().unwrap()).output();
    } else {
        let _ = std::fs::remove_file(desktop_file());
    }

    rep.stage("Configuring device permissions", "Device-access rule for supported peripherals", false);
    if req.prefs.udev_rules {
        install_rules(p, rep)?;
    } else {
        rep.op("Skipped, as chosen (devices stay unreachable until the rule is installed)");
    }

    rep.stage("Configuring background startup", "Saving your choices", false);
    write_install_prefs(&req.prefs, MethodId::Appimage)?;
    // Applied by the installed AppImage itself, so the login entry points at it.
    let code = sys::run({ let mut c = sys::command(&target); c.args(["--appimage-extract-and-run", "--apply-install-settings"]); c.env("APPIMAGE", &target); c }, rep, &mut || {})?;
    if code != 0 {
        rep.line("The app applies your choices at its first start instead.");
    }
    rep.stage("Verifying installation", "Checking the installed AppImage", false);
    let ok = std::fs::metadata(&target).map(|m| m.len() == size).unwrap_or(false);
    if !ok {
        return Err("The installed AppImage does not match the package. Run the installer again.".into());
    }
    rep.stage("Finalising installation", "Done", false);
    Ok(Outcome { ok: true, message: "Peripheral Studio is ready.".into(), version: p.manifest.version.clone(), location: Some(target.display().to_string()), launch: Some(target.display().to_string()) })
}

fn install_rules(p: &Payload, rep: &Reporter) -> Result<(), String> {
    let tmp = TempDir::new("udev")?;
    let rules = tmp.0.join("70-peripheral-studio.rules");
    extract_one(p, RULES, &rules, rep)?;
    let current = std::fs::read(RULES_DEST).ok();
    if current.as_deref() == std::fs::read(&rules).ok().as_deref() {
        rep.op("Already installed and up to date");
        return Ok(());
    }
    let r = rules.display().to_string();
    as_root(
        r#"install -m 0644 "$1" /etc/udev/rules.d/70-peripheral-studio.rules && udevadm control --reload-rules && udevadm trigger --subsystem-match=hidraw --subsystem-match=usb || true"#,
        &[&r],
        rep,
        "Installing the device-access rule",
    )
}

fn package(req: &Request, p: &Payload, rep: &Reporter) -> Result<Outcome, String> {
    let deb = req.method == MethodId::Deb;
    rep.stage("Checking available storage", "System folders", true);
    let size = p.manifest.installed_size.get(if deb { "deb" } else { "rpm" }).copied().unwrap_or(0);
    let free = sys::free_space(Path::new("/usr")).unwrap_or(u64::MAX);
    if free < size * 2 {
        return Err(format!("Not enough disk space: {} needed, {} available.", sys::mb(size * 2), sys::mb(free)));
    }
    rep.stage("Verifying installation files", "Unpacking and checking the package", true);
    let tmp = TempDir::new("pkg")?;
    let file = tmp.0.join(if deb { "peripheral-studio.deb" } else { "peripheral-studio.rpm" });
    extract_one(p, if deb { DEB } else { RPM }, &file, rep)?;
    rep.check()?;
    close_running(rep, Some(BIN))?;
    rep.stage("Installing Peripheral Studio", if deb { "Installing with APT (dependencies included)" } else { "Installing with the package manager" }, false);
    let f = file.display().to_string();
    // The package carries the device-access rule; reloading udev applies it without replugging.
    let script = if deb {
        r#"apt-get install -y --allow-downgrades=no "$1" 2>&1 || exit $?; udevadm control --reload-rules; udevadm trigger --subsystem-match=hidraw --subsystem-match=usb; exit 0"#
    } else if which("dnf") {
        r#"dnf install -y "$1" 2>&1 || exit $?; udevadm control --reload-rules; udevadm trigger --subsystem-match=hidraw --subsystem-match=usb; exit 0"#
    } else {
        r#"zypper --non-interactive install --allow-unsigned-rpm "$1" 2>&1 || exit $?; udevadm control --reload-rules; udevadm trigger --subsystem-match=hidraw --subsystem-match=usb; exit 0"#
    };
    // APT has no "--allow-downgrades=no"; the newer-version check above already prevents a downgrade.
    let script = script.replace(" --allow-downgrades=no", "");
    as_root(&script, &[&f], rep, "Installing the package")?;
    rep.stage("Configuring background startup", "Saving your choices", false);
    write_install_prefs(&req.prefs, req.method)?;
    let _ = sys::run({ let mut c = sys::command(BIN); c.arg("--apply-install-settings"); c }, rep, &mut || {});
    rep.stage("Verifying installation", "Asking the package manager", false);
    let e = existing().filter(|e| e.version == p.manifest.version).ok_or("The package manager does not list the new version. The installation details show what happened.")?;
    rep.stage("Finalising installation", "Done", false);
    drop(tmp);
    Ok(Outcome { ok: true, message: "Peripheral Studio is ready.".into(), version: e.version, location: Some(BIN.into()), launch: Some(BIN.into()) })
}

fn modify(req: &Request, payload: Option<&Payload>, rep: &Reporter) -> Result<Outcome, String> {
    let e = existing().ok_or("Peripheral Studio is not installed.")?;
    rep.stage("Preparing", &format!("Version {} ({:?})", e.version, e.method), false);
    rep.stage("Configuring device permissions", "Device-access rule", false);
    if e.method == MethodId::Appimage && req.prefs.udev_rules {
        if let Some(p) = payload {
            install_rules(p, rep)?;
        }
    }
    rep.stage("Configuring background startup", "Saving your choices", false);
    write_install_prefs(&req.prefs, e.method)?;
    rep.stage("Finalising installation", "Your choices apply at the next start of Peripheral Studio", false);
    Ok(Outcome { ok: true, message: "Your changes are saved.".into(), version: e.version, location: Some(e.location.clone()), launch: Some(e.location) })
}

fn uninstall(req: &Request, rep: &Reporter) -> Result<Outcome, String> {
    let e = existing().ok_or("Peripheral Studio is not installed.")?;
    rep.stage("Preparing", &format!("Version {} ({:?})", e.version, e.method), false);
    close_running(rep, Some(&e.location))?;
    rep.stage("Removing Peripheral Studio", "Removing the program", false);
    match e.method {
        MethodId::Deb => as_root(r#"apt-get remove -y "$1" 2>&1"#, &[PACKAGE], rep, "Removing the package")?,
        MethodId::Rpm if which("dnf") => as_root(r#"dnf remove -y "$1" 2>&1"#, &[PACKAGE], rep, "Removing the package")?,
        MethodId::Rpm => as_root(r#"zypper --non-interactive remove "$1" 2>&1"#, &[PACKAGE], rep, "Removing the package")?,
        _ => {
            let _ = std::fs::remove_file(&e.location);
            if let Some(d) = Path::new(&e.location).parent() {
                let _ = std::fs::remove_dir(d); // only when empty
            }
            let _ = std::fs::remove_file(desktop_file());
            let _ = std::fs::remove_file(icon_file());
            let _ = std::fs::remove_file(record());
            if Path::new(RULES_DEST).exists() {
                // Optional: the rule only grants access to the supported devices; keep it if the
                // password prompt is declined.
                if as_root(r#"rm -f /etc/udev/rules.d/70-peripheral-studio.rules && udevadm control --reload-rules"#, &[], rep, "Removing the device-access rule").is_err() {
                    rep.line("The device-access rule was kept (the password prompt was declined).");
                }
            }
        }
    }
    let autostart = xdg("XDG_CONFIG_HOME", ".config").join("autostart/Peripheral Studio.desktop");
    let _ = std::fs::remove_file(autostart);
    if req.remove_data {
        let _ = std::fs::remove_dir_all(data_dir());
        let _ = std::fs::remove_dir_all(cache_dir());
    }
    rep.stage("Finalising", if req.remove_data { "Settings and profiles were removed" } else { "Your settings and profiles were kept" }, false);
    Ok(Outcome {
        ok: true,
        message: if req.remove_data { "Peripheral Studio and its settings were removed.".into() } else { "Peripheral Studio was removed. Your settings and profiles were kept.".into() },
        version: e.version,
        location: None,
        launch: None,
    })
}
