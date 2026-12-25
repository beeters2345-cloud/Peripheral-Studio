//! Key presses on the F75, for reactive lighting layers.
//!
//! Uses Raw Input on a message-only window (RIDEV_INPUTSINK). Unlike a low-level keyboard hook it
//! cannot delay or block typing. Only key-down events from the F75 itself (matched by its USB ids)
//! are used; each is turned into an LED slot and handed to the lighting engine in memory.
//! Nothing is logged or stored. The listener starts with the first lighting session.
//!
//! The same listener tracks the Caps Lock state for the F75's indicator over streamed lighting:
//! every Caps Lock press from any keyboard (including the laptop's and injected input) toggles it,
//! and every 2 s the thread compares Windows' own toggle state (`GetKeyState`) with the last one it
//! read, adopting it when it changed (Caps Lock switched by software, or a missed event). Only the
//! on/off state is kept; no key is logged.

use std::sync::OnceLock;

type Sink = Box<dyn Fn(KeySource) + Send + Sync>;
static SINK: OnceLock<Sink> = OnceLock::new();
type CapsSink = Box<dyn Fn(bool) + Send + Sync>;
static CAPS_SINK: OnceLock<CapsSink> = OnceLock::new();

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

static CAPS: AtomicBool = AtomicBool::new(false);
/// Caps Lock held down (auto-repeat sends more key-downs; only the first toggles).
static CAPS_DOWN: AtomicBool = AtomicBool::new(false);
/// What `GetKeyState` said last time: 0 off, 1 on, 2 not read yet.
static CAPS_READ: AtomicU8 = AtomicU8::new(2);

/// Whether Caps Lock is on, as far as Peripheral Studio knows.
pub fn caps_lock() -> bool {
    CAPS.load(Ordering::Relaxed)
}

/// Called with the new state whenever Caps Lock changes.
pub fn on_caps(f: impl Fn(bool) + Send + Sync + 'static) {
    let _ = CAPS_SINK.set(Box::new(f));
}

fn set_caps(on: bool) {
    if CAPS.swap(on, Ordering::Relaxed) != on
        && let Some(f) = CAPS_SINK.get()
    {
        f(on);
    }
}

/// A Caps Lock key event (any keyboard): the first key-down of a press toggles the state.
fn caps_key(down: bool) {
    if down {
        if !CAPS_DOWN.swap(true, Ordering::Relaxed) {
            set_caps(!caps_lock());
        }
    } else {
        CAPS_DOWN.store(false, Ordering::Relaxed);
    }
}

/// Adopts Windows' toggle state when it differs from the last one read (first call: always).
fn caps_sync(windows_says: bool) {
    let v = u8::from(windows_says);
    if CAPS_READ.swap(v, Ordering::Relaxed) != v {
        set_caps(windows_says);
    }
}

/// Where a key press came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    /// An AULA F75 key, as its LED slot.
    F75(u16),
    /// The laptop's own keyboard (ASUS internal keyboard, USB VID 0B05, or a PS/2-style ACPI keyboard).
    Internal,
}

/// Buttons that open programs: the mouse sends F13–F24 and only that mouse's key counts.
static LAUNCHES: std::sync::Mutex<Vec<crate::peripherals::Launch>> = std::sync::Mutex::new(Vec::new());

pub fn set_launches(l: Vec<crate::peripherals::Launch>) {
    if let Ok(mut x) = LAUNCHES.lock() {
        *x = l;
    }
}

/// The connected device a raw input path belongs to. Both kinds of path differ only in the
/// interface class at their end.
#[cfg(windows)]
fn unit_of(path: &str) -> Option<String> {
    let head = |p: &str| p.to_ascii_uppercase().split("#{").next().unwrap_or_default().to_string();
    let want = head(path);
    ps_hid::snapshot().ok()?.into_iter().find(|c| head(&c.path) == want).map(|c| c.physical_id)
}

/// The program for a key of the device behind a raw input path.
fn launch_for(list: &[crate::peripherals::Launch], vk: u16, path: impl FnOnce() -> String, unit: impl FnOnce(&str) -> Option<String>) -> Option<(String, String)> {
    let of_key: Vec<_> = list.iter().filter(|l| l.vk == vk).collect();
    if of_key.is_empty() {
        return None;
    }
    let path = path().to_ascii_uppercase();
    let same: Vec<_> = of_key.into_iter().filter(|l| path.contains(&format!("VID_{:04X}&PID_{:04X}", l.vid, l.pid))).collect();
    let l = match same.as_slice() {
        [one] => Some(*one),
        [] => None,
        // Several mice of one model: which one was it? Unclear means none.
        many => {
            let id = unit(&path)?;
            many.iter().copied().find(|l| l.device == id)
        }
    }?;
    Some((l.path.clone(), l.args.clone()))
}

