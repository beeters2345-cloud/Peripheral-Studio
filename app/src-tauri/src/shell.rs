//! The application shell around the lighting service: how Peripheral Studio starts (silently at
//! sign-in or with a window), the tray menu, what closing the window does, the login entry, the
//! preferences the installer leaves behind, the first-run guide and start-up timings.
//!
//! A background start (`--background`, `--startup` or the older `--minimized`) creates no window
//! at all: devices are found and lighting is restored by the backend, and the interface (with its
//! web view) is created only when the owner opens it. Hiding the window later suspends its web view.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Manager};

use crate::lighting::Lighting;
use crate::updates::{Phase, Updates};

pub const APP_NAME: &str = "Peripheral Studio";
/// Arguments the login entry starts the app with.
pub const BACKGROUND_ARG: &str = "--background";

// ---- launch arguments ----------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LaunchMode {
    /// Start without a window (sign-in, or the installer's "start in the background").
    pub background: bool,
    /// Ask a running copy to exit cleanly (used by the installer before it replaces files).
    pub quit: bool,
    /// Apply the installer's preferences and exit without starting.
    pub apply_install: bool,
    /// Open the window on a Settings page (the tray's Settings item, from a second start).
    pub settings: bool,
}

pub fn launch_mode<I: IntoIterator<Item = S>, S: AsRef<str>>(args: I) -> LaunchMode {
    let mut m = LaunchMode::default();
    for a in args {
        match a.as_ref() {
            "--background" | "--startup" | "--minimized" | "--hidden" => m.background = true,
            "--quit" => m.quit = true,
            "--apply-install-settings" => m.apply_install = true,
            "--settings" => m.settings = true,
            _ => {}
        }
    }
    m
}

// ---- start-up timings ------------------------------------------------------------------------

static START: OnceLock<Instant> = OnceLock::new();
static MARKS: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());

/// Call first thing in `main`.
pub fn start_clock() {
    let _ = START.set(Instant::now());
}

/// Records (and logs) how long after process start something happened.
pub fn mark(what: &str) {
    let ms = START.get().map(|s| s.elapsed().as_millis() as u64).unwrap_or(0);
    log::info!("startup: {what} after {ms} ms");
    if let Ok(mut m) = MARKS.lock()
        && m.len() < 64
    {
        m.push((what.to_string(), ms));
    }
}

/// Marks once per name (for events that repeat, such as device scans).
pub fn mark_once(what: &str) {
    let seen = MARKS.lock().map(|m| m.iter().any(|(w, _)| w == what)).unwrap_or(true);
    if !seen {
        mark(what);
    }
}

#[derive(Serialize)]
pub struct Metric {
    pub what: String,
    pub ms: u64,
}

#[tauri::command]
pub fn startup_metrics() -> Vec<Metric> {
    MARKS.lock().map(|m| m.iter().map(|(w, ms)| Metric { what: w.clone(), ms: *ms }).collect()).unwrap_or_default()
}

// ---- preferences -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ShellPrefs {
    /// Closing the window keeps Peripheral Studio running in the tray (lighting keeps running).
    pub close_to_tray: bool,
    /// Apply each device's active lighting profile automatically when it connects.
    pub restore_lighting: bool,
    /// The login entry starts without a window.
    pub start_silently: bool,
    /// The first-run guide was finished or skipped.
    pub onboarded: bool,
    /// The installer already asked about start-up and updates (the guide skips those steps).
    pub installer_answered: bool,
    /// Global shortcuts: action → combination (shortcuts.rs). None by default.
    pub shortcuts: std::collections::BTreeMap<String, String>,
}

impl Default for ShellPrefs {
    fn default() -> Self {
        Self { close_to_tray: true, restore_lighting: true, start_silently: true, onboarded: false, installer_answered: false, shortcuts: Default::default() }
    }
}

fn prefs_path() -> PathBuf {
    ps_profiles::paths::data_root().join("shell.json")
}

