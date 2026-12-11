//! HID transport.
//!
//! * [`snapshot`] lists every HID collection with the id of the physical USB/Bluetooth device it
//!   belongs to, so discovery can show one entry per device however many collections it exposes.
//! * [`FeatureChannel`] is a feature-report channel to one collection. It never decides what may
//!   be sent: adapters wrap it with their own command allow-list.

use std::sync::{Mutex, OnceLock};

use hidapi::{HidApi, HidDevice};
use ps_core::{Error, Result};

pub use ps_core::Collection;

fn api() -> &'static Mutex<HidApi> {
    static API: OnceLock<Mutex<HidApi>> = OnceLock::new();
    API.get_or_init(|| Mutex::new(HidApi::new().expect("hidapi init")))
}

/// Enumerates all HID collections now.
pub fn snapshot() -> Result<Vec<Collection>> {
    let mut api = api().lock().map_err(|_| Error::Hid("hidapi lock poisoned".into()))?;
    api.reset_devices().map_err(|e| Error::Hid(e.to_string()))?;
    api.add_devices(0, 0).map_err(|e| Error::Hid(e.to_string()))?;
    let mut out = Vec::new();
    for d in api.device_list() {
        let path = d.path().to_string_lossy().into_owned();
        out.push(Collection {
            physical_id: physical_id(&path),
            vid: d.vendor_id(),
            pid: d.product_id(),
            release: d.release_number(),
            interface: d.interface_number(),
            usage_page: d.usage_page(),
            usage: d.usage(),
            product: d.product_string().unwrap_or_default().to_string(),
            manufacturer: d.manufacturer_string().unwrap_or_default().to_string(),
            serial: d.serial_number().unwrap_or_default().to_string(),
            path,
        });
    }
    Ok(out)
}

/// Feature-report channel to one collection.
pub struct FeatureChannel {
    dev: HidDevice,
}

impl FeatureChannel {
    pub fn open(path: &str) -> Result<Self> {
        let api = api().lock().map_err(|_| Error::Hid("hidapi lock poisoned".into()))?;
        let cpath = std::ffi::CString::new(path).map_err(|e| Error::Hid(e.to_string()))?;
        let dev = api.open_path(&cpath).map_err(|e| Error::Hid(e.to_string()))?;
        Ok(Self { dev })
    }

    pub fn report_descriptor(&self) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; 4096];
        let n = self.dev.get_report_descriptor(&mut buf).map_err(|e| Error::Hid(e.to_string()))?;
        buf.truncate(n);
        Ok(buf)
    }

    pub fn set_feature(&self, report: &[u8]) -> Result<()> {
        self.dev.send_feature_report(report).map_err(|e| Error::Hid(e.to_string()))
    }

    /// `buf[0]` must hold the report id.
    pub fn get_feature(&self, buf: &mut [u8]) -> Result<usize> {
        self.dev.get_feature_report(buf).map_err(|e| Error::Hid(e.to_string()))
    }
}

/// Maps a HID interface path to the instance id of its physical device.
#[cfg(windows)]
pub fn physical_id(path: &str) -> String {
    win::physical_id(path).unwrap_or_else(|| fallback_id(path))
}

#[cfg(not(windows))]
pub fn physical_id(path: &str) -> String {
    fallback_id(path)
}

/// Without the device tree: strip collection/interface markers from the path.
fn fallback_id(path: &str) -> String {
    let up = path.to_ascii_uppercase();
    let core = up.split('#').nth(1).unwrap_or(&up).to_string();
    core.split('&').filter(|p| !p.starts_with("MI_") && !p.starts_with("COL")).collect::<Vec<_>>().join("&")
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_Device_IDW, CM_Get_Parent, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CR_SUCCESS,
    };

    /// `\\?\HID#VID_258A&PID_010C&MI_01&Col06#8&2f..&0&0005#{guid}` â†’ `HID\VID_258A&...\8&2f..`
    fn instance_from_path(path: &str) -> Option<String> {
        let p = path.strip_prefix(r"\\?\")?;
        let p = match p.rfind("#{") {
            Some(i) => &p[..i],
            None => p,
        };
        Some(p.replace('#', "\\"))
    }

    fn device_id(inst: u32) -> Option<String> {
        let mut buf = [0u16; 512];
        let r = unsafe { CM_Get_Device_IDW(inst, buf.as_mut_ptr(), buf.len() as u32, 0) };
        if r != CR_SUCCESS {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..n]))
    }

    /// Walks up the device tree past HID collections and USB interface nodes (`&MI_xx`).
    pub fn physical_id(path: &str) -> Option<String> {
        let inst_id = instance_from_path(path)?;
        let wide: Vec<u16> = inst_id.encode_utf16().chain(std::iter::once(0)).collect();
        let mut node = 0u32;
        if unsafe { CM_Locate_DevNodeW(&mut node, wide.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) } != CR_SUCCESS {
            return None;
        }
        let mut id = device_id(node)?;
        for _ in 0..4 {
            let up = id.to_ascii_uppercase();
            let is_hid = up.starts_with("HID\\");
            let is_interface = up.contains("&MI_");
            if !is_hid && !is_interface {
                return Some(id);
            }
            let mut parent = 0u32;
            if unsafe { CM_Get_Parent(&mut parent, node, 0) } != CR_SUCCESS {
                break;
            }
            node = parent;
            id = device_id(node)?;
        }
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_strips_interface_and_collection() {
        let p = r"\\?\HID#VID_258A&PID_010C&MI_01&Col06#8&2f7a&0&0005#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(fallback_id(p), "VID_258A&PID_010C");
    }
}
