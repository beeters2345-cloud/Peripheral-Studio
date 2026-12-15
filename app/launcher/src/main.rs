//! Peripheral Studio launcher: the target of the desktop shortcut.
//!
//! Lives in `<repo>\bin\` next to a copy of the last good release build (`bin\app\`). On start it
//! fingerprints the source tree; if anything changed since that build it rebuilds the release app
//! in the background (no console windows; a small progress window instead), installs the new copy
//! and starts it. If the build fails, it says why and starts the last good version.
//!
//! It never touches devices: it only builds and starts the app, whose own safety rules apply.
//!
//! Options: `--build-only` (build and install, don't start), `--quiet` (no progress window),
//! `--force` (rebuild even if nothing changed), `--check` (exit code 0 = up to date, 10 = stale).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

const APP_EXE: &str = "peripheral-studio.exe";
const STAMP: &str = "source.fingerprint";
/// Source inputs of the app build, relative to the repository root.
const INPUTS: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "crates",
    "app/src",
    "app/src-tauri",
    "app/public",
    "app/index.html",
    "app/package.json",
    "app/pnpm-lock.yaml",
    "app/vite.config.ts",
    "app/tsconfig.json",
];
/// Directory names never part of the inputs (build output, dependencies, generated files).
const SKIP_DIRS: &[&str] = &["target", "node_modules", "dist", "gen", ".git"];
/// The frontend build used by the release build. Runs node directly: pnpm is not required.
const FRONTEND_BUILD: &str = "node node_modules/vite/bin/vite.js build";

struct Paths {
    root: PathBuf,
    bin: PathBuf,
    app_dir: PathBuf,
    app_exe: PathBuf,
    log: PathBuf,
}

impl Paths {
    fn find() -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let bin = exe.parent().ok_or("launcher has no folder")?.to_path_buf();
        // Normally <repo>\bin\; when run from target\<profile>\ during development, walk up.
        let root = bin
            .ancestors()
            .find(|d| d.join("Cargo.toml").is_file() && d.join("app").join("src-tauri").is_dir())
            .ok_or_else(|| format!("The Peripheral Studio source folder was not found above {}", bin.display()))?
            .to_path_buf();
        let bin = root.join("bin");
        let app_dir = bin.join("app");
        Ok(Self { app_exe: app_dir.join(APP_EXE), log: bin.join("launcher.log"), root, bin, app_dir })
    }
}

// ---- source fingerprint -------------------------------------------------------------------------

/// FNV-1a over every input file's path, size and modification time (stable across Rust versions).
fn fingerprint(root: &Path) -> String {
    let mut files = Vec::new();
    for rel in INPUTS {
        collect(&root.join(rel), &mut files);
    }
    files.sort();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: &[u8]| {
        for &x in b {
            h ^= x as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for f in &files {
        let rel = f.strip_prefix(root).unwrap_or(f);
        eat(rel.to_string_lossy().as_bytes());
        if let Ok(m) = fs::metadata(f) {
            eat(&m.len().to_le_bytes());
            let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
            eat(&t.to_le_bytes());
        }
    }
    format!("{h:016x}-{}", files.len())
}

fn collect(p: &Path, out: &mut Vec<PathBuf>) {
    let Ok(m) = fs::symlink_metadata(p) else { return };
    if m.is_file() {
        out.push(p.to_path_buf());
    } else if m.is_dir() {
        if p.file_name().and_then(|n| n.to_str()).is_some_and(|n| SKIP_DIRS.contains(&n)) {
            return;
        }
        if let Ok(rd) = fs::read_dir(p) {
            for e in rd.flatten() {
                collect(&e.path(), out);
            }
        }
    }
}

// ---- build ------------------------------------------------------------------------------------

type Status = Arc<Mutex<String>>;

fn set(status: &Status, s: &str) {
    if let Ok(mut g) = status.lock() {
        *g = s.to_string();
    }
}

/// PATH for build tools: the user's PATH plus the standard install folders, so the build works
/// from a shortcut, after a restart, and whatever environment the launcher was started from.
fn tool_path() -> std::ffi::OsString {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE") {
        dirs.push(PathBuf::from(&home).join(".cargo").join("bin"));
    }
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        dirs.push(PathBuf::from(pf).join("nodejs"));
    }
    if let Some(ad) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(ad).join("npm"));
    }
    if let Some(p) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&p));
    }
    std::env::join_paths(dirs).unwrap_or_default()
}

fn find_tool(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&tool_path()).map(|d| d.join(name)).find(|p| p.is_file())
}