/// Windows virtual-key → F75 layout key id. Shift/Ctrl/Alt are split by make code / E0 flag.
fn key_id(vk: u16, make: u16, e0: bool) -> Option<&'static str> {
    Some(match vk {
        0x1B => "Esc",
        0x70..=0x7B => ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"][(vk - 0x70) as usize],
        0xC0 => "Grave",
        0x30 => "0",
        0x31..=0x39 => ["1", "2", "3", "4", "5", "6", "7", "8", "9"][(vk - 0x31) as usize],
        0xBD => "Minus",
        0xBB => "Equal",
        0x08 => "Backspace",
        0x2E => "Delete",
        0x09 => "Tab",
        0x41..=0x5A => [
            "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
        ][(vk - 0x41) as usize],
        0xDB => "LBracket",
        0xDD => "RBracket",
        0xDC => "Backslash",
        0x21 => "PgUp",
        0x14 => "CapsLock",
        0xBA => "Semicolon",
        0xDE => "Quote",
        0x0D => "Enter",
        0x22 => "PgDn",
        0x10 | 0xA0 | 0xA1 => if make == 0x36 || vk == 0xA1 { "RShift" } else { "LShift" },
        0xBC => "Comma",
        0xBE => "Period",
        0xBF => "Slash",
        0x26 => "Up",
        0x23 => "End",
        0x11 | 0xA2 | 0xA3 => if e0 || vk == 0xA3 { "RCtrl" } else { "LCtrl" },
        0x5B => "LWin",
        0x12 | 0xA4 => "LAlt",
        0x20 => "Space",
        0x25 => "Left",
        0x28 => "Down",
        0x27 => "Right",
        _ => return None,
    })
}

