//! Device discovery.
//!
//! Every second the HID collections are enumerated, grouped into physical devices (one entry per
//! device, however many collections it exposes) and offered to the adapters. A device is described
//! once when it appears; it is described again only when its collections change or the vendor
//! software that shares it starts or stops (for example, the identity probe runs after the
//! official AULA app is closed). Devices no adapter claims are never sent anything.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ps_core::{Adapter, Collection, DeviceInfo, ProbeContext};

/// Software that drives devices we support; its presence is reported and defers probes.
#[cfg_attr(not(windows), allow(dead_code))]
const WATCHED_PROCESSES: &[&str] = &["oemdrv.exe", "razerappengine.exe", "openrgb.exe", "signalrgb.exe", "armourycrate.exe", "ghelper.exe"];

/// Adapters whose first hardware contact the owner has permitted (Settings → Hardware tests).
static PERMITTED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Set when something outside the HID bus changed (permissions): the watcher rescans.
static RESCAN: AtomicBool = AtomicBool::new(true);

/// Updates the permitted adapters and asks the watcher for a fresh scan.
pub fn set_permitted(adapters: Vec<String>) {
    if let Ok(mut p) = PERMITTED.lock() {
        *p = adapters;
    }
    RESCAN.store(true, Ordering::Relaxed);
}

fn permitted() -> Vec<String> {
    PERMITTED.lock().map(|p| p.clone()).unwrap_or_default()
}

/// Models chosen by the owner for shared USB ids (`VVVV:PPPP` → definition id).
static CHOSEN: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// Updates the chosen models and asks the watcher for a fresh scan.
pub fn set_chosen(chosen: Vec<(String, String)>) {
    if let Ok(mut c) = CHOSEN.lock() {
        *c = chosen;
    }
    RESCAN.store(true, Ordering::Relaxed);
}

fn chosen() -> Vec<(String, String)> {
    CHOSEN.lock().map(|c| c.clone()).unwrap_or_default()
}

pub mod detect;

pub fn adapters() -> Vec<Arc<dyn Adapter>> {
    // Order matters: dedicated, verified adapters first; the database adapters claim the rest.
    vec![
        Arc::new(aula_f75::AulaF75),
        Arc::new(razer_naga_pro::NagaPro),
        Arc::new(razer_chroma::RazerChroma),
        Arc::new(aula_sonix::AulaSonix),
        Arc::new(bloody::BloodyDirect),
        Arc::new(detect::DatabaseDetect),
    ]
}

struct Cached {
    signature: String,
    conflicts: Vec<String>,
    at: std::time::Instant,
    info: DeviceInfo,
}

pub struct Discovery {
    adapters: Vec<Arc<dyn Adapter>>,
    cache: HashMap<String, Cached>,
    /// The computer's model strings, read once (built-in devices such as the ASUS keyboard).
    model: Option<asus_tuf_a14::SystemModel>,
}

impl Default for Discovery {
    fn default() -> Self {
        Self::new(adapters())
    }
}

impl Discovery {
    pub fn new(adapters: Vec<Arc<dyn Adapter>>) -> Self {
        Self { adapters, cache: HashMap::new(), model: None }
    }

    /// One discovery pass. Returns supported physical devices, sorted by name.
    pub fn scan(&mut self) -> Vec<DeviceInfo> {
        let collections = match ps_hid::snapshot() {
            Ok(c) => c,
            Err(e) => {
                log::warn!("HID enumeration failed: {e}");
                return self.cache.values().map(|c| c.info.clone()).collect();
            }
        };
        let ctx = ProbeContext { processes: running_watched(), allow_probe: true, permitted: permitted(), chosen: chosen() };
        let mut groups: BTreeMap<(String, String), Vec<Collection>> = BTreeMap::new();
        for c in collections {
            if let Some(a) = self.adapters.iter().find(|a| a.claims_collection(&c)) {
                groups.entry((a.id().to_string(), c.physical_id.clone())).or_default().push(c);
            }
        }
        let mut seen = Vec::new();
        for ((adapter_id, pid), mut cols) in groups {
            cols.sort_by(|a, b| a.path.cmp(&b.path));
            let signature = cols.iter().map(|c| c.path.as_str()).collect::<Vec<_>>().join("|");
            let adapter = self.adapters.iter().find(|a| a.id() == adapter_id).expect("adapter").clone();
            let conflicts: Vec<String> =
                ctx.processes.iter().chain(ctx.permitted.iter()).cloned().chain(ctx.chosen.iter().map(|(k, d)| format!("{k}={d}"))).collect();
            let fresh = match self.cache.get(&pid) {
                Some(c) => c.signature != signature || c.conflicts != conflicts || retry_due(c),
                None => true,
            };
            if fresh {
                let info = adapter.describe(&pid, &cols, &ctx);
                log::info!("described {} ({}): {:?}", info.name, pid, info.identity);
                self.cache.insert(pid.clone(), Cached { signature, conflicts, info, at: std::time::Instant::now() });
            }
            seen.push(pid);
        }
        // Built-in devices: found from the computer's model, not from USB ids.
        if let Some(pid) = self.platform(&ctx) {
            seen.push(pid);
        }
        self.cache.retain(|k, _| seen.contains(k));
        let mut out: Vec<DeviceInfo> = self.cache.values().map(|c| c.info.clone()).collect();
        out.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        out
    }
}

/// An identity check that could not run (device busy, interface missing) is tried again after a
/// few seconds instead of staying stuck until the device is replugged.
fn retry_due(c: &Cached) -> bool {
    matches!(c.info.identity, ps_core::Identity::Deferred(_)) && c.at.elapsed() > std::time::Duration::from_secs(5)
}

