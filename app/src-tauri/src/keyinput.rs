//! Key presses on the F75, for reactive lighting layers.
//!
//! Uses Raw Input on a message-only window (RIDEV_INPUTSINK). Unlike a low-level keyboard hook it
//! cannot delay or block typing. Only key-down events from the F75 itself (matched by its USB ids)
//! are used; each is turned into an LED slot and handed to the lighting engine in memory.
//! Nothing is logged or stored. The listener starts with the first lighting session.

use std::sync::OnceLock;

type Sink = Box<dyn Fn(u16) + Send + Sync>;
static SINK: OnceLock<Sink> = OnceLock::new();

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
pub fn start(sink: impl Fn(u16) + Send + Sync + 'static) {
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
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, HWND_MESSAGE, MSG, WM_INPUT, WNDCLASSW,
    };

    use super::{key_id, SINK};

    static IS_F75: Mutex<Option<HashMap<usize, bool>>> = Mutex::new(None);

    /// Key id → LED slot, built once.
    fn slots() -> &'static HashMap<String, u16> {
        static S: std::sync::OnceLock<HashMap<String, u16>> = std::sync::OnceLock::new();
        S.get_or_init(|| aula_f75::layout::layout().keys.into_iter().filter_map(|k| Some((k.id, k.led?))).collect())
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn device_is_f75(h: usize) -> bool {
        let mut cache = IS_F75.lock().expect("raw input cache");
        let map = cache.get_or_insert_with(HashMap::new);
        *map.entry(h).or_insert_with(|| unsafe {
            let mut len: u32 = 0;
            GetRawInputDeviceInfoW(h as _, RIDI_DEVICENAME, std::ptr::null_mut(), &mut len);
            let mut buf = vec![0u16; len as usize + 1];
            if GetRawInputDeviceInfoW(h as _, RIDI_DEVICENAME, buf.as_mut_ptr().cast(), &mut len) == u32::MAX {
                return false;
            }
            String::from_utf16_lossy(&buf).to_ascii_uppercase().contains("VID_258A&PID_010C")
        })
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_INPUT {
            let mut raw: RAWINPUT = unsafe { std::mem::zeroed() };
            let mut size = std::mem::size_of::<RAWINPUT>() as u32;
            let n = unsafe {
                GetRawInputData(lp as HRAWINPUT, RID_INPUT, (&mut raw as *mut RAWINPUT).cast(), &mut size, std::mem::size_of::<RAWINPUTHEADER>() as u32)
            };
            if n != u32::MAX && raw.header.dwType == RIM_TYPEKEYBOARD {
                let kb = unsafe { raw.data.keyboard };
                let key_down = kb.Flags & 1 == 0;
                if key_down && device_is_f75(raw.header.hDevice as usize)
                    && let Some(id) = key_id(kb.VKey, kb.MakeCode, kb.Flags & 2 != 0)
                        && let Some(&slot) = slots().get(id)
                            && let Some(sink) = SINK.get() {
                                sink(slot);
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
            let rid = RAWINPUTDEVICE { usUsagePage: 0x01, usUsage: 0x06, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd };
            if RegisterRawInputDevices(&rid, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32) == 0 {
                log::warn!("RegisterRawInputDevices failed; reactive layers will respond to preview clicks only");
                return;
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::key_id;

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