/// The installer writes this file; the app applies it once and deletes it.
fn install_prefs_path() -> PathBuf {
    ps_profiles::paths::data_root().join("install-prefs.json")
}

static PREFS: Mutex<Option<ShellPrefs>> = Mutex::new(None);
static PAUSED: AtomicBool = AtomicBool::new(false);

/// Reads the preferences. A copy that has run before (settings or profiles exist) but has no
/// shell preferences yet is an upgrade: it never sees the first-run guide.
fn load() -> ShellPrefs {
    match std::fs::read(prefs_path()) {
        Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
        Err(_) => {
            let root = ps_profiles::paths::data_root();
            let used = root.join("settings.json").exists() || root.join("profiles").exists() || root.join("updates.json").exists();
            ShellPrefs { onboarded: used, ..Default::default() }
        }
    }
}

/// Saves the global shortcuts (shortcuts.rs).
pub fn set_shortcuts(shortcuts: std::collections::BTreeMap<String, String>) -> Result<(), String> {
    store(&ShellPrefs { shortcuts, ..prefs() })
}

pub fn prefs() -> ShellPrefs {
    let mut g = PREFS.lock().expect("shell prefs");
    g.get_or_insert_with(load).clone()
}

fn store(p: &ShellPrefs) -> Result<(), String> {
    let path = prefs_path();
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    *PREFS.lock().map_err(|_| "shell prefs lock")? = Some(p.clone());
    Ok(())
}

/// Whether newly connected devices get their active profile now.
pub fn auto_restore() -> bool {
    !PAUSED.load(Ordering::Relaxed) && prefs().restore_lighting
}

pub fn set_paused(on: bool) {
    PAUSED.store(on, Ordering::Relaxed);
}

pub fn paused() -> bool {
    PAUSED.load(Ordering::Relaxed)
}

// ---- the login entry -------------------------------------------------------------------------

/// The login entry, built like tauri-plugin-autostart's (same name, so entries made by older
/// versions are found and replaced): the Windows Run key, an XDG autostart file on Linux, a
/// LaunchAgent on macOS.
fn login_item(silent: bool) -> Result<auto_launch::AutoLaunch, String> {
    let mut b = auto_launch::AutoLaunchBuilder::new();
    b.set_app_name(APP_NAME);
    let args: &[&str] = if silent { &[BACKGROUND_ARG] } else { &[] };
    b.set_args(args);
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    #[cfg(target_os = "linux")]
    let path = std::env::var("APPIMAGE").ok().filter(|p| !p.is_empty()).unwrap_or_else(|| exe.display().to_string());
    #[cfg(target_os = "macos")]
    let path = {
        b.set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent);
        exe.canonicalize().unwrap_or(exe).display().to_string()
    };
    #[cfg(windows)]
    let path = {
        // Always the user's own Run key. The library's default tries the machine-wide key first,
        // which succeeds whenever the app runs elevated and then starts it for every user.
        b.set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser);
        exe.display().to_string()
    };
    b.set_app_path(&path);
    b.build().map_err(|e| e.to_string())
}

pub fn login_enabled() -> Result<bool, String> {
    login_item(true)?.is_enabled().map_err(|e| e.to_string())
}

/// Turns the login entry on or off. A portable copy may be started at login too, but only when
/// the owner turns it on here; the installer never does that for portable copies.
pub fn set_login(on: bool) -> Result<bool, String> {
    let item = login_item(prefs().start_silently)?;
    if on {
        // Replace an older entry (other arguments) rather than keeping both.
        let _ = item.disable();
        item.enable().map_err(|e| e.to_string())?;
    } else if item.is_enabled().unwrap_or(false) {
        item.disable().map_err(|e| e.to_string())?;
    }
    item.is_enabled().map_err(|e| e.to_string())
}

// ---- preferences the installer leaves behind ---------------------------------------------------

