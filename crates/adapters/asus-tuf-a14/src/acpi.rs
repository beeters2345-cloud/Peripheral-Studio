//! The ASUS ATK ACPI interface used for the keyboard backlight.
//!
//! This is the interface ASUS's own ATK driver exposes and that G-Helper (GPL-3.0; facts only, no
//! code copied) uses on TUF laptops: the device `\\.\ATKACPI`, IOCTL `0x0022240C`, with a buffer
//! `[method id u32 LE][argument length u32 LE][arguments]` and a 16-byte reply whose first u32 is
//! the result.
//!
//! * `DEVS` (`0x53564544`, "set device status"): arguments `[device id u32][value u32]`; reply 1 = ok.
//! * `DSTS` (`0x53545344`, "get device status"): arguments `[device id u32][0 u32]`; reply = status
//!   word. Bit 16 (`0x0001_0000`) is the presence bit, as in Linux `asus-wmi`.
//!
//! Only the keyboard backlight device ids are on the allow-list ([`TUF_KB_BRIGHTNESS`] and the
//! lighting-mode device [`TUF_KB_MODE2`], which only [`set_mode`] writes); every other device id
//! (fans, performance modes, GPU, charging, …) is refused before it reaches the driver.

use ps_core::{Error, Result};

pub const IOCTL: u32 = 0x0022_240C;
pub const METHOD_DEVS: u32 = 0x5356_4544;
pub const METHOD_DSTS: u32 = 0x5354_5344;
/// TUF keyboard backlight brightness (G-Helper `TUF_KB_BRIGHTNESS`, Linux `ASUS_WMI_DEVID_KBD_BACKLIGHT`).
pub const TUF_KB_BRIGHTNESS: u32 = 0x0005_0021;
pub const PRESENCE: u32 = 0x0001_0000;
/// TUF keyboard lighting mode, second id (G-Helper `TUF_KB2`, Linux `ASUS_WMI_DEVID_TUF_RGB_MODE2`).
/// Linux uses it when the first id (`0x00100056`) is absent, as on the FA401WV (that id answers
/// "Incorrect function"; this one reports the presence bit).
pub const TUF_KB_MODE2: u32 = 0x0010_005A;
/// Mode command byte "set" (Linux: "B3 is set and B4 is save to BIOS"). B4 is never sent.
const MODE_SET: u8 = 0xB3;

/// Device ids this adapter may address. [`TUF_KB_MODE2`] is written only by [`set_mode`].
pub fn allowed(device: u32) -> bool {
    device == TUF_KB_BRIGHTNESS || device == TUF_KB_MODE2
}

/// Hardware lighting modes a white TUF backlight supports (G-Helper offers exactly these three
/// for single-colour keyboards; numbers as in G-Helper `AuraMode` and Linux `kbd_rgb_mode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Static = 0,
    Breathe = 1,
    Strobe = 10,
}

/// Speed bytes (Linux `TUF_KBD_RGB_SPEED_*`, the same values G-Helper sends).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speed {
    Slow = 0xE1,
    Normal = 0xEB,
    Fast = 0xF5,
}

/// Sets the keyboard's lighting mode until the next change or restart: command B3 ("set", never
/// B4 "save to BIOS"), the mode, white (R = G = B = 255) and the speed. The level stays with
/// [`TUF_KB_BRIGHTNESS`]. Arguments as G-Helper sends them through ATKACPI: device id, then
/// `[cmd, mode, r, g, b, speed]` (Linux packs the same bytes into two WMI arguments).
pub fn set_mode(acpi: &mut dyn Acpi, mode: Mode, speed: Speed) -> Result<u32> {
    let mut args = Vec::with_capacity(10);
    args.extend_from_slice(&TUF_KB_MODE2.to_le_bytes());
    args.extend_from_slice(&[MODE_SET, mode as u8, 0xFF, 0xFF, 0xFF, speed as u8]);
    acpi.call(METHOD_DEVS, &args)
}

/// The two ACPI methods, behind a trait so tests use a simulator.
pub trait Acpi: Send {
    /// Raw method call: `method` with `args`; returns the first u32 of the reply.
    fn call(&mut self, method: u32, args: &[u8]) -> Result<u32>;
}

impl Acpi for Box<dyn Acpi> {
    fn call(&mut self, method: u32, args: &[u8]) -> Result<u32> {
        (**self).call(method, args)
    }
}

/// Request buffer for one method call.
pub fn request(method: u32, args: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(8 + args.len());
    b.extend_from_slice(&method.to_le_bytes());
    b.extend_from_slice(&(args.len() as u32).to_le_bytes());
    b.extend_from_slice(args);
    b
}

fn pair(a: u32, b: u32) -> [u8; 8] {
    let mut x = [0u8; 8];
    x[..4].copy_from_slice(&a.to_le_bytes());
    x[4..].copy_from_slice(&b.to_le_bytes());
    x
}

