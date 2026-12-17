//! Peripheral Studio Setup: one branded installer per platform (Windows `PeripheralStudio.exe`,
//! Linux `PeripheralStudio.run`, macOS `PeripheralStudio.dmg`) built with the same interface as the
//! app. It detects the system, offers only the installation methods that work here, installs,
//! repairs, modifies or removes Peripheral Studio, and reports every step as it really happens.
//!
//! `--silent` installs without a window (tests, administrators); see `cli()`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod plan;
mod report;
mod sys;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod win;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use mac as platform;
#[cfg(windows)]
use win as platform;

use std::sync::{Mutex, OnceLock};

use plan::{Action, Existing, Method, MethodId, Prefs};
use ps_payload::Payload;
use report::{Outcome, Reporter, Snapshot};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

/// The files to install, embedded at build time on Windows (empty elsewhere).
static EMBEDDED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.bin"));

static PAYLOAD: OnceLock<Result<Payload<'static>, String>> = OnceLock::new();

fn payload_bytes() -> Result<&'static [u8], String> {
    if !EMBEDDED.is_empty() {
        return Ok(EMBEDDED);
    }
    let args: Vec<String> = std::env::args().collect();
    let explicit = args.iter().position(|a| a == "--payload").and_then(|i| args.get(i + 1)).map(std::path::PathBuf::from);
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf()));
    let candidates = explicit.into_iter().chain(exe_dir.iter().flat_map(|d| [d.join("payload.bin"), d.join("../Resources/payload.bin")]));
    for c in candidates {
        if let Ok(b) = std::fs::read(&c) {
            log::info!("payload from {}", c.display());
            return Ok(Box::leak(b.into_boxed_slice()));
        }
    }
    Err("This installer is incomplete: the Peripheral Studio files are missing. Download the installer again.".into())
}

fn payload() -> Option<&'static Payload<'static>> {
    PAYLOAD.get_or_init(|| payload_bytes().and_then(|b| Payload::parse(b).map_err(|e| e.to_string()))).as_ref().ok()
}

fn payload_error() -> Option<String> {
    PAYLOAD.get_or_init(|| payload_bytes().and_then(|b| Payload::parse(b).map_err(|e| e.to_string()))).as_ref().err().cloned()
}