/// What the installer asked. Every field is optional: only what was shown is applied.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct InstallPrefs {
    pub launch_at_login: Option<bool>,
    pub start_silently: Option<bool>,
    pub close_to_tray: Option<bool>,
    pub restore_lighting: Option<bool>,
    pub auto_check: Option<bool>,
    pub auto_download: Option<bool>,
    pub notify_ready: Option<bool>,
    pub show_notes: Option<bool>,
    pub prereleases: Option<bool>,
}

/// Applies a pending `install-prefs.json` (runs before the app starts, and on its own with
/// `--apply-install-settings`). Returns what was applied, for the log.
pub fn apply_install_prefs() -> Option<InstallPrefs> {
    let path = install_prefs_path();
    let bytes = std::fs::read(&path).ok()?;
    let ip: InstallPrefs = match serde_json::from_slice(&bytes) {
        Ok(p) => p,
        Err(e) => {
            log::warn!("installer preferences could not be read ({e}); ignored");
            let _ = std::fs::remove_file(&path);
            return None;
        }
    };
    let mut p = prefs();
    if let Some(v) = ip.close_to_tray {
        p.close_to_tray = v;
    }
    if let Some(v) = ip.restore_lighting {
        p.restore_lighting = v;
    }
    if let Some(v) = ip.start_silently {
        p.start_silently = v;
    }
    p.installer_answered = true;
    if let Err(e) = store(&p) {
        log::warn!("could not save the installer's preferences: {e}");
        return None;
    }
    crate::updates::apply_install_prefs(&ip);
    if let Some(on) = ip.launch_at_login {
        match set_login(on) {
            Ok(now) => log::info!("login entry {}", if now { "on" } else { "off" }),
            Err(e) => log::warn!("could not change the login entry: {e}"),
        }
    }
    let _ = std::fs::remove_file(&path);
    Some(ip)
}

// ---- commands ----------------------------------------------------------------------------------

#[derive(Serialize)]
pub struct ShellState {
    pub prefs: ShellPrefs,
    pub login: Option<bool>,
    pub paused: bool,
    pub portable: bool,
}

#[tauri::command]
pub fn shell_state() -> ShellState {
    ShellState { prefs: prefs(), login: login_enabled().ok(), paused: paused(), portable: ps_profiles::paths::is_portable() }
}

#[tauri::command]
pub fn shell_prefs_set(app: AppHandle, prefs: ShellPrefs) -> Result<ShellState, String> {
    let before = self::prefs();
    // Shortcuts have their own command, so a page holding older preferences cannot undo them.
    let prefs = ShellPrefs { shortcuts: before.shortcuts.clone(), ..prefs };
    store(&prefs)?;
    // The login entry carries the "start silently" choice in its arguments.
    if before.start_silently != prefs.start_silently && login_enabled().unwrap_or(false) {
        set_login(true)?;
    }
    refresh_tray(&app);
    Ok(shell_state())
}

#[tauri::command]
pub fn autostart_get() -> Result<bool, String> {
    login_enabled()
}

#[tauri::command]
pub fn autostart_set(on: bool) -> Result<bool, String> {
    set_login(on)
}

/// A page the window should open on (set by the tray before the window exists).
static PENDING_NAV: Mutex<Option<String>> = Mutex::new(None);

#[tauri::command]
pub fn take_pending_nav() -> Option<String> {
    PENDING_NAV.lock().ok().and_then(|mut p| p.take())
}

// ---- the window --------------------------------------------------------------------------------

/// Shows the main window, creating it (and its web view) the first time.
pub fn show_main(app: &AppHandle) {
    SHOWN.fetch_add(1, Ordering::SeqCst);
    let w = match app.get_webview_window("main") {
        Some(w) => w,
        None => {
            let Some(cfg) = app.config().app.windows.iter().find(|w| w.label == "main").cloned() else { return };
            let t = Instant::now();
            match tauri::WebviewWindowBuilder::from_config(app, &cfg).and_then(|b| b.build()) {
                Ok(w) => {
                    log::info!("window: created with its web view in {} ms", t.elapsed().as_millis());
                    mark_once("window created");
                    w
                }
                Err(e) => {
                    log::error!("could not open the window: {e}");
                    return;
                }
            }
        }
    };
    set_webview_active(&w, true);
    if cfg!(feature = "simulation") {
        return;
    }
    let _ = w.show();
    let _ = w.unminimize();
    let _ = w.set_focus();
    let _ = app.emit("window-shown", ());
}

