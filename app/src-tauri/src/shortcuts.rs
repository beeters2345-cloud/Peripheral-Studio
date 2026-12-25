//! Global shortcuts: key combinations that work while another program is in front.
//!
//! None is assigned until the owner records one. Windows' `RegisterHotKey` does the matching, so
//! Peripheral Studio sees only the chosen combinations, never other typing. A combination that
//! another program already owns is reported next to its action. The listening thread exists only
//! while something is assigned. Other operating systems: not available yet, and the page says so.

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Serialize;
use tauri::AppHandle;

pub const ACTIONS: [(&str, &str); 5] = [
    ("next_profile", "Next profile"),
    ("previous_profile", "Previous profile"),
    ("pause", "Pause or resume lighting"),
    ("open", "Open Peripheral Studio"),
    ("restore_buttons", "Give mouse buttons back their own assignments"),
];

/// Modifier bits of `RegisterHotKey`.
const ALT: u32 = 1;
const CTRL: u32 = 2;
const SHIFT: u32 = 4;
const WIN: u32 = 8;

/// "Ctrl+Alt+F9" → modifiers and virtual-key code.
fn parse(keys: &str) -> Result<(u32, u32), String> {
    let mut mods = 0;
    let mut key = None;
    for part in keys.split('+').map(str::trim) {
        match part {
            "Ctrl" => mods |= CTRL,
            "Alt" => mods |= ALT,
            "Shift" => mods |= SHIFT,
            "Win" => mods |= WIN,
            _ if key.is_some() => return Err("Use one key together with Ctrl, Alt, Shift or Win.".into()),
            _ => key = Some(vk(part).ok_or_else(|| format!("“{part}” cannot be used in a shortcut."))?),
        }
    }
    let key = key.ok_or("Add a key to the combination.")?;
    // F13–F24 exist to be assigned; anything else alone (or with Shift) would swallow typing.
    if mods & (CTRL | ALT | WIN) == 0 && !(0x7C..=0x87).contains(&key) {
        return Err("Add Ctrl, Alt or Win, so the shortcut does not get in the way of typing.".into());
    }
    Ok((mods, key))
}

fn vk(name: &str) -> Option<u32> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next())
        && c.is_ascii_alphanumeric()
    {
        return Some(u32::from(c.to_ascii_uppercase() as u8));
    }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u32>().ok())
        && (1..=24).contains(&n)
    {
        return Some(0x6F + n);
    }
    Some(match name {
        "Space" => 0x20,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "End" => 0x23,
        "Home" => 0x24,
        "Left" => 0x25,
        "Up" => 0x26,
        "Right" => 0x27,
        "Down" => 0x28,
        "Insert" => 0x2D,
        "Delete" => 0x2E,
        "Pause" => 0x13,
        _ => return None,
    })
}

#[derive(Serialize)]
pub struct Shortcut {
    id: &'static str,
    label: &'static str,
    keys: Option<String>,
    /// Why the assigned combination does not work now.
    error: Option<String>,
}

#[derive(Serialize)]
pub struct Shortcuts {
    available: bool,
    actions: Vec<Shortcut>,
}

static ERRORS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

fn state() -> Shortcuts {
    let chosen = crate::shell::prefs().shortcuts;
    let errors = ERRORS.lock().map(|e| e.clone()).unwrap_or_default();
    Shortcuts {
        available: cfg!(windows),
        actions: ACTIONS
            .iter()
            .map(|&(id, label)| Shortcut { id, label, keys: chosen.get(id).cloned(), error: errors.get(id).cloned() })
            .collect(),
    }
}

#[tauri::command]
pub fn shortcuts_get() -> Shortcuts {
    state()
}

/// Assigns (or with no keys, clears) the shortcut of one action.
#[tauri::command(async)]
pub fn shortcuts_set(app: AppHandle, id: String, keys: Option<String>) -> Result<Shortcuts, String> {
    if !ACTIONS.iter().any(|(a, _)| *a == id) {
        return Err("Unknown action.".into());
    }
    let mut chosen = crate::shell::prefs().shortcuts;
    match keys {
        None => {
            chosen.remove(&id);
        }
        Some(k) => {
            let combo = parse(&k)?;
            if let Some((other, _)) = chosen.iter().find(|(a, v)| **a != id && parse(v) == Ok(combo)) {
                let label = ACTIONS.iter().find(|(a, _)| a == other).map_or(other.as_str(), |(_, l)| l);
                return Err(format!("{k} is already used for “{label}”."));
            }
            chosen.insert(id, k);
        }
    }
    crate::shell::set_shortcuts(chosen)?;
    apply(&app);
    Ok(state())
}