fn run(cmd: &mut Command, log: &mut File, what: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = writeln!(log, "\n== {what}: {cmd:?}");
    let out = log.try_clone().map_err(|e| e.to_string())?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    let status = cmd
        .env("PATH", tool_path())
        .env("CARGO_TERM_COLOR", "never")
        .env("NO_COLOR", "1")
        .env("COREPACK_ENABLE_DOWNLOAD_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err))
        .status()
        .map_err(|e| format!("{what} could not start: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{what} failed ({status})")) }
}

fn newer(a: &Path, b: &Path) -> bool {
    let t = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
    match (t(a), t(b)) {
        (Some(a), Some(b)) => a > b,
        (Some(_), None) => true,
        _ => false,
    }
}

fn build(p: &Paths, fp: &str, status: &Status) -> Result<(), String> {
    fs::create_dir_all(&p.app_dir).map_err(|e| e.to_string())?;
    let mut log = File::create(&p.log).map_err(|e| format!("cannot write {}: {e}", p.log.display()))?;
    let _ = writeln!(log, "Peripheral Studio launcher build log\nsource: {}\nfingerprint: {fp}", p.root.display());
    let ui = p.root.join("app");

    let node = find_tool("node.exe").ok_or("Node.js was not found. Install it from nodejs.org (LTS), then open the shortcut again.")?;
    let tauri = find_tool("cargo-tauri.exe").ok_or("The Tauri CLI was not found. Install it with: cargo install tauri-cli --version ^2")?;

    // Frontend packages: only when missing or the lockfile changed.
    let marker = ui.join("node_modules").join(".modules.yaml");
    if !marker.is_file() || newer(&ui.join("pnpm-lock.yaml"), &marker) || newer(&ui.join("package.json"), &marker) {
        set(status, "Installing interface packages…");
        let r = match find_tool("pnpm.cmd") {
            Some(pnpm) => run(Command::new(pnpm).args(["install", "--frozen-lockfile"]).current_dir(&ui), &mut log, "pnpm install"),
            None => Err("pnpm not found".into()),
        };
        if r.is_err() {
            // Corepack ships with Node.js and fetches pnpm itself.
            let corepack = node.parent().map(|d| d.join("node_modules").join("corepack").join("dist").join("corepack.js"));
            match corepack.filter(|c| c.is_file()) {
                Some(c) => run(Command::new(&node).arg(c).args(["pnpm", "install", "--frozen-lockfile"]).current_dir(&ui), &mut log, "corepack pnpm install")?,
                None => return Err("Interface packages are missing and pnpm is not available. Run `pnpm install` in the app folder once.".into()),
            }
        }
    }

    set(status, "Building the latest version… The first build can take several minutes.");
    let config = format!(r#"{{"build":{{"beforeBuildCommand":"{FRONTEND_BUILD}"}}}}"#);
    run(
        Command::new(tauri).args(["build", "--no-bundle", "--ci", "--config", &config]).current_dir(&ui),
        &mut log,
        "cargo tauri build",
    )?;

    set(status, "Installing…");
    let built = p.root.join("target").join("release").join(APP_EXE);
    if !built.is_file() {
        return Err(format!("the build finished but {} is missing", built.display()));
    }
    let tmp = p.app_dir.join(format!("{APP_EXE}.new"));
    fs::copy(&built, &tmp).map_err(|e| format!("copy failed: {e}"))?;
    fs::rename(&tmp, &p.app_exe).map_err(|e| format!("install failed (is Peripheral Studio running?): {e}"))?;
    fs::write(p.app_dir.join(STAMP), fp).map_err(|e| e.to_string())?;
    let _ = writeln!(log, "\n== installed {}", p.app_exe.display());
    Ok(())
}

/// A running exe cannot be opened for writing.
fn is_running(exe: &Path) -> bool {
    exe.is_file() && OpenOptions::new().write(true).open(exe).is_err()
}

fn start(p: &Paths) -> Result<(), String> {
    Command::new(&p.app_exe).current_dir(&p.app_dir).spawn().map(|_| ()).map_err(|e| format!("Could not start Peripheral Studio: {e}"))
}

/// In quiet mode (scripts) problems go to the exit code and stderr, never to a dialog.
fn fail(quiet: bool, text: &str, code: i32) -> ! {
    if !quiet {
        ui::error(text);
    }
    eprintln!("{text}");
    std::process::exit(code)
}

// ---- main -------------------------------------------------------------------------------------

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |f: &str| args.iter().any(|a| a == f);
    let (build_only, quiet, force, check) = (flag("--build-only"), flag("--quiet"), flag("--force"), flag("--check"));

    let p = match Paths::find() {
        Ok(p) => p,
        Err(e) => fail(quiet, &e, 1),
    };
    let _ = fs::create_dir_all(&p.bin);

    // One launcher at a time builds; a second double-click leaves it to the first.
    let lock = File::create(p.bin.join(".launcher.lock")).ok();
    if let Some(l) = &lock
        && l.try_lock().is_err()
    {
        if check || build_only {
            std::process::exit(2);
        }
        return; // the first launcher starts the app when its build is done
    }

    let fp = fingerprint(&p.root);
    let stale = force || !p.app_exe.is_file() || fs::read_to_string(p.app_dir.join(STAMP)).map(|s| s.trim() != fp).unwrap_or(true);
    if check {
        std::process::exit(if stale { 10 } else { 0 });
    }

    if stale {
        if is_running(&p.app_exe) {
            if build_only {
                fail(quiet, "Peripheral Studio is running, so it cannot be replaced. Quit it from the tray and try again.", 3);
            }
            ui::info(
                "Peripheral Studio is already running an older version.\n\n\
                 To update, quit it from its tray icon (right-click, Quit) and open the shortcut again.",
            );
            let _ = start(&p); // brings the running window to the front
            return;
        }
        let status: Status = Arc::new(Mutex::new("Checking for changes…".into()));
        let result = if quiet { build(&p, &fp, &status) } else { ui::with_progress(status.clone(), || build(&p, &fp, &status)) };
        if let Err(e) = result {
            let more = format!("{e}\n\nDetails: {}", p.log.display());
            if p.app_exe.is_file() && !build_only {
                ui::warn(&format!("The latest changes could not be built, so the last working version will start.\n\n{more}"));
            } else {
                fail(quiet, &format!("Peripheral Studio could not be built.\n\n{more}"), 1);
            }
        }
    }
    drop(lock);
    if !build_only && let Err(e) = start(&p) {
        fail(quiet, &e, 1);
    }
}

