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
}