/// Opens the window on a page ("settings", "updates").
pub fn open_page(app: &AppHandle, page: &str) {
    if let Ok(mut p) = PENDING_NAV.lock() {
        *p = Some(page.to_string());
    }
    let existed = app.get_webview_window("main").is_some();
    show_main(app);
    if existed {
        let _ = app.emit("navigate", page);
    }
}

/// How long a hidden window keeps its web view, so that opening it again soon is instant.
const RELEASE_AFTER: std::time::Duration = std::time::Duration::from_secs(5 * 60);
/// Counts showing and hiding, so a release that was planned before the window came back is dropped.
static SHOWN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Hides the window and lets its web view sleep: no rendering, timers or animations while hidden.
/// If it stays hidden, the web view is closed and its memory (about 300 MB) given back; the
/// lighting runs in this process and does not notice. Opening the window makes a new one.
pub fn hide_main(w: &tauri::WebviewWindow) {
    let _ = w.hide();
    set_webview_active(w, false);
    let turn = SHOWN.fetch_add(1, Ordering::SeqCst) + 1;
    let app = w.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(RELEASE_AFTER).await;
        let app2 = app.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(w) = app2.get_webview_window("main") else { return };
            if SHOWN.load(Ordering::SeqCst) != turn || w.is_visible().unwrap_or(true) {
                return;
            }
            if let Some(svc) = app2.try_state::<Arc<Lighting>>() {
                svc.forget_interface();
            }
            log::info!("window: hidden for a while; its web view was released");
            let _ = w.destroy();
        });
    });
}

#[cfg(windows)]
fn set_webview_active(w: &tauri::WebviewWindow, active: bool) {
    let _ = w.with_webview(move |wv| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19,
        };
        use windows::core::Interface;
        let ctl = wv.controller();
        // Hidden WebView2s keep rendering unless told: invisible = no frames, and the page's
        // visibilitychange handlers pause previews.
        let _ = ctl.SetIsVisible(active);
        if let Ok(core) = ctl.CoreWebView2()
            && let Ok(c19) = core.cast::<ICoreWebView2_19>()
        {
            let level = if active { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW };
            let _ = c19.SetMemoryUsageTargetLevel(level);
        }
    });
}

#[cfg(not(windows))]
fn set_webview_active(_w: &tauri::WebviewWindow, _active: bool) {}

/// What the window's close button does: hide to the tray, or quit.
pub fn on_close_requested(w: &tauri::WebviewWindow) -> bool {
    if prefs().close_to_tray {
        hide_main(w);
        true
    } else {
        quit(w.app_handle());
        false
    }
}

/// Exits cleanly: devices go back to their own effects, a staged update may finish (see `on_exit`).
pub fn quit(app: &AppHandle) {
    if let Some(u) = app.try_state::<Arc<Updates>>() {
        u.quitting();
    }
    app.exit(0);
}

