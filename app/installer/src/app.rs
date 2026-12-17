//! The installer window, its commands, the silent mode and the updater mode.
//!
//! Modes, from the command line:
//! - none: the installation wizard (or maintenance, when Peripheral Studio is installed);
//! - `--uninstall` (and `uninstall.exe`, the copy in the installation folder): uninstall;
//! - `/UPDATE` from the app's updater: updates in place, `/P` with a small progress window that
//!   closes itself, `/S` with none; `/R /ARGS ...` starts Peripheral Studio again afterwards;
//! - `--silent`: no window, for tests and administrators (see `cli()`).

use std::sync::{Mutex, OnceLock};

use crate::plan::{self, Action, Existing, Method, MethodId, Prefs, UpdateArgs};
use crate::report::{Outcome, Reporter, Snapshot};
use crate::{sys, win};
use ps_payload::Payload;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

/// The files to install, embedded at build time (`PS_INSTALLER_PAYLOAD`). The uninstaller copy
/// is built without them.
static EMBEDDED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.bin"));

static PAYLOAD: OnceLock<Result<Option<Payload<'static>>, String>> = OnceLock::new();
static UPDATE: OnceLock<Option<UpdateArgs>> = OnceLock::new();
static UNINSTALL_MODE: OnceLock<bool> = OnceLock::new();

fn args() -> Vec<String> {
    std::env::args().collect()
}

fn payload_bytes() -> Option<&'static [u8]> {
    if !EMBEDDED.is_empty() {
        return Some(EMBEDDED);
    }
    // Development: `--payload <file>`.
    let a = args();
    let p = a.iter().position(|x| x == "--payload").and_then(|i| a.get(i + 1))?;
    std::fs::read(p).ok().map(|b| &*Box::leak(b.into_boxed_slice()))
}

fn loaded() -> &'static Result<Option<Payload<'static>>, String> {
    PAYLOAD.get_or_init(|| match payload_bytes() {
        Some(b) => Payload::parse(b).map(Some).map_err(|e| format!("This installer is damaged ({e}). Download it again.")),
        None => Ok(None),
    })
}

fn payload() -> Option<&'static Payload<'static>> {
    loaded().as_ref().ok().and_then(|p| p.as_ref())
}

fn update_mode() -> Option<&'static UpdateArgs> {
    UPDATE.get_or_init(|| plan::update_args(&args())).as_ref()
}

fn uninstall_mode() -> bool {
    *UNINSTALL_MODE.get_or_init(|| args().iter().any(|a| a == "--uninstall"))
}

/// What the welcome screen shows about this computer.
#[derive(Debug, Clone, Serialize)]
pub struct SysInfo {
    pub os: &'static str,
    pub os_label: String,
    pub arch: String,
    pub arch_label: String,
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
    /// "install", "uninstall" (the uninstaller) or "update" (started by the app's updater).
    mode: &'static str,
}

fn environment_now() -> Env {
    let p = payload();
    let version = p.map(|p| p.manifest.version.clone()).unwrap_or_default();
    let mut system = win::system();
    if let Some(p) = p {
        let arch_ok = p.manifest.archs.iter().any(|a| a == &system.arch) || (system.arch == "aarch64" && p.manifest.archs.iter().any(|a| a == "x86_64"));
        if p.manifest.platform != "windows" {
            system.supported = false;
            system.reason = Some(format!("This installer is for {}, not Windows.", p.manifest.platform));
        } else if !arch_ok {
            system.supported = false;
            system.reason = Some(format!("This installer is for {}; this computer is {}.", p.manifest.archs.join(" and "), system.arch_label));
        }
    }
    let existing = win::existing();
    let actions = existing.as_ref().map(|e| plan::actions(e, p.map(|p| p.manifest.version.as_str()))).unwrap_or_else(|| vec![Action::Install]);
    let mode = if update_mode().is_some() { "update" } else if uninstall_mode() || p.is_none() { "uninstall" } else { "install" };
    Env { version, payload_error: loaded().as_ref().err().cloned(), system, methods: win::methods(p), existing, actions, defaults: Prefs::default(), mode }
}