/// `DEVS` on the backlight level.
pub fn device_set(acpi: &mut dyn Acpi, device: u32, value: u32) -> Result<()> {
    if device != TUF_KB_BRIGHTNESS {
        return Err(Error::NotAllowed((device & 0xFF) as u8));
    }
    match acpi.call(METHOD_DEVS, &pair(device, value))? {
        1 => Ok(()),
        r => Err(Error::Reply(format!("DEVS {device:#010X} returned {r}"))),
    }
}

/// `DSTS` on an allow-listed device.
pub fn device_get(acpi: &mut dyn Acpi, device: u32) -> Result<u32> {
    if !allowed(device) {
        return Err(Error::NotAllowed((device & 0xFF) as u8));
    }
    acpi.call(METHOD_DSTS, &pair(device, 0))
}

/// The platform's keyboard backlight interface: the ATK driver on Windows, the kernel's
/// `asus-wmi` LED class device on Linux.
#[cfg(windows)]
pub type SystemAcpi = AtkAcpi;
#[cfg(target_os = "linux")]
pub type SystemAcpi = LinuxBacklight;
#[cfg(not(any(windows, target_os = "linux")))]
pub type SystemAcpi = Unsupported;

/// Linux: the same two calls, answered from `/sys/class/leds/asus::kbd_backlight`, which the
/// kernel's `asus-wmi` driver creates on these laptops (its four levels are the same 0..=3).
///
/// * Level reads come from `brightness` (world-readable).
/// * Level writes go through systemd-logind's `Session.SetBrightness("leds", …)`, which the user of
///   the active local session may call without root; a direct sysfs write is tried only if
///   logind is unavailable (it needs write permission, normally root).
/// * Lighting mode writes go to `kbd_rgb_mode` (root-only by default). Static mode is the
///   driver's default after boot, so when that file is not writable Static is accepted as is
///   and Breathe is reported as unavailable instead of being faked.
#[cfg(target_os = "linux")]
pub struct LinuxBacklight {
    dir: std::path::PathBuf,
}

#[cfg(target_os = "linux")]
pub const LINUX_LED: &str = "asus::kbd_backlight";

#[cfg(target_os = "linux")]
impl LinuxBacklight {
    pub fn open() -> Result<Self> {
        Self::open_at(std::path::Path::new("/sys/class/leds").join(LINUX_LED))
    }

    /// Opens the LED folder `dir` (tests point this at a fake sysfs tree).
    pub fn open_at(dir: std::path::PathBuf) -> Result<Self> {
        let max = std::fs::read_to_string(dir.join("max_brightness"))
            .map_err(|_| Error::Hid("the asus-wmi keyboard backlight (/sys/class/leds/asus::kbd_backlight) is not present. Is the asus-wmi kernel module loaded?".into()))?;
        if max.trim() != "3" {
            return Err(Error::Hid(format!("unexpected keyboard backlight range 0..{} (expected 0..3)", max.trim())));
        }
        Ok(Self { dir })
    }

    fn level(&self) -> Result<u32> {
        let v = std::fs::read_to_string(self.dir.join("brightness")).map_err(|e| Error::Hid(format!("could not read the backlight level: {e}")))?;
        v.trim().parse::<u32>().map_err(|_| Error::Reply(format!("unreadable backlight level {v:?}")))
    }