// ---- the tray ----------------------------------------------------------------------------------

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::with_id(app, "show", "Open Peripheral Studio", true, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    // Active profile per connected lighting device, with the other profiles to switch to.
    let svc = app.try_state::<Arc<Lighting>>().map(|s| s.inner().clone());
    let devices = svc.as_ref().map(|s| s.lighting_devices()).unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    let mut any = false;
    for (_, adapter, name) in &devices {
        if !seen.insert(adapter.clone()) {
            continue; // one entry per model: profiles belong to the model
        }
        let Some(svc) = svc.as_ref() else { continue };
        let Ok((list, active)) = svc.profiles(adapter) else { continue };
        let active_name = active.as_ref().and_then(|id| list.iter().find(|p| &p.id == id)).map(|p| p.name.clone());
        let label = match &active_name {
            Some(n) => format!("{name}: {n}"),
            None => format!("{name}: no active profile"),
        };
        let sub = Submenu::with_id(app, format!("dev:{adapter}"), label, !list.is_empty())?;
        for p in &list {
            let checked = active.as_deref() == Some(p.id.as_str());
            sub.append(&CheckMenuItem::with_id(app, format!("profile\u{1f}{adapter}\u{1f}{}", p.id), &p.name, true, checked, None::<&str>)?)?;
        }
        menu.append(&sub)?;
        any = true;
    }
    if !any {
        menu.append(&MenuItem::with_id(app, "none", "No lighting devices connected", false, None::<&str>)?)?;
    }
    let pause_label = if paused() { "Resume lighting effects" } else { "Pause lighting effects" };
    menu.append(&MenuItem::with_id(app, "pause", pause_label, any || paused(), None::<&str>)?)?;
    if app.try_state::<Arc<crate::peripherals::Peripherals>>().is_some_and(|p| p.any_changed()) {
        menu.append(&MenuItem::with_id(app, "restore-buttons", "Restore mouse buttons", true, None::<&str>)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;

    let ready = app
        .try_state::<Arc<Updates>>()
        .map(|u| u.snapshot())
        .and_then(|s| (s.status.phase == Phase::Ready).then_some(s.status.version).flatten());
    match &ready {
        Some(v) => menu.append(&MenuItem::with_id(app, "restart-update", format!("Restart to update to {v}"), true, None::<&str>)?)?,
        None => {
            let can = app.try_state::<Arc<Updates>>().is_some_and(|u| u.checks_enabled());
            menu.append(&MenuItem::with_id(app, "check", "Check for updates", can, None::<&str>)?)?
        }
    }
    menu.append(&MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "quit", "Exit Peripheral Studio", true, None::<&str>)?)?;
    Ok(menu)
}

/// Rebuilds the tray menu and tooltip (devices, profiles, pause state or update state changed).
pub fn refresh_tray(app: &AppHandle) {
    let Some(tray) = app.tray_by_id("main") else { return };
    match build_menu(app) {
        Ok(m) => {
            let _ = tray.set_menu(Some(m));
        }
        Err(e) => log::warn!("tray menu: {e}"),
    }
    let ready = app.try_state::<Arc<Updates>>().is_some_and(|u| u.snapshot().status.phase == Phase::Ready);
    let tip = if ready {
        "Peripheral Studio: update ready"
    } else if paused() {
        "Peripheral Studio: lighting paused"
    } else {
        "Peripheral Studio"
    };
    let _ = tray.set_tooltip(Some(tip));
}

/// Switches every connected device to its next (or previous) profile.
pub fn step_profiles(app: &AppHandle, by: isize) {
    let Some(svc) = app.try_state::<Arc<Lighting>>() else { return };
    let adapters: std::collections::BTreeSet<String> = svc.lighting_devices().into_iter().map(|d| d.1).collect();
    for adapter in adapters {
        let Ok((list, active)) = svc.profiles(&adapter) else { continue };
        let ids: Vec<&str> = list.iter().map(|p| p.id.as_str()).collect();
        if let Some(id) = step(&ids, active.as_deref(), by) {
            switch_profile(app, &adapter, id);
        }
    }
    refresh_tray(app);
}

/// The profile `by` places after the active one, going round. None when there is nothing to switch to.
fn step<'a>(ids: &[&'a str], active: Option<&str>, by: isize) -> Option<&'a str> {
    let at = ids.iter().position(|i| Some(*i) == active);
    let next = match at {
        Some(i) => (i as isize + by).rem_euclid(ids.len() as isize) as usize,
        None => 0,
    };
    (at != Some(next)).then(|| ids.get(next).copied()).flatten()
}