/// Starts the listener once; `sink` receives LED slots of pressed F75 keys.
/// Whether Windows reports the display as off (GUID_CONSOLE_DISPLAY_STATE), for the
/// "When display is turned Off" rule. False until the first notification arrives.
static DISPLAY_OFF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn display_off() -> bool {
    DISPLAY_OFF.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn start(sink: impl Fn(KeySource) + Send + Sync + 'static) {
    if SINK.set(Box::new(sink)).is_err() {
        return;
    }
    #[cfg(windows)]
    std::thread::Builder::new().name("raw-input".into()).spawn(win::run).ok();
}

#[cfg(windows)]
mod win {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::{
        GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
        RIDEV_INPUTSINK, RIDI_DEVICENAME, RID_INPUT, RIM_TYPEKEYBOARD,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, SetTimer, HWND_MESSAGE, MSG, WM_INPUT, WM_TIMER, WNDCLASSW,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState;

    use windows_sys::Win32::System::Power::{RegisterPowerSettingNotification, POWERBROADCAST_SETTING};
    use windows_sys::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
    use windows_sys::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_WINDOW_HANDLE, PBT_POWERSETTINGCHANGE, WM_POWERBROADCAST};

    use super::{caps_key, caps_sync, key_id, KeySource, DISPLAY_OFF, SINK};

    const VK_CAPITAL: u16 = 0x14;

    fn read_caps() -> bool {
        // SAFETY: plain Win32 call.
        unsafe { GetKeyState(i32::from(VK_CAPITAL)) & 1 != 0 }
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Kind {
        F75,
        Internal,
        Other,
    }

    static KINDS: Mutex<Option<HashMap<usize, Kind>>> = Mutex::new(None);

    /// Key id → LED slot, built once.
    fn slots() -> &'static HashMap<String, u16> {
        static S: std::sync::OnceLock<HashMap<String, u16>> = std::sync::OnceLock::new();
        S.get_or_init(|| aula_f75::layout::layout().keys.into_iter().filter_map(|k| Some((k.id, k.led?))).collect())
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn device_kind(h: usize) -> Kind {
        let mut cache = KINDS.lock().expect("raw input cache");
        let map = cache.get_or_insert_with(HashMap::new);
        *map.entry(h).or_insert_with(|| unsafe {
            let mut len: u32 = 0;
            GetRawInputDeviceInfoW(h as _, RIDI_DEVICENAME, std::ptr::null_mut(), &mut len);
            let mut buf = vec![0u16; len as usize + 1];
            if GetRawInputDeviceInfoW(h as _, RIDI_DEVICENAME, buf.as_mut_ptr().cast(), &mut len) == u32::MAX {
                return Kind::Other;
            }
            super::classify(&String::from_utf16_lossy(&buf))
                .map(|f75| if f75 { Kind::F75 } else { Kind::Internal })
                .unwrap_or(Kind::Other)
        })
    }

    fn device_path(h: usize) -> String {
        let mut len: u32 = 0;
        // SAFETY: the first call asks for the length, the second fills a buffer of that length.
        unsafe {
            GetRawInputDeviceInfoW(h as _, RIDI_DEVICENAME, std::ptr::null_mut(), &mut len);
            let mut buf = vec![0u16; len as usize + 1];
            if GetRawInputDeviceInfoW(h as _, RIDI_DEVICENAME, buf.as_mut_ptr().cast(), &mut len) == u32::MAX {
                return String::new();
            }
            String::from_utf16_lossy(&buf)
        }
    }

    /// Opens the program once per press; a held button repeats its key.
    fn launch_key(vk: u16, down: bool, device: usize) {
        static HELD: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
        let bit = 1u16 << (vk - 0x7C);
        if !down {
            HELD.fetch_and(!bit, std::sync::atomic::Ordering::Relaxed);
            return;
        }
        if HELD.fetch_or(bit, std::sync::atomic::Ordering::Relaxed) & bit != 0 {
            return;
        }
        let found = super::LAUNCHES.lock().ok().and_then(|l| super::launch_for(&l, vk, || device_path(device), super::unit_of));
        if let Some((path, args)) = found {
            std::thread::spawn(move || crate::peripherals::launch(&path, &args));
        }
    }

    fn same_guid(a: &windows_sys::core::GUID, b: &windows_sys::core::GUID) -> bool {
        a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_POWERBROADCAST && wp as u32 == PBT_POWERSETTINGCHANGE && lp != 0 {
            // SAFETY: for PBT_POWERSETTINGCHANGE, lParam points at a POWERBROADCAST_SETTING.
            let s = unsafe { &*(lp as *const POWERBROADCAST_SETTING) };
            if same_guid(&s.PowerSetting, &GUID_CONSOLE_DISPLAY_STATE) && s.DataLength >= 1 {
                // 0 = off, 1 = on, 2 = dimmed.
                DISPLAY_OFF.store(s.Data[0] == 0, std::sync::atomic::Ordering::Relaxed);
            }
            return 1;
        }
        if msg == WM_TIMER {
            caps_sync(read_caps());
            return 0;
        }
        if msg == WM_INPUT {
            let mut raw: RAWINPUT = unsafe { std::mem::zeroed() };
            let mut size = std::mem::size_of::<RAWINPUT>() as u32;
            let n = unsafe {
                GetRawInputData(lp as HRAWINPUT, RID_INPUT, (&mut raw as *mut RAWINPUT).cast(), &mut size, std::mem::size_of::<RAWINPUTHEADER>() as u32)
            };
            if n != u32::MAX && raw.header.dwType == RIM_TYPEKEYBOARD {
                let kb = unsafe { raw.data.keyboard };
                let key_down = kb.Flags & 1 == 0;
                if kb.VKey == VK_CAPITAL {
                    caps_key(key_down);
                }
                if (0x7C..=0x87).contains(&kb.VKey) {
                    launch_key(kb.VKey, key_down, raw.header.hDevice as usize);
                }
                if key_down && let Some(sink) = SINK.get() {
                    match device_kind(raw.header.hDevice as usize) {
                        Kind::F75 => {
                            if let Some(id) = key_id(kb.VKey, kb.MakeCode, kb.Flags & 2 != 0)
                                && let Some(&slot) = slots().get(id)
                            {
                                sink(KeySource::F75(slot));
                            }
                        }
                        Kind::Internal => sink(KeySource::Internal),
                        Kind::Other => {}
                    }
                }
            }
        }
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }

    pub fn run() {
        unsafe {
            let class = wide("PeripheralStudioRawInput");
            let hinst = GetModuleHandleW(std::ptr::null());
            let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), hinst, std::ptr::null());
            if hwnd.is_null() {
                log::warn!("raw input window could not be created; reactive layers will respond to preview clicks only");
                return;
            }
            if RegisterPowerSettingNotification(hwnd, &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE) == 0 {
                log::warn!("display state notifications unavailable; \"switch off when the display is off\" will not trigger");
            }
            let rid = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x06, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd };
            if RegisterRawInputDevices(&rid, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32) == 0 {
                log::warn!("RegisterRawInputDevices failed; reactive layers will respond to preview clicks only");
                return;
            }
            caps_sync(read_caps());
            SetTimer(hwnd, 1, 2000, None);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
        }
    }
}

