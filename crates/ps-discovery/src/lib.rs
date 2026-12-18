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
pub mod generic;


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

/// What discovery decided about one physical device in the last scan, and why. Shown in
/// Settings → Diagnostics so a missing device can be explained instead of guessed at.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Decision {
    /// Physical device id (USB instance id). Redacted in exported reports.
    pub id: String,
    pub vid: u16,
    pub pid: u16,
    pub product: String,
    pub manufacturer: String,
    /// `interface page:usage` of every HID collection, e.g. `if1 FF00:0001`.
    pub collections: Vec<String>,
    /// `driver` (a dedicated or protocol driver), `database` (recognised, detection only),
    /// `unsupported` (shown without a driver), `driver_failed` (shown, the driver crashed),
    /// `ignored` (not a peripheral; not shown).
    pub outcome: String,
    pub adapter: Option<String>,
    /// The dashboard name when the device is shown.
    pub shown_as: Option<String>,
    pub reason: String,
}

static LAST_REPORT: Mutex<Vec<Decision>> = Mutex::new(Vec::new());
/// Set by "Retry" in Diagnostics: forget every cached description and describe again.
static RETRY: AtomicBool = AtomicBool::new(false);

/// The decisions of the most recent scan.
pub fn report() -> Vec<Decision> {
    LAST_REPORT.lock().map(|r| r.clone()).unwrap_or_default()
}

/// Asks the watcher to identify every device again (after a failed initialisation, for example).
pub fn retry_all() {
    RETRY.store(true, Ordering::Relaxed);
    RESCAN.store(true, Ordering::Relaxed);
}

/// Asks the watcher for a fresh scan.
pub fn rescan() {
    RESCAN.store(true, Ordering::Relaxed);
}

pub struct Discovery {
    adapters: Vec<Arc<dyn Adapter>>,
    cache: HashMap<String, Cached>,
    /// The computer's model strings, read once (built-in devices such as the ASUS keyboard).
    model: Option<asus_tuf_a14::SystemModel>,
    /// Whether the computer's own devices (the ASUS keyboard) are looked for. Off in tests.
    platform: bool,
    /// Decisions of the last scan.
    pub decisions: Vec<Decision>,
}

impl Default for Discovery {
    fn default() -> Self {
        Self::new(adapters())
    }
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown error".into())
}

fn summary(cols: &[Collection]) -> Vec<String> {
    let mut v: Vec<String> = cols.iter().map(|c| format!("if{} {:04X}:{:04X}", c.interface, c.usage_page, c.usage)).collect();
    v.sort();
    v
}

impl Discovery {
    pub fn new(adapters: Vec<Arc<dyn Adapter>>) -> Self {
        Self { adapters, cache: HashMap::new(), model: None, platform: true, decisions: Vec::new() }
    }

    /// Discovery over given collections only (tests and fixtures): no platform devices.
    pub fn for_tests() -> Self {
        Self { platform: false, ..Self::default() }
    }

    /// Like `for_tests`, with these adapters (for example one that fails on purpose).
    pub fn for_tests_with(adapters: Vec<Arc<dyn Adapter>>) -> Self {
        Self { platform: false, ..Self::new(adapters) }
    }

    /// One discovery pass. Returns the physical devices to show, sorted by name.
    pub fn scan(&mut self) -> Vec<DeviceInfo> {
        let collections = match ps_hid::snapshot() {
            Ok(c) => c,
            Err(e) => {
                log::warn!("HID enumeration failed: {e}");
                return self.cache.values().map(|c| c.info.clone()).collect();
            }
        };
        let ctx = ProbeContext { processes: running_watched(), allow_probe: true, permitted: permitted(), chosen: chosen() };
        let out = self.scan_collections(collections, &ctx);
        if let Ok(mut r) = LAST_REPORT.lock() {
            *r = self.decisions.clone();
        }
        out
    }