    fn set(&self, level: u32) -> Result<()> {
        let name = self.dir.file_name().and_then(|n| n.to_str()).unwrap_or(LINUX_LED);
        let logind = std::process::Command::new("busctl")
            .args(["call", "--system", "--quiet", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session", "SetBrightness", "ssu", "leds", name, &level.to_string()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .output();
        match logind {
            Ok(o) if o.status.success() => Ok(()),
            other => {
                let why = match other {
                    Ok(o) => String::from_utf8_lossy(&o.stderr).trim().to_string(),
                    Err(e) => e.to_string(),
                };
                std::fs::write(self.dir.join("brightness"), level.to_string())
                    .map_err(|e| Error::Hid(format!("could not set the backlight level (logind: {why}; sysfs: {e})")))
            }
        }
    }
}

#[cfg(target_os = "linux")]
impl Acpi for LinuxBacklight {
    fn call(&mut self, method: u32, args: &[u8]) -> Result<u32> {
        let word = |i: usize| args.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let device = word(0).ok_or_else(|| Error::Reply("short ACPI request".into()))?;
        match (method, device) {
            (METHOD_DSTS, TUF_KB_BRIGHTNESS) => Ok(PRESENCE | self.level()?),
            (METHOD_DSTS, TUF_KB_MODE2) => Ok(if self.dir.join("kbd_rgb_mode").exists() { PRESENCE } else { 0 }),
            (METHOD_DEVS, TUF_KB_BRIGHTNESS) => {
                let v = word(4).ok_or_else(|| Error::Reply("short ACPI request".into()))?;
                self.set(v & 0x7F)?;
                Ok(1)
            }
            (METHOD_DEVS, TUF_KB_MODE2) => {
                // [cmd, mode, r, g, b, speed] after the device id, as `kbd_rgb_mode` takes them.
                let b = args.get(4..10).ok_or_else(|| Error::Reply("short mode request".into()))?;
                let text = b.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ");
                match std::fs::write(self.dir.join("kbd_rgb_mode"), &text) {
                    Ok(()) => Ok(1),
                    // Not writable for this user: the driver's default (static) is what we need.
                    Err(_) if b[1] == Mode::Static as u8 => Ok(1),
                    Err(_) => Err(Error::Hid("the keyboard's own breathing needs write access to kbd_rgb_mode on Linux (root only by default); use a software effect instead".into())),
                }
            }
            _ => Err(Error::NotAllowed((device & 0xFF) as u8)),
        }
    }
}

/// Other systems: no keyboard backlight interface.
#[cfg(not(any(windows, target_os = "linux")))]
pub struct Unsupported;

#[cfg(not(any(windows, target_os = "linux")))]
impl Unsupported {
    pub fn open() -> Result<Self> {
        Err(Error::Hid("the ASUS keyboard backlight is not supported on this system".into()))
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
impl Acpi for Unsupported {
    fn call(&mut self, _: u32, _: &[u8]) -> Result<u32> {
        Err(Error::Hid("not supported".into()))
    }
}

/// The real driver (Windows). Opened only after the owner permits hardware access.
#[cfg(windows)]
pub struct AtkAcpi {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

#[cfg(windows)]
unsafe impl Send for AtkAcpi {}

#[cfg(windows)]
impl AtkAcpi {
    pub fn open() -> Result<Self> {
        use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
        let path: Vec<u16> = r"\\.\ATKACPI".encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: valid NUL-terminated path; the handle is closed in Drop.
        let h = unsafe {
            CreateFileW(path.as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, std::ptr::null_mut())
        };
        if h == INVALID_HANDLE_VALUE {
            return Err(Error::Hid(format!("the ASUS ATK driver (\\\\.\\ATKACPI) is not available: {}", std::io::Error::last_os_error())));
        }
        Ok(Self { handle: h })
    }
}

#[cfg(windows)]
impl Acpi for AtkAcpi {
    fn call(&mut self, method: u32, args: &[u8]) -> Result<u32> {
        use windows_sys::Win32::System::IO::DeviceIoControl;
        let input = request(method, args);
        let mut out = [0u8; 16];
        let mut n = 0u32;
        // SAFETY: buffers live for the call; sizes are exact.
        let ok = unsafe {
            DeviceIoControl(self.handle, IOCTL, input.as_ptr().cast(), input.len() as u32, out.as_mut_ptr().cast(), out.len() as u32, &mut n, std::ptr::null_mut())
        };
        if ok == 0 {
            return Err(Error::Hid(format!("ATK ACPI call failed: {}", std::io::Error::last_os_error())));
        }
        Ok(u32::from_le_bytes([out[0], out[1], out[2], out[3]]))
    }
}

#[cfg(windows)]
impl Drop for AtkAcpi {
    fn drop(&mut self) {
        // SAFETY: handle from CreateFileW, closed once.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.handle) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_layout_matches_g_helper() {
        // DEVS(0x00050021, 0x82): method, length 8, device id, value, all little endian.
        let r = request(METHOD_DEVS, &pair(TUF_KB_BRIGHTNESS, 0x82));
        assert_eq!(r, vec![0x44, 0x45, 0x56, 0x53, 8, 0, 0, 0, 0x21, 0x00, 0x05, 0x00, 0x82, 0, 0, 0]);
        assert_eq!(&METHOD_DSTS.to_le_bytes(), b"DSTS");
        assert_eq!(&METHOD_DEVS.to_le_bytes(), b"DEVS");
    }

    #[test]
    fn only_the_backlight_device_is_allowed() {
        struct Never;
        impl Acpi for Never {
            fn call(&mut self, _: u32, _: &[u8]) -> Result<u32> {
                panic!("must not be called");
            }
        }
        // Fan curves, performance mode, GPU mode, charge limit: refused before the driver.
        for dev in [0x0011_0024u32, 0x0012_0075, 0x0009_0020, 0x0012_0057, 0x0010_0056] {
            assert!(device_set(&mut Never, dev, 1).is_err());
            assert!(device_get(&mut Never, dev).is_err());
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_backend_reads_levels_and_refuses_other_devices() {
        let d = std::env::temp_dir().join(format!("ps-asus-led-{}", std::process::id())).join(LINUX_LED);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("max_brightness"), "3\n").unwrap();
        std::fs::write(d.join("brightness"), "2\n").unwrap();
        let mut b = LinuxBacklight::open_at(d.clone()).unwrap();
        assert_eq!(device_get(&mut b, TUF_KB_BRIGHTNESS).unwrap(), PRESENCE | 2);
        assert!(device_get(&mut b, 0x0012_0075).is_err(), "fans and other devices stay off-limits");
        std::fs::write(d.join("max_brightness"), "255\n").unwrap();
        assert!(LinuxBacklight::open_at(d.clone()).is_err(), "an unexpected range is refused");
        let _ = std::fs::remove_dir_all(d.parent().unwrap());
    }
}