// ---- minimal native UI: message boxes and a progress window ------------------------------------

#[cfg(windows)]
mod ui {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    use super::Status;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn msg(text: &str, flags: u32) {
        let (t, c) = (wide(text), wide("Peripheral Studio"));
        unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), flags | MB_SETFOREGROUND) };
    }
    pub fn error(text: &str) {
        msg(text, MB_ICONERROR | MB_OK);
    }
    pub fn warn(text: &str) {
        msg(text, MB_ICONWARNING | MB_OK);
    }
    pub fn info(text: &str) {
        msg(text, MB_ICONINFORMATION | MB_OK);
    }

    static mut STATUS: Option<Status> = None;
    static mut TICK: u32 = 0;

    unsafe extern "system" fn wndproc(hwnd: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe {
            match m {
                WM_PAINT => {
                    let mut ps: PAINTSTRUCT = std::mem::zeroed();
                    let dc = BeginPaint(hwnd, &mut ps);
                    let mut rc: RECT = std::mem::zeroed();
                    GetClientRect(hwnd, &mut rc);
                    let scale = GetDpiForWindow(hwnd) as i32;
                    let px = |v: i32| v * scale / 96;
                    let bg = CreateSolidBrush(0x0011_1111);
                    FillRect(dc, &rc, bg);
                    DeleteObject(bg as _);
                    let border = CreateSolidBrush(0x0044_4444);
                    FrameRect(dc, &rc, border);
                    DeleteObject(border as _);
                    SetBkMode(dc, TRANSPARENT as _);
                    let face = wide("Segoe UI");
                    let title_font = CreateFontW(-px(16), 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, CLEARTYPE_QUALITY as _, 0, face.as_ptr());
                    let body_font = CreateFontW(-px(13), 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, CLEARTYPE_QUALITY as _, 0, face.as_ptr());
                    let old = SelectObject(dc, title_font as _);
                    SetTextColor(dc, 0x00FF_FFFF);
                    let mut r = RECT { left: px(24), top: px(22), right: rc.right - px(24), bottom: px(50) };
                    let t = wide("PERIPHERAL STUDIO");
                    DrawTextW(dc, t.as_ptr(), -1, &mut r, DT_LEFT | DT_SINGLELINE | DT_NOPREFIX);
                    SelectObject(dc, body_font as _);
                    SetTextColor(dc, 0x00B4_B4B4);
                    let status = (*std::ptr::addr_of!(STATUS)).as_ref().and_then(|s| s.lock().ok().map(|g| g.clone())).unwrap_or_default();
                    let s = wide(&status);
                    let mut r = RECT { left: px(24), top: px(56), right: rc.right - px(24), bottom: rc.bottom - px(30) };
                    DrawTextW(dc, s.as_ptr(), -1, &mut r, DT_LEFT | DT_WORDBREAK | DT_NOPREFIX);
                    // Indeterminate progress: a white segment sliding along a dark track.
                    let track = RECT { left: px(24), top: rc.bottom - px(22), right: rc.right - px(24), bottom: rc.bottom - px(20) };
                    let tb = CreateSolidBrush(0x0033_3333);
                    FillRect(dc, &track, tb);
                    DeleteObject(tb as _);
                    let w = track.right - track.left;
                    let seg = w / 4;
                    let pos = ((*std::ptr::addr_of!(TICK) as i32 * px(6)) % (w + seg)) - seg;
                    let bar = RECT { left: track.left + pos.max(0), top: track.top, right: track.left + (pos + seg).min(w), bottom: track.bottom };
                    let wb = CreateSolidBrush(0x00FF_FFFF);
                    FillRect(dc, &bar, wb);
                    DeleteObject(wb as _);
                    SelectObject(dc, old);
                    DeleteObject(title_font as _);
                    DeleteObject(body_font as _);
                    EndPaint(hwnd, &ps);
                    0
                }
                WM_ERASEBKGND => 1,
                WM_CLOSE => 0, // stays until the build finishes
                _ => DefWindowProcW(hwnd, m, wp, lp),
            }
        }
    }

    /// Runs `work` on a thread while showing a small progress window on this one.
    pub fn with_progress<T: Send + 'static>(status: Status, work: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|scope| {
            let done = Arc::new(AtomicBool::new(false));
            let d2 = done.clone();
            let job = scope.spawn(move || {
                let r = work();
                d2.store(true, Ordering::SeqCst);
                r
            });
            unsafe {
                STATUS = Some(status);
                let class = wide("PeripheralStudioLauncher");
                let hinst = GetModuleHandleW(std::ptr::null());
                let icon = LoadIconW(hinst, 1 as _);
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(wndproc),
                    hInstance: hinst,
                    hIcon: icon,
                    hCursor: LoadCursorW(std::ptr::null_mut(), IDC_APPSTARTING),
                    lpszClassName: class.as_ptr(),
                    ..std::mem::zeroed()
                };
                RegisterClassW(&wc);
                let scale = GetDpiForSystem() as i32;
                let (w, h) = (460 * scale / 96, 150 * scale / 96);
                let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
                let title = wide("Peripheral Studio");
                let hwnd = CreateWindowExW(
                    WS_EX_APPWINDOW,
                    class.as_ptr(),
                    title.as_ptr(),
                    WS_POPUP | WS_VISIBLE,
                    (sw - w) / 2,
                    (sh - h) / 2,
                    w,
                    h,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinst,
                    std::ptr::null(),
                );
                let mut m: MSG = std::mem::zeroed();
                while !done.load(Ordering::SeqCst) {
                    while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                        TranslateMessage(&m);
                        DispatchMessageW(&m);
                    }
                    TICK = TICK.wrapping_add(1);
                    if !hwnd.is_null() {
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(30));
                }
                if !hwnd.is_null() {
                    DestroyWindow(hwnd);
                }
            }
            job.join().expect("build thread")
        })
    }
}