#[tauri::command]
fn environment() -> Env {
    environment_now()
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
    let stages = win::stages(&req).into_iter().map(String::from).collect();
    let rep = Reporter::new(Some(app.clone()), stages);
    *slot = Some(rep.clone());
    std::thread::Builder::new()
        .name("install".into())
        .spawn(move || {
            let ok = execute(&req, &rep);
            let a = args();
            if let Some(f) = a.iter().position(|x| x == "--log").and_then(|i| a.get(i + 1)) {
                let _ = std::fs::write(f, rep.log_text());
            }
            // Started by the updater: start Peripheral Studio again if asked, then close. A
            // failure stays on screen so it can be read.
            if let Some(u) = update_mode()
                && ok
            {
                after_update(u, &rep);
                std::thread::sleep(std::time::Duration::from_millis(1200));
                app.exit(0);
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Runs a request to the end. Returns whether it succeeded.
fn execute(req: &Request, rep: &Reporter) -> bool {
    rep.line(&format!("Peripheral Studio Setup {} · {:?}", env!("CARGO_PKG_VERSION"), req.action));
    let result = win::run(req, payload(), rep);
    let version = payload().map(|p| p.manifest.version.clone()).unwrap_or_default();
    match result {
        Ok(o) => {
            rep.finish(o);
            true
        }
        Err(e) => {
            rep.finish(Outcome { ok: false, message: e, version, location: None, launch: None });
            false
        }
    }
}

fn after_update(u: &UpdateArgs, rep: &Reporter) {
    if !u.relaunch {
        return;
    }
    if let Some(target) = rep.snapshot().outcome.and_then(|o| o.launch) {
        match win::launch(&target, &u.relaunch_args) {
            Ok(()) => rep.line("Started Peripheral Studio again"),
            Err(e) => rep.line(&e),
        }
    }
}

/// The request the updater's `/UPDATE` stands for: the installed copy, in place, with its
/// shortcuts and settings as they are.
fn update_request(env: &Env) -> Request {
    let mut prefs = Prefs::default();
    let action = match &env.existing {
        Some(e) => {
            prefs.desktop_shortcut = e.desktop_shortcut;
            prefs.menu_shortcut = e.menu_shortcut;
            if plan::newer(&env.version, &e.version) { Action::Update } else { Action::Repair }
        }
        None => Action::Install,
    };
    Request { action, method: MethodId::Standard, dir: env.existing.as_ref().map(|e| e.location.clone()), prefs, remove_data: false }
}

#[tauri::command]
fn update_request_now() -> Request {
    update_request(&environment_now())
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
    let args: Vec<String> = if background { vec!["--background".into()] } else { vec![] };
    win::launch(&target, &args)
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

/// `--silent`: installs (or with `--uninstall` / `--modify`) without a window and prints the
/// steps. Options: `--dir <folder>`, `--no-desktop-shortcut`, `--no-menu-shortcut`,
/// `--no-startup`, `--remove-data`, `--log <file>`. Exit code 0 on success.
fn cli(args: &[String]) -> i32 {
    let has = |f: &str| args.iter().any(|a| a == f);
    let val = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    let env = environment_now();
    if let Some(e) = &env.payload_error {
        eprintln!("{e}");
        return 2;
    }
    if !env.system.supported {
        eprintln!("{}", env.system.reason.unwrap_or_default());
        return 3;
    }
    let req = if update_mode().is_some() {
        update_request(&env)
    } else {
        let action = if has("--uninstall") || env.mode == "uninstall" && !has("--modify") {
            Action::Uninstall
        } else if has("--modify") {
            Action::Modify
        } else {
            match &env.existing {
                Some(e) if plan::newer(&env.version, &e.version) => Action::Update,
                Some(_) => Action::Repair,
                None => Action::Install,
            }
        };
        let mut prefs = Prefs::default();
        if let Some(e) = &env.existing
            && action != Action::Modify
        {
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
        Request { action, method: MethodId::Standard, dir: val("--dir"), prefs, remove_data: has("--remove-data") }
    };
    let rep = Reporter::new(None, win::stages(&req).into_iter().map(String::from).collect());
    let ok = execute(&req, &rep);
    if ok && let Some(u) = update_mode() {
        after_update(u, &rep);
    }
    let log = rep.log_text();
    println!("{log}");
    if let Some(f) = val("--log") {
        let _ = std::fs::write(f, &log);
    }
    if ok { 0 } else { 1 }
}

pub fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args = args();
    if let Some(code) = win::relocate_uninstaller(&args) {
        std::process::exit(code);
    }
    let silent = plan::silent(&args);
    if silent {
        // Print to the console that started us, if any (this is a windowed program).
        unsafe {
            windows_sys::Win32::System::Console::AttachConsole(u32::MAX);
        }
        let code = cli(&args);
        win::cleanup_relocated(&args);
        std::process::exit(code);
    }
    if win::ensure_webview2() {
        return;
    }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Running(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![environment, free_space, start, update_request_now, progress, log_text, cancel, launch, close])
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
        .build(tauri::generate_context!())
        .expect("error while starting Peripheral Studio Setup");
    app.run(move |_, e| {
        if let tauri::RunEvent::Exit = e {
            win::cleanup_relocated(&args);
        }
    });
}
