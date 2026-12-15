//! Read-only facts about the computer: model strings from the firmware tables (as Windows keeps
//! them in the registry) and the power source. Nothing here talks to the keyboard.

/// Model strings of this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemModel {
    pub manufacturer: String,
    pub product: String,
    pub family: String,
    pub board: String,
    pub bios: String,
}

/// Reads `HKLM\HARDWARE\DESCRIPTION\System\BIOS` (SMBIOS copy kept by Windows; read-only).
#[cfg(windows)]
pub fn read_model() -> SystemModel {
    SystemModel {
        manufacturer: reg("SystemManufacturer"),
        product: reg("SystemProductName"),
        family: reg("SystemFamily"),
        board: reg("BaseBoardProduct"),
        bios: reg("BIOSVersion"),
    }
}

#[cfg(not(windows))]
pub fn read_model() -> SystemModel {
    SystemModel::default()
}

#[cfg(windows)]
fn reg(name: &str) -> String {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (key, val) = (w(r"HARDWARE\DESCRIPTION\System\BIOS"), w(name));
    let mut buf = [0u16; 256];
    let mut len = (buf.len() * 2) as u32;
    // SAFETY: valid NUL-terminated strings and a buffer of `len` bytes.
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), val.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len) };
    if r != 0 {
        return String::new();
    }
    let n = (len as usize / 2).saturating_sub(1).min(buf.len());
    String::from_utf16_lossy(&buf[..n]).trim_end_matches('\0').trim().to_string()
}

/// Whether the computer runs on battery (`None` when unknown).
#[cfg(windows)]
pub fn on_battery() -> Option<bool> {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: plain query into a correctly sized struct.
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
        return None;
    }
    match s.ACLineStatus {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

#[cfg(not(windows))]
pub fn on_battery() -> Option<bool> {
    None
}
