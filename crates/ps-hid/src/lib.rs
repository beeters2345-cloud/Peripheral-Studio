//! HID transport.
//!
//! * [`snapshot`] lists every HID collection with the id of the physical USB/Bluetooth device it
//!   belongs to, so discovery can show one entry per device however many collections it exposes.
//! * [`FeatureChannel`] is a feature-report channel to one collection. It never decides what may
//!   be sent: adapters wrap it with their own command allow-list.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use hidapi::{HidApi, HidDevice};
use ps_core::{Error, Result};

pub use ps_core::Collection;

pub mod mock;

/// Reports to and from one HID collection. Real channels, recordings and mocks share it, so every
/// driver can be tested without hardware.
pub trait HidIo: Send {
    fn set_feature(&mut self, report: &[u8]) -> Result<()>;
    /// `buf[0]` holds the report id. Returns the number of bytes read.
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize>;
    /// Sends an output report (`report[0]` is the report id, 0 when the device has none).
    fn write(&mut self, report: &[u8]) -> Result<()>;
    /// Reads one input report; 0 bytes when none arrived in time.
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize>;
}

/// Collections nothing may ever be sent to, whatever a driver or a definition says.
///
/// Usage page 0xFF68 is the picture upload channel of AULA keyboards with a screen (F75 Max,
/// F108 Pro and relatives). Writes there have damaged a keyboard's menus permanently.
pub fn forbidden(c: &Collection) -> Option<&'static str> {
    (c.usage_page == 0xFF68).then_some("this is the keyboard's screen channel; Peripheral Studio never writes to it")
}

/// Opens a collection after the permanent safety check ([`forbidden`]).
pub fn open(c: &Collection) -> Result<FeatureChannel> {
    match forbidden(c) {
        Some(why) => Err(Error::Hid(why.into())),
        None => FeatureChannel::open(&c.path),
    }
}

/// The lock that keeps one device's request and reply together (discovery's identity check and
/// the lighting share a device). One per physical device: a device that stops answering must not
/// hold up another one of the same brand.
pub fn bus(physical_id: &str) -> Arc<Mutex<()>> {
    static ALL: Mutex<BTreeMap<String, Weak<Mutex<()>>>> = Mutex::new(BTreeMap::new());
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(b) = all.get(physical_id).and_then(Weak::upgrade) {
        return b;
    }
    all.retain(|_, b| b.strong_count() > 0);
    let b = Arc::new(Mutex::new(()));
    all.insert(physical_id.to_string(), Arc::downgrade(&b));
    b
}

fn api() -> &'static Mutex<HidApi> {
    static API: OnceLock<Mutex<HidApi>> = OnceLock::new();
    API.get_or_init(|| Mutex::new(HidApi::new().expect("hidapi init")))
}

/// Enumerates all HID collections now.
pub fn snapshot() -> Result<Vec<Collection>> {
    if cfg!(feature = "simulation") {
        return Ok(Vec::new());
    }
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
        if cfg!(feature = "simulation") {
            return Err(Error::Hid("a simulation opens no device".into()));
        }
        let api = api().lock().map_err(|_| Error::Hid("hidapi lock poisoned".into()))?;
        let cpath = std::ffi::CString::new(path).map_err(|e| Error::Hid(e.to_string()))?;
        let dev = api.open_path(&cpath).map_err(|e| Error::Hid(open_error(&e.to_string())))?;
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

impl HidIo for FeatureChannel {
    fn set_feature(&mut self, report: &[u8]) -> Result<()> {
        FeatureChannel::set_feature(self, report)
    }
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize> {
        FeatureChannel::get_feature(self, buf)
    }
    fn write(&mut self, report: &[u8]) -> Result<()> {
        self.dev.write(report).map(|_| ()).map_err(|e| Error::Hid(e.to_string()))
    }
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize> {
        self.dev.read_timeout(buf, timeout.as_millis().min(i32::MAX as u128) as i32).map_err(|e| Error::Hid(e.to_string()))
    }
}

/// Maps a HID interface path to the instance id of its physical device.
#[cfg(windows)]
pub fn physical_id(path: &str) -> String {
    win::physical_id(path).unwrap_or_else(|| fallback_id(path))
}

#[cfg(target_os = "linux")]
pub fn physical_id(path: &str) -> String {
    linux::physical_id(std::path::Path::new("/sys/class/hidraw"), path).unwrap_or_else(|| fallback_id(path))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn physical_id(path: &str) -> String {
    fallback_id(path)
}

/// Explains a refused open where the cause is known.
fn open_error(e: &str) -> String {
    if cfg!(target_os = "linux") && (e.contains("Permission denied") || e.contains("EACCES")) {
        format!("{e}. Linux needs Peripheral Studio's udev rules to give your user access to this device: the DEB and RPM packages install them; for the AppImage see docs/linux.md")
    } else {
        e.to_string()
    }
}

/// Linux: hidapi paths are `/dev/hidrawN`. The physical device is the USB device that owns the
/// HID interface: `/sys/class/hidraw/hidrawN/device` resolves to
/// `…/usbB/B-P/B-P:C.I/0003:VVVV:PPPP.NNNN`, so the USB device is two levels up (`B-P`).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod linux {
    use std::path::Path;

    pub fn physical_id(class: &Path, dev_path: &str) -> Option<String> {
        let name = Path::new(dev_path).file_name()?.to_str()?;
        if !name.starts_with("hidraw") {
            return None;
        }
        let hid = std::fs::canonicalize(class.join(name).join("device")).ok()?;
        let usb_device = hid.parent()?.parent()?;
        // Not a USB device (e.g. I2C or Bluetooth): the HID node itself is the device.
        let base = if usb_device.join("idVendor").exists() { usb_device } else { hid.as_path() };
        Some(format!("LINUX:{}", base.to_string_lossy().to_ascii_uppercase()))
    }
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
    fn the_aula_screen_channel_can_never_be_opened() {
        let mut c = Collection { usage_page: 0xFF68, usage: 0x61, ..Default::default() };
        assert!(open(&c).is_err_and(|e| e.to_string().contains("screen")));
        c.usage_page = 0xFF13;
        assert!(forbidden(&c).is_none());
    }

    #[test]
    fn fallback_strips_interface_and_collection() {
        let p = r"\\?\HID#VID_258A&PID_010C&MI_01&Col06#8&2f7a&0&0005#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(fallback_id(p), "VID_258A&PID_010C");
    }

    #[cfg(unix)]
    #[test]
    fn linux_interfaces_of_one_usb_device_share_an_id() {
        let root = std::env::temp_dir().join(format!("ps-hidraw-{}", std::process::id()));
        let usb = root.join("devices/usb1/1-2");
        std::fs::create_dir_all(&usb).unwrap();
        std::fs::write(usb.join("idVendor"), "1532").unwrap();
        let class = root.join("class");
        for (n, iface) in [("hidraw3", "1-2:1.0"), ("hidraw4", "1-2:1.1")] {
            let hid = usb.join(iface).join(format!("0003:1532:008F.000{}", &n[6..]));
            std::fs::create_dir_all(&hid).unwrap();
            std::fs::create_dir_all(class.join(n)).unwrap();
            std::os::unix::fs::symlink(&hid, class.join(n).join("device")).unwrap();
        }
        let a = super::linux::physical_id(&class, "/dev/hidraw3").unwrap();
        let b = super::linux::physical_id(&class, "/dev/hidraw4").unwrap();
        assert_eq!(a, b);
        assert!(super::linux::physical_id(&class, "/dev/sda").is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