    /// One pass over these collections. Every external keyboard, mouse or peripheral from a known
    /// vendor is returned, whether or not a driver claims it: discovery never depends on
    /// lighting support, and a driver that fails cannot hide a device or stop the others.
    pub fn scan_collections(&mut self, collections: Vec<Collection>, ctx: &ProbeContext) -> Vec<DeviceInfo> {
        if RETRY.swap(false, Ordering::Relaxed) {
            self.cache.clear();
        }
        let mut physical: BTreeMap<String, Vec<Collection>> = BTreeMap::new();
        for c in collections {
            physical.entry(c.physical_id.clone()).or_default().push(c);
        }
        let conflicts: Vec<String> =
            ctx.processes.iter().chain(ctx.permitted.iter()).cloned().chain(ctx.chosen.iter().map(|(k, d)| format!("{k}={d}"))).collect();
        let mut seen = Vec::new();
        let mut decisions = Vec::new();
        for (pid, mut all) in physical {
            all.sort_by(|a, b| a.path.cmp(&b.path));
            let first = all[0].clone();
            let mut decision = Decision {
                id: pid.clone(),
                vid: first.vid,
                pid: first.pid,
                product: all.iter().map(|c| c.product.clone()).find(|p| !p.is_empty()).unwrap_or_default(),
                manufacturer: all.iter().map(|c| c.manufacturer.clone()).find(|p| !p.is_empty()).unwrap_or_default(),
                collections: summary(&all),
                outcome: String::new(),
                adapter: None,
                shown_as: None,
                reason: String::new(),
            };
            // The first adapter (in priority order) that claims any collection drives the device
            // and is given the collections it claims.
            let claim = self.adapters.iter().find_map(|a| {
                let mine: Vec<Collection> = all.iter().filter(|c| a.claims_collection(c)).cloned().collect();
                (!mine.is_empty()).then(|| (a.clone(), mine))
            });
            let verdict = generic::verdict(&pid, &all);
            let signature = all.iter().map(|c| c.path.as_str()).collect::<Vec<_>>().join("|");
            let fresh = match self.cache.get(&pid) {
                Some(c) => c.signature != signature || c.conflicts != conflicts || retry_due(c),
                None => true,
            };
            match claim {
                Some((adapter, cols)) => {
                    decision.adapter = Some(adapter.id().to_string());
                    if fresh {
                        let described = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| adapter.describe(&pid, &cols, ctx)));
                        let info = match described {
                            Ok(info) => info,
                            Err(p) => {
                                let why = panic_text(p.as_ref());
                                log::error!("the {} driver failed on {pid}: {why}", adapter.id());
                                let kind = match &verdict {
                                    generic::Verdict::Peripheral(k) => *k,
                                    generic::Verdict::Ignored(_) => ps_core::DeviceKind::Other,
                                };
                                let mut info = generic::describe(
                                    &pid,
                                    &all,
                                    kind,
                                    &format!(
                                        "The {} driver failed while identifying this device ({why}). It is shown read-only and nothing is sent to it. Settings → Diagnostics → Retry tries again.",
                                        adapter.id()
                                    ),
                                );
                                info.identity = ps_core::Identity::Deferred(match &info.identity {
                                    ps_core::Identity::IdsOnly(t) => t.clone(),
                                    other => format!("{other:?}"),
                                });
                                info
                            }
                        };
                        log::info!("described {} ({}): {:?}", info.name, pid, info.identity);
                        self.cache.insert(pid.clone(), Cached { signature, conflicts: conflicts.clone(), info, at: std::time::Instant::now() });
                    }
                    let info = &self.cache[&pid].info;
                    decision.shown_as = Some(info.name.clone());
                    let failed = matches!(&info.identity, ps_core::Identity::Deferred(t) if t.contains("driver failed"));
                    decision.outcome = if failed {
                        "driver_failed"
                    } else if adapter.id() == detect::ADAPTER || (info.lighting.is_none() && !info.identity.allows_writes() && info.definition.is_some() && !ps_devices::get(info.definition.as_deref().unwrap_or("")).is_some_and(|d| d.controllable())) {
                        "database"
                    } else {
                        "driver"
                    }
                    .to_string();
                    decision.reason = match &info.identity {
                        ps_core::Identity::Confirmed(t) | ps_core::Identity::IdsOnly(t) | ps_core::Identity::Deferred(t) | ps_core::Identity::Mismatch(t) => t.clone(),
                    };
                    seen.push(pid);
                }
                None => match verdict {
                    generic::Verdict::Peripheral(kind) => {
                        if fresh {
                            let info = generic::describe(&pid, &all, kind, &generic::unsupported_reason(&all));
                            log::info!("unsupported peripheral {} ({pid}) shown without a driver", info.name);
                            self.cache.insert(pid.clone(), Cached { signature, conflicts: conflicts.clone(), info, at: std::time::Instant::now() });
                        }
                        let info = &self.cache[&pid].info;
                        decision.outcome = "unsupported".into();
                        decision.adapter = Some(generic::ADAPTER.into());
                        decision.shown_as = Some(info.name.clone());
                        decision.reason = generic::unsupported_reason(&all);
                        seen.push(pid);
                    }
                    generic::Verdict::Ignored(why) => {
                        decision.outcome = "ignored".into();
                        decision.reason = why;
                    }
                },
            }
            decisions.push(decision);
        }
        // Built-in devices: found from the computer's model, not from USB ids.
        if self.platform {
            if let Some(pid) = self.platform(ctx) {
                if let Some(c) = self.cache.get(&pid) {
                    decisions.push(Decision {
                        id: pid.clone(),
                        vid: c.info.vid,
                        pid: c.info.pid,
                        product: c.info.name.clone(),
                        manufacturer: c.info.vendor.clone(),
                        collections: Vec::new(),
                        outcome: "driver".into(),
                        adapter: c.info.adapter.clone(),
                        shown_as: Some(c.info.name.clone()),
                        reason: "Found from the computer's model (built-in keyboard backlight).".into(),
                    });
                }
                seen.push(pid);
            }
        }
        self.cache.retain(|k, _| seen.contains(k));
        decisions.sort_by(|a, b| (a.outcome == "ignored").cmp(&(b.outcome == "ignored")).then(a.product.cmp(&b.product)));
        self.decisions = decisions;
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
                    let list = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| d.scan())) {
                        Ok(l) => l,
                        Err(p) => {
                            // Never let one bad pass end discovery: start over with a fresh state.
                            log::error!("discovery pass failed: {}", panic_text(p.as_ref()));
                            d = Discovery::default();
                            pending = false;
                            next_full = std::time::Instant::now() + Duration::from_secs(2);
                            continue;
                        }
                    };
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