fn switch_profile(app: &AppHandle, adapter: &str, id: &str) {
    let Some(svc) = app.try_state::<Arc<Lighting>>() else { return };
    set_paused(false);
    if let Err(e) = svc.activate_and_apply(adapter, id) {
        log::warn!("profile switch: {e}");
    }
    let _ = app.emit("profiles-changed", adapter);
}

pub fn on_menu(app: &AppHandle, id: &str) {
    match id {
        "show" => show_main(app),
        "settings" => open_page(app, "settings"),
        "quit" => quit(app),
        "pause" => {
            if let Some(svc) = app.try_state::<Arc<Lighting>>() {
                if paused() { svc.resume_all() } else { svc.pause_all() }
            }
            refresh_tray(app);
        }
        "restore-buttons" => {
            if let Some(p) = app.try_state::<Arc<crate::peripherals::Peripherals>>() {
                let (p, app) = (p.inner().clone(), app.clone());
                std::thread::spawn(move || {
                    for e in p.restore_all() {
                        log::warn!("restoring the mouse buttons: {e}");
                    }
                    refresh_tray(&app);
                });
            }
        }
        "check" => {
            if let Some(u) = app.try_state::<Arc<Updates>>() {
                let u = u.inner().clone();
                tauri::async_runtime::spawn(async move {
                    let _ = u.check(true).await;
                });
            }
        }
        "restart-update" => {
            if let Some(u) = app.try_state::<Arc<Updates>>() {
                let u = u.inner().clone();
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = u.install(true).await {
                        log::warn!("update from the tray failed: {e}");
                        open_page(&app, "updates");
                    }
                });
            }
        }
        other => {
            let mut parts = other.split('\u{1f}');
            if let (Some("profile"), Some(adapter), Some(pid)) = (parts.next(), parts.next(), parts.next()) {
                switch_profile(app, adapter, pid);
                refresh_tray(app);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_arguments() {
        assert!(launch_mode(["app", "--minimized"]).background, "the old login entry still starts silently");
        assert!(launch_mode(["app", "--background"]).background);
        assert!(launch_mode(["app", "--startup"]).background);
        assert_eq!(launch_mode(["app"]), LaunchMode::default());
        let m = launch_mode(["app", "--quit"]);
        assert!(m.quit && !m.background);
        assert!(launch_mode(["app", "--apply-install-settings"]).apply_install);
        assert!(launch_mode(["app", "--settings"]).settings);
    }

    #[test]
    fn profiles_go_round() {
        let ids = ["a", "b", "c"];
        assert_eq!(step(&ids, Some("a"), 1), Some("b"));
        assert_eq!(step(&ids, Some("c"), 1), Some("a"));
        assert_eq!(step(&ids, Some("a"), -1), Some("c"));
        assert_eq!(step(&ids, None, 1), Some("a"));
        assert_eq!(step(&["a"], Some("a"), 1), None, "a single active profile is not applied again");
        assert_eq!(step(&[], None, 1), None);
    }

    #[test]
    fn install_prefs_parse_partially() {
        let p: InstallPrefs = serde_json::from_str(r#"{"launch_at_login":true,"prereleases":false}"#).unwrap();
        assert_eq!(p.launch_at_login, Some(true));
        assert_eq!(p.prereleases, Some(false));
        assert_eq!(p.close_to_tray, None, "unasked questions stay unchanged");
    }

    #[test]
    fn defaults_match_the_recommended_installation() {
        let p = ShellPrefs::default();
        assert!(p.close_to_tray && p.restore_lighting && p.start_silently);
        assert!(!p.onboarded && !p.installer_answered);
        // Old files without the new fields keep the recommended behaviour.
        let old: ShellPrefs = serde_json::from_str(r#"{"onboarded":true}"#).unwrap();
        assert!(old.close_to_tray && old.restore_lighting && old.onboarded);
    }
}