/// Raw input device path → `Some(true)` for the F75, `Some(false)` for the laptop's built-in
/// keyboard, `None` for anything else.
fn classify(path: &str) -> Option<bool> {
    let p = path.to_ascii_uppercase();
    if p.contains("VID_258A&PID_010C") {
        Some(true)
    } else if p.contains("VID_0B05") || p.starts_with(r"\\?\ACPI#") {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_assigned_mouse_opens_a_program() {
        let l = vec![crate::peripherals::Launch { vid: 0x1532, pid: 0x90, device: "a".into(), vk: 0x7C, path: "x.exe".into(), args: String::new() }];
        let from = |vk, p: &str| super::launch_for(&l, vk, || p.to_string(), |_| None).is_some();
        assert!(from(0x7C, r"\\?\HID#VID_1532&PID_0090&MI_01&Col01#8&1&0&0000#{884b96c3}"));
        assert!(!from(0x7D, r"\\?\HID#VID_1532&PID_0090&MI_01#8#{884b96c3}"));
        assert!(!from(0x7C, r"\\?\HID#VID_258A&PID_010C&MI_00#7#{884b96c3}"), "the same key on a keyboard does nothing");
        let mut two = l.clone();
        two.push(crate::peripherals::Launch { device: "b".into(), path: "y.exe".into(), ..l[0].clone() });
        let which = |u: Option<&str>| super::launch_for(&two, 0x7C, || "VID_1532&PID_0090".into(), |_| u.map(Into::into)).map(|x| x.0);
        assert_eq!((which(Some("b")).as_deref(), which(None)), (Some("y.exe"), None));
    }

    #[test]
    fn keyboards_are_classified_by_path() {
        assert_eq!(super::classify(r"\\?\HID#VID_258A&PID_010C&MI_00#7&1&0&0000#{884b96c3}"), Some(true));
        assert_eq!(super::classify(r"\\?\HID#VID_0B05&PID_19B6&MI_00&COL01#8&2&0&0000#{884b96c3}"), Some(false));
        assert_eq!(super::classify(r"\\?\ACPI#ATK3001#4&1&0#{884b96c3}"), Some(false));
        assert_eq!(super::classify(r"\\?\HID#VID_046D&PID_C33F#{884b96c3}"), None);
    }

    use super::key_id;

    #[test]
    fn caps_lock_follows_presses_and_windows_changes() {
        use super::*;
        caps_sync(false);
        assert!(!caps_lock());
        caps_key(true);
        assert!(caps_lock(), "press turns it on");
        caps_key(true);
        assert!(caps_lock(), "auto-repeat does not toggle");
        caps_key(false);
        caps_key(true);
        caps_key(false);
        assert!(!caps_lock(), "second press turns it off");
        // Windows still reports the old value: nothing changes (no fighting the key events).
        caps_sync(false);
        assert!(!caps_lock());
        // Windows reports a change (software toggle): adopted.
        caps_sync(true);
        assert!(caps_lock());
    }

    #[test]
    fn every_lit_f75_key_except_fn_has_a_virtual_key() {
        let mapped: Vec<&str> = (0u16..=0xFF)
            .flat_map(|vk| [key_id(vk, 0, false), key_id(vk, 0x36, false), key_id(vk, 0, true)])
            .flatten()
            .collect();
        for (k, _) in aula_f75::layout::layout().leds() {
            if k.id != "Fn" {
                assert!(mapped.contains(&k.id.as_str()), "{} has no virtual key", k.id);
            }
        }
    }

    #[test]
    fn modifiers_are_split_left_and_right() {
        assert_eq!(key_id(0x10, 0x2A, false), Some("LShift"));
        assert_eq!(key_id(0x10, 0x36, false), Some("RShift"));
        assert_eq!(key_id(0x11, 0x1D, false), Some("LCtrl"));
        assert_eq!(key_id(0x11, 0x1D, true), Some("RCtrl"));
    }
}