/// Registers the saved shortcuts (start-up and after every change). Returns once they are active.
pub fn apply(app: &AppHandle) {
    if cfg!(feature = "simulation") {
        return;
    }
    let wanted: Vec<(usize, u32, u32)> = crate::shell::prefs()
        .shortcuts
        .iter()
        .filter_map(|(id, keys)| Some((ACTIONS.iter().position(|(a, _)| a == id)?, parse(keys).ok()?)))
        .map(|(i, (m, k))| (i, m, k))
        .collect();
    #[cfg(windows)]
    {
        let refused = win::listen(app.clone(), wanted);
        if let Ok(mut e) = ERRORS.lock() {
            *e = refused.into_iter().map(|i| (ACTIONS[i].0.to_string(), "Another program uses this combination. Choose a different one.".to_string())).collect();
        }
    }
    #[cfg(not(windows))]
    let _ = (app, wanted);
}

#[cfg(windows)]
fn run(app: &AppHandle, action: &str) {
    match action {
        "pause" => crate::shell::on_menu(app, "pause"),
        "open" => crate::shell::show_main(app),
        "restore_buttons" => crate::shell::on_menu(app, "restore-buttons"),
        "next_profile" => crate::shell::step_profiles(app, 1),
        "previous_profile" => crate::shell::step_profiles(app, -1),
        _ => {}
    }
}

#[cfg(windows)]
mod win {
    use std::sync::{Mutex, mpsc};

    use tauri::AppHandle;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_HOTKEY, WM_QUIT};

    /// The listening thread; Windows drops its shortcuts when it ends.
    static THREAD: Mutex<Option<(u32, std::thread::JoinHandle<()>)>> = Mutex::new(None);

    /// Replaces the registered shortcuts. Returns the actions whose combination was refused.
    pub fn listen(app: AppHandle, wanted: Vec<(usize, u32, u32)>) -> Vec<usize> {
        let Ok(mut thread) = THREAD.lock() else { return Vec::new() };
        if let Some((id, t)) = thread.take() {
            // SAFETY: plain Win32 call; the thread created its message queue before reporting its id.
            unsafe { PostThreadMessageW(id, WM_QUIT, 0, 0) };
            let _ = t.join();
        }
        if wanted.is_empty() {
            return Vec::new();
        }
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("shortcuts".into()).spawn(move || {
            // SAFETY: plain Win32 calls on this thread's own message queue.
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
                let refused: Vec<usize> = wanted
                    .iter()
                    .filter(|(i, mods, key)| RegisterHotKey(std::ptr::null_mut(), *i as i32 + 1, mods | MOD_NOREPEAT, *key) == 0)
                    .map(|w| w.0)
                    .collect();
                let _ = tx.send((GetCurrentThreadId(), refused));
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    if msg.message == WM_HOTKEY
                        && let Some((action, _)) = super::ACTIONS.get(msg.wParam.wrapping_sub(1))
                    {
                        let app2 = app.clone();
                        // Windows and menus belong to the main thread.
                        let _ = app.run_on_main_thread(move || super::run(&app2, action));
                    }
                }
            }
        });
        let (Ok(handle), Ok((id, refused))) = (spawned, rx.recv()) else { return Vec::new() };
        *thread = Some((id, handle));
        refused
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combinations_are_read() {
        assert_eq!(parse("Ctrl+Alt+F9"), Ok((CTRL | ALT, 0x78)));
        assert_eq!(parse("Win+Shift+P"), Ok((WIN | SHIFT, 0x50)));
        assert_eq!(parse("F13"), Ok((0, 0x7C)));
        assert_eq!(parse("Ctrl+7"), Ok((CTRL, 0x37)));
    }

    #[test]
    fn combinations_that_would_block_typing_are_refused() {
        for keys in ["A", "Shift+A", "F5", "Ctrl", "Ctrl+Alt", "Ctrl+A+B", "Ctrl+F25", "Ctrl+Tab", ""] {
            assert!(parse(keys).is_err(), "{keys}");
        }
    }
}