#[cfg(not(windows))]
mod ui {
    pub fn error(t: &str) {
        eprintln!("{t}");
    }
    pub fn warn(t: &str) {
        eprintln!("{t}");
    }
    pub fn info(t: &str) {
        eprintln!("{t}");
    }
    pub fn with_progress<T>(_s: super::Status, work: impl FnOnce() -> T) -> T {
        work()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_changes_with_sources_and_ignores_build_output() {
        let d = std::env::temp_dir().join(format!("ps-launcher-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("app/src")).unwrap();
        fs::create_dir_all(d.join("crates/x/target")).unwrap();
        fs::write(d.join("Cargo.toml"), "a").unwrap();
        fs::write(d.join("app/src/a.ts"), "1").unwrap();
        let a = fingerprint(&d);
        fs::write(d.join("crates/x/target/out.bin"), "build output").unwrap();
        assert_eq!(a, fingerprint(&d), "build output must not count");
        fs::write(d.join("app/src/a.ts"), "12").unwrap();
        let b = fingerprint(&d);
        assert_ne!(a, b, "an edited source file must count");
        fs::write(d.join("app/src/b.ts"), "").unwrap();
        assert_ne!(b, fingerprint(&d), "a new source file must count");
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn frontend_build_needs_no_pnpm() {
        assert!(!FRONTEND_BUILD.contains("pnpm"));
        let config = format!(r#"{{"build":{{"beforeBuildCommand":"{FRONTEND_BUILD}"}}}}"#);
        assert!(config.starts_with(r#"{"build":{"beforeBuildCommand":"node "#));
    }
}