impl Discovery {
    /// The ASUS TUF A14 keyboard on a supported FA401 laptop. The read-only backlight check runs
    /// only when the owner has permitted it; otherwise nothing is sent to the ATK driver.
    fn platform(&mut self, ctx: &ProbeContext) -> Option<String> {
        let model = self.model.get_or_insert_with(asus_tuf_a14::system::read_model).clone();
        asus_tuf_a14::detect(&model)?;
        let signature = "platform".to_string();
        let conflicts: Vec<String> = ctx.processes.iter().chain(ctx.permitted.iter()).cloned().collect();
        let id = asus_tuf_a14::DEVICE_ID.to_string();
        let fresh = self.cache.get(&id).is_none_or(|c| c.conflicts != conflicts || retry_due(c));
        if fresh {
            let info = asus_tuf_a14::describe(&model, ctx, probe_asus)?;
            log::info!("described {} ({}): {:?}", info.name, id, info.identity);
            self.cache.insert(id.clone(), Cached { signature, conflicts, info, at: std::time::Instant::now() });
        }
        Some(id)
    }
}

fn probe_asus() -> ps_core::Result<u8> {
    let acpi = asus_tuf_a14::acpi::SystemAcpi::open()?;
    asus_tuf_a14::Backlight::new(acpi).probe()
}

/// Runs discovery on a background thread and calls `on_change` with the full list whenever the
/// set of devices or any device's description changes (including once at start).
///
/// A full scan (about 0.1 s) runs only when Windows reports a HID interface arriving or leaving
/// (debounced, because one device brings several interfaces), when watched vendor software starts
/// or stops (checked every `poll`), and every `fallback` as a safety net.
pub fn watch<F>(poll: Duration, fallback: Duration, mut on_change: F) -> std::thread::JoinHandle<()>
where
    F: FnMut(Vec<DeviceInfo>) + Send + 'static,
{
    std::thread::Builder::new()
        .name("ps-discovery".into())
        .spawn(move || {
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            let _registration = hotplug::register(tx);
            let mut d = Discovery::default();
            let mut last = String::new();
            let mut procs = running_watched();
            let mut next_full = std::time::Instant::now();
            let mut pending = true;
            loop {
                if RESCAN.swap(false, Ordering::Relaxed) {
                    pending = true;
                }
                if pending || std::time::Instant::now() >= next_full {
                    // Let a burst of interface notifications settle before scanning.
                    std::thread::sleep(Duration::from_millis(250));
                    while rx.try_recv().is_ok() {}
                    let list = d.scan();
                    let key = format!("{list:?}");
                    if key != last {
                        last = key;
                        on_change(list);
                    }
                    pending = false;
                    next_full = std::time::Instant::now() + fallback;
                }
                match rx.recv_timeout(poll) {
                    Ok(()) => pending = true,
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        let now = running_watched();
                        if now != procs {
                            procs = now;
                            pending = true;
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                        std::thread::sleep(poll);
                        pending = true;
                    }
                }
            }
        })
        .expect("spawn discovery thread")
}

#[cfg(windows)]
mod hotplug {
    use std::ffi::c_void;
    use std::sync::mpsc::Sender;
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_NOTIFY_ACTION, CM_NOTIFY_EVENT_DATA, CM_NOTIFY_FILTER, CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE,
        CM_Register_Notification, CR_SUCCESS, HCMNOTIFICATION,
    };
    use windows_sys::core::GUID;

    /// GUID_DEVINTERFACE_HID
    const HID: GUID = GUID::from_u128(0x4d1e55b2_f16f_11cf_88cb_001111000030);

    pub struct Registration(#[allow(dead_code)] HCMNOTIFICATION);
    // The handle is only kept to hold the registration open for the thread's lifetime.
    unsafe impl Send for Registration {}

    unsafe extern "system" fn callback(
        _h: HCMNOTIFICATION,
        ctx: *const c_void,
        _action: CM_NOTIFY_ACTION,
        _data: *const CM_NOTIFY_EVENT_DATA,
        _size: u32,
    ) -> u32 {
        let tx = unsafe { &*(ctx as *const Sender<()>) };
        let _ = tx.send(());
        0
    }

    /// Registers for HID interface arrival/removal. The sender is leaked on purpose: the
    /// registration lives as long as the process.
    pub fn register(tx: Sender<()>) -> Option<Registration> {
        let ctx = Box::into_raw(Box::new(tx)) as *const c_void;
        let mut filter: CM_NOTIFY_FILTER = unsafe { std::mem::zeroed() };
        filter.cbSize = std::mem::size_of::<CM_NOTIFY_FILTER>() as u32;
        filter.FilterType = CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE;
        filter.u.DeviceInterface.ClassGuid = HID;
        let mut handle: HCMNOTIFICATION = std::ptr::null_mut();
        let r = unsafe { CM_Register_Notification(&filter, ctx, Some(callback), &mut handle) };
        if r == CR_SUCCESS {
            Some(Registration(handle))
        } else {
            log::warn!("CM_Register_Notification failed ({r}); falling back to polling");
            None
        }
    }
}

#[cfg(not(windows))]
mod hotplug {
    pub fn register(_tx: std::sync::mpsc::Sender<()>) -> Option<()> {
        None
    }
}

#[cfg(windows)]
fn running_watched() -> Vec<String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    let mut found = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return found;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e) != 0;
        while ok {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            let name = String::from_utf16_lossy(&e.szExeFile[..n]).to_ascii_lowercase();
            if WATCHED_PROCESSES.contains(&name.as_str()) && !found.contains(&name) {
                found.push(name);
            }
            ok = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    found.sort();
    found
}

#[cfg(not(windows))]
fn running_watched() -> Vec<String> {
    Vec::new()
}