/// What the welcome screen shows about this computer.
#[derive(Debug, Clone, Serialize)]
pub struct SysInfo {
    pub os: &'static str,
    pub os_label: String,
    pub arch: String,
    pub arch_label: String,
    /// Linux and macOS are betas.
    pub beta: bool,
    pub supported: bool,
    pub reason: Option<String>,
    pub note: Option<String>,
    pub data_dir: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Request {
    pub action: Action,
    pub method: MethodId,
    pub dir: Option<String>,
    #[serde(default)]
    pub prefs: Prefs,
    #[serde(default)]
    pub remove_data: bool,
}

#[derive(Serialize)]
struct Env {
    version: String,
    payload_error: Option<String>,
    system: SysInfo,
    methods: Vec<Method>,
    existing: Option<Existing>,
    actions: Vec<Action>,
    defaults: Prefs,
}

#[tauri::command]
fn environment() -> Env {
    let p = payload();
    let version = p.map(|p| p.manifest.version.clone()).unwrap_or_default();
    let mut system = platform::system();
    if let Some(p) = p {
        // The payload must be for this system.
        let os_ok = p.manifest.platform == system.os;
        let arch_ok = p.manifest.archs.iter().any(|a| a == &system.arch) || (system.os == "windows" && system.arch == "aarch64" && p.manifest.archs.iter().any(|a| a == "x86_64"));
        if !os_ok {
            system.supported = false;
            system.reason = Some(format!("This installer is for {}, not {}.", p.manifest.platform, system.os));
        } else if !arch_ok {
            system.supported = false;
            system.reason = Some(format!("This installer is for {}; this computer is {}.", p.manifest.archs.join(" and "), system.arch_label));
        }
    }
    let existing = platform::existing();
    let actions = existing.as_ref().map(|e| plan::actions(e, &version)).unwrap_or_else(|| vec![Action::Install]);
    Env { version, payload_error: payload_error(), system, methods: platform::methods(p), existing, actions, defaults: Prefs::default() }
}

#[tauri::command]
fn free_space(path: String) -> Option<u64> {
    sys::free_space(std::path::Path::new(&path))
}

struct Running(Mutex<Option<Reporter>>);

#[tauri::command]
fn start(app: AppHandle, state: tauri::State<'_, Running>, req: Request) -> Result<(), String> {
    let mut slot = state.0.lock().map_err(|_| "busy")?;
    if slot.as_ref().is_some_and(|r| r.snapshot().outcome.is_none()) {
        return Err("An installation is already running.".into());
    }
    let stages = platform::stages(&req).into_iter().map(String::from).collect();
    let rep = Reporter::new(Some(app), stages);
    *slot = Some(rep.clone());
    std::thread::Builder::new()
        .name("install".into())
        .spawn(move || execute(&req, &rep))
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn execute(req: &Request, rep: &Reporter) {
    rep.line(&format!("Peripheral Studio Setup {} · {:?} · {:?}", env!("CARGO_PKG_VERSION"), req.action, req.method));
    let result = platform::run(req, payload(), rep);
    let version = payload().map(|p| p.manifest.version.clone()).unwrap_or_default();
    match result {
        Ok(o) => rep.finish(o),
        Err(e) => rep.finish(Outcome { ok: false, message: e, version, location: None, launch: None }),
    }
}

#[tauri::command]
fn progress(state: tauri::State<'_, Running>) -> Option<Snapshot> {
    state.0.lock().ok()?.as_ref().map(|r| r.snapshot())
}

#[tauri::command]
fn log_text(state: tauri::State<'_, Running>) -> String {
    state.0.lock().ok().and_then(|r| r.as_ref().map(|r| r.log_text())).unwrap_or_default()
}

#[tauri::command]
fn cancel(state: tauri::State<'_, Running>) -> bool {
    state.0.lock().ok().and_then(|r| r.as_ref().map(|r| r.cancel())).unwrap_or(false)
}

#[tauri::command]
fn launch(target: String, background: bool) -> Result<(), String> {
    platform::launch(&target, background)
}

#[tauri::command]
fn close(app: AppHandle, state: tauri::State<'_, Running>) -> Result<(), String> {
    // Closing during the steps that change files would leave a half-done installation.
    if let Some(r) = state.0.lock().ok().and_then(|r| r.clone()) {
        let s = r.snapshot();
        if s.outcome.is_none() && !s.cancellable {
            return Err("Please wait: Peripheral Studio is being installed. Closing now could leave it incomplete.".into());
        }
        if s.outcome.is_none() {
            r.cancel();
            // Give the worker a moment to stop at its next check and clean up.
            for _ in 0..30 {
                if r.snapshot().outcome.is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    }
    app.exit(0);
    Ok(())
}

/// `--silent`: installs (or with `--uninstall` removes) without a window and prints the steps.
/// Options: `--method standard|portable|appimage|deb|rpm|app`, `--dir <folder>`,
/// `--no-desktop-shortcut`, `--no-menu-shortcut`, `--no-startup`, `--no-auto-update`,
/// `--remove-data`, `--log <file>`. Exit code 0 on success.
fn cli(args: &[String]) -> i32 {
    let has = |f: &str| args.iter().any(|a| a == f);
    let val = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    let env = environment();
    if let Some(e) = &env.payload_error {
        eprintln!("{e}");
        return 2;
    }
    if !env.system.supported {
        eprintln!("{}", env.system.reason.unwrap_or_default());
        return 3;
    }
    let method = match val("--method").as_deref() {
        Some(m) => match serde_json::from_value::<MethodId>(serde_json::Value::String(m.to_lowercase())) {
            Ok(m) => m,
            Err(_) => {
                eprintln!("unknown method {m}");
                return 4;
            }
        },
        None => env.methods.iter().find(|m| m.recommended && m.available).map(|m| m.id).unwrap_or(MethodId::Standard),
    };
    let action = if has("--uninstall") {
        Action::Uninstall
    } else if has("--modify") {
        Action::Modify
    } else {
        match &env.existing {
            Some(e) if plan::newer(&env.version, &e.version) => Action::Update,
            Some(_) if method != MethodId::Portable => Action::Repair,
            _ => Action::Install,
        }
    };
    let mut prefs = Prefs::default();
    if let Some(e) = &env.existing {
        prefs.desktop_shortcut = e.desktop_shortcut;
        prefs.menu_shortcut = e.menu_shortcut;
    }
    if has("--no-desktop-shortcut") {
        prefs.desktop_shortcut = false;
    }
    if has("--no-menu-shortcut") {
        prefs.menu_shortcut = false;
    }
    if has("--no-startup") {
        prefs.launch_at_login = false;
    }
    if has("--no-auto-update") {
        prefs.auto_check = false;
        prefs.auto_download = false;
    }
    if has("--no-udev") {
        prefs.udev_rules = false;
    }
    if method == MethodId::Portable {
        prefs = prefs.for_portable();
    }
    let req = Request { action, method, dir: val("--dir"), prefs, remove_data: has("--remove-data") };
    let rep = Reporter::new(None, platform::stages(&req).into_iter().map(String::from).collect());
    execute(&req, &rep);
    let snap = rep.snapshot();
    let log = rep.log_text();
    println!("{log}");
    if let Some(f) = val("--log") {
        let _ = std::fs::write(f, &log);
    }
    match snap.outcome {
        Some(o) if o.ok => 0,
        _ => 1,
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--silent") {
        #[cfg(windows)]
        unsafe {
            // Print to the console that started us, if any (this is a windowed program).
            windows_sys::Win32::System::Console::AttachConsole(u32::MAX);
        }
        std::process::exit(cli(&args));
    }
    #[cfg(windows)]
    if platform::fallback_without_webview(payload()) {
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Running(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![environment, free_space, start, progress, log_text, cancel, launch, close])
        .setup(|app| {
            // The page shows the window once it has drawn (no blank flash); this is the fallback
            // in case it never does.
            if let Some(w) = app.get_webview_window("main") {
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(4));
                    if !w.is_visible().unwrap_or(true) {
                        let _ = w.show();
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Peripheral Studio Setup");
}
