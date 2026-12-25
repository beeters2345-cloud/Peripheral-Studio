//! Button assignments, on-board settings and device identity: what belongs to one physical device
//! rather than to its lighting.
//!
//! * Files are kept per physical device (`ps-identity`), so every connection of a mouse shares them.
//! * Assignments go to the mouse's working copy, which the mouse forgets when it loses power, and
//!   are applied again when it connects. Only when the owner chooses to store them do they go into
//!   its memory. The mouse's own assignments are saved before the first change.
//! * A profile that moves the left click is on trial: without a confirmation it is taken back.
//! * What a connection cannot take is kept and applied when a connection that can appears.
//! * Buttons that open programs send F13–F24, which this app recognises from that one mouse by Raw
//!   Input. No hook, no injected input, and no other device is affected.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use ps_core::{Connection, DeviceInfo, Identity};
use ps_identity::{Candidate, Question, Registry, Seen};
use ps_remap::action::{Action, Layer};
use ps_remap::protocol::LIVE;
use ps_remap::registry::{Evidence, Setting};
use ps_remap::session::{Entry, OnBoard, Original};
use ps_remap::store::{Caution, Wanted};
use ps_remap::{ButtonProfile, ButtonStore, Buttons, Model, Panel, Remapper, Report, model};
use razer_chroma::device::Io;
use serde::{Deserialize, Serialize};

use crate::lighting::SharedDevices;

type Fun<A, R> = Box<dyn Fn(A) -> R + Send + Sync>;

/// An open mouse: its channel, transaction id and how long it needs to answer.
pub type Opened = (Box<dyn Io>, u8, Duration);

/// A program behind a trigger key of one device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub vid: u16,
    pub pid: u16,
    pub device: String,
    /// Windows virtual key (F13–F24).
    pub vk: u16,
    pub path: String,
    pub args: String,
}

/// What the service needs from the outside; tests use simulated mice.
pub struct Ports {
    pub open: Box<dyn Fn(&DeviceInfo) -> Result<Opened, String> + Send + Sync>,
    /// Permission, conflicts and identity. Shared with the lighting.
    pub access: Box<dyn Fn(&DeviceInfo) -> Result<(), String> + Send + Sync>,
    /// Something changed: the window asks again.
    pub changed: Fun<(), ()>,
    pub triggers: Fun<Vec<Launch>, ()>,
    /// The mouse says which side plate it carries.
    pub plate: Fun<Panel, ()>,
    /// Whether devices get their settings back as soon as they appear.
    pub auto: Box<dyn Fn() -> bool + Send + Sync>,
    pub separate: Box<dyn Fn() -> Vec<String> + Send + Sync>,
    pub rescan: Box<dyn Fn() + Send + Sync>,
    pub root: PathBuf,
    /// How long a trial waits for the owner.
    pub trial: Duration,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Options {
    /// Models whose unconfirmed button commands the owner allowed.
    experimental: BTreeSet<String>,
}

#[derive(Debug, Clone)]
struct Trial {
    token: u64,
    until: Instant,
    /// The profile that was active before.
    before: Option<String>,
    profile: Option<String>,
}

/// One device that is connected now.
#[derive(Debug, Clone, Default)]
struct Live {
    device: String,
    ready: bool,
    retry: Option<Instant>,
    panel: Option<Panel>,
    /// Profile on the mouse: `None` nothing applied yet, `Some(None)` its own assignments.
    applied: Option<Option<String>>,
    error: Option<String>,
    settings_error: Option<String>,
    found: Option<Vec<Entry>>,
    now: Option<OnBoard>,
    waiting: Vec<Setting>,
    trial: Option<Trial>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ControlView {
    pub id: u8,
    pub key: String,
    pub label: String,
    pub place: String,
    pub panel: Option<Panel>,
    pub factory: Option<Action>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrialView {
    pub seconds: u64,
    pub profile: Option<String>,
}

/// Everything the Customize, Performance and Power pages show about one device.
#[derive(Debug, Clone, Serialize)]
pub struct Peripheral {
    pub uuid: String,
    pub model: String,
    pub controls: Vec<ControlView>,
    pub panels: bool,
    pub live_only: bool,
    pub note: String,
    pub sources: Vec<String>,
    /// How well the button commands are known, here and on the best connection.
    pub evidence: Evidence,
    pub best: Evidence,
    pub experimental: bool,
    /// Why nothing can be sent now; `None` when everything is ready.
    pub blocked: Option<String>,
    pub max_dpi: u32,
    pub rates: Vec<u32>,
    pub profiles: Vec<ButtonProfile>,
    pub active: Option<String>,
    /// Profile on the mouse now, which a program in front may have chosen.
    pub applied: Option<String>,
    pub is_applied: bool,
    pub onboard: bool,
    /// What a button does when the profile does not mention it.
    pub base: BTreeMap<Layer, BTreeMap<u8, Action>>,
    /// Whether `base` was read from this mouse (else: factory assignments).
    pub base_read: bool,
    pub panel_detected: Option<Panel>,
    pub panel_chosen: Option<Panel>,
    pub trial: Option<TrialView>,
    pub error: Option<String>,
    pub settings: BTreeMap<Setting, Evidence>,
    pub settings_now: Option<OnBoard>,
    pub wanted: Wanted,
    /// Wanted settings this connection cannot take.
    pub waiting: Vec<Setting>,
    pub settings_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Applied {
    pub report: Option<Report>,
    pub cautions: Vec<Caution>,
    pub trial: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct IdentityState {
    pub devices: Vec<IdentityDevice>,
    /// Questions not put off until the next start.
    pub questions: Vec<Question>,
    pub open: usize,
    pub history: Vec<UndoView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IdentityDevice {
    #[serde(flatten)]
    pub device: ps_identity::Device,
    pub title: String,
    pub present: Vec<String>,
    pub others: Vec<Candidate>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UndoView {
    pub id: String,
    pub time: u64,
    pub change: ps_identity::Change,
    pub text: String,
}

enum Job {
    Look,
    Revert(String, u64),
    Stop,
}

pub struct Peripherals {
    ports: Ports,
    devices: SharedDevices,
    store: ButtonStore,
    registry: Mutex<Registry>,
    questions: Mutex<Vec<Question>>,
    later: Mutex<BTreeSet<String>>,
    live: Mutex<HashMap<String, Live>>,
    options: Mutex<Options>,
    /// One change at a time: files and mice are read, changed and written under it.
    work: Mutex<()>,
    front: Mutex<Option<String>>,
    tx: Sender<Job>,
}

fn grab<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn conn(c: Connection) -> &'static str {
    match c {
        Connection::Wired => "wired",
        Connection::Receiver => "receiver",
        Connection::Bluetooth => "bluetooth",
    }
}

fn model_of(d: &DeviceInfo) -> Option<&'static Model> {
    model(d.definition.as_deref().or(d.adapter.as_deref())?)
}

fn max_dpi(m: &Model) -> u32 {
    ps_devices::get(&m.id).and_then(|d| d.razer()).map_or(0, |r| r.max_dpi).max(if m.id == razer_naga_pro::ADAPTER { 20_000 } else { 100 })
}

const RETRY: Duration = Duration::from_secs(20);

impl Peripherals {
    pub fn new(ports: Ports, devices: SharedDevices) -> Arc<Self> {
        let (tx, rx) = channel();
        let s = Arc::new(Self {
            store: ButtonStore::new(ports.root.join("devices")),
            registry: Mutex::new(Registry::open(&ports.root)),
            options: Mutex::new(std::fs::read(ports.root.join("devices").join("options.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()),
            questions: Mutex::default(),
            later: Mutex::default(),
            live: Mutex::default(),
            work: Mutex::default(),
            front: Mutex::default(),
            devices,
            ports,
            tx,
        });
        let me = s.clone();
        std::thread::Builder::new().name("peripherals".into()).spawn(move || me.run(rx)).ok();
        s
    }

    /// For [`ps_discovery::set_identify`].
    pub fn identify(&self, list: &[&DeviceInfo]) -> ps_discovery::Identified {
        let seen: Vec<Seen> = list
            .iter()
            .map(|d| Seen {
                id: d.id.clone(),
                model: d.definition.clone().or_else(|| d.adapter.clone()).unwrap_or_default(),
                name: d.name.clone(),
                kind: d.kind,
                connection: d.connection,
                vid: d.vid,
                pid: d.pid,
                usb_serial: d.serial.clone(),
                unit: d.unit.clone(),
            })
            .collect();
        let (o, names) = {
            let mut r = grab(&self.registry);
            let o = r.observe(&seen, &(self.ports.separate)());
            let names = o.uuid.iter().filter_map(|(id, u)| Some((id.clone(), r.device(u)?.name.clone()?))).collect();
            (o, names)
        };
        let mut out = ps_discovery::Identified { physical: o.uuid.clone(), names, ..Default::default() };
        for q in &o.questions {
            // The device it may be is here on a better connection: one card until the answer.
            let shown = q.candidates.iter().filter(|c| c.present).find_map(|c| o.uuid.iter().find(|(id, u)| **u == c.uuid && **id != q.id));
            if let Some((id, _)) = shown {
                out.waiting.insert(q.id.clone(), id.clone());
            }
        }
        let changed = std::mem::replace(&mut *grab(&self.questions), o.questions.clone()) != o.questions;
        if changed {
            (self.ports.changed)(());
        }
        out
    }

    /// The device list changed.
    pub fn devices_changed(&self) {
        let _ = self.tx.send(Job::Look);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(Job::Stop);
    }

    fn run(self: Arc<Self>, rx: Receiver<Job>) {
        loop {
            // Idle unless a profile depends on the program in front, or a mouse has to be retried.
            let wait = if self.watches_programs() { Duration::from_secs(1) } else if grab(&self.live).values().any(|l| l.retry.is_some()) { RETRY } else { Duration::from_secs(3600) };
            match rx.recv_timeout(wait) {
                Ok(Job::Look) => {
                    while let Ok(j) = rx.try_recv() {
                        match j {
                            Job::Look => {}
                            Job::Revert(u, t) => self.revert(&u, t),
                            Job::Stop => return,
                        }
                    }
                    self.look();
                }
                Ok(Job::Revert(u, t)) => self.revert(&u, t),
                Err(RecvTimeoutError::Timeout) => {
                    self.program_in_front(front_program());
                    self.look();
                }
                Ok(Job::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn watches_programs(&self) -> bool {
        (self.ports.auto)() && {
            let uuids: Vec<String> = grab(&self.live).keys().cloned().collect();
            uuids.iter().any(|u| self.store.load(u, "").is_ok_and(|b| b.has_app_rules()))
        }
    }

    /// Looks at the connected devices and brings new ones up to date.
    pub fn look(&self) {
        let list: Vec<DeviceInfo> = grab(&self.devices).iter().filter(|d| d.physical.is_some()).cloned().collect();
        let mut gone = false;
        grab(&self.live).retain(|u, l| {
            let here = list.iter().any(|d| d.physical.as_ref() == Some(u) && d.id == l.device);
            gone |= !here;
            here
        });
        let mut changed = gone;
        for d in &list {
            let (Some(uuid), Some(m)) = (d.physical.clone(), model_of(d)) else { continue };
            let due = {
                let mut live = grab(&self.live);
                let l = live.entry(uuid.clone()).or_insert_with(|| Live { device: d.id.clone(), ..Default::default() });
                !l.ready && l.retry.is_none_or(|t| t <= Instant::now())
            };
            if !due || !matches!(d.identity, Identity::Confirmed(_)) || (self.ports.access)(d).is_err() {
                continue;
            }
            changed = true;
            self.connected(d, &uuid, m);
        }
        if changed {
            self.set_triggers();
            (self.ports.changed)(());
        }
    }

    /// A device has just become reachable: plate, settings, then buttons.
    fn connected(&self, d: &DeviceInfo, uuid: &str, m: &'static Model) {
        let _work = grab(&self.work);
        let auto = (self.ports.auto)();
        let mut failed = false;
        if self.buttons_ready(d, m).is_ok() && m.panels {
            match self.open(d, m).and_then(|mut r| r.panel().map_err(|e| e.to_string())) {
                Ok(p) => self.plate_seen(uuid, m, p),
                Err(e) => {
                    log::info!("side plate not read: {e}");
                    failed = true;
                }
            }
        }
        if auto {
            failed |= self.sync_settings(d, uuid, m).is_err();
            let b = self.store.load(uuid, &m.id).unwrap_or_default();
            let front = grab(&self.front).clone();
            if self.buttons_ready(d, m).is_ok() && b.profile_for(front.as_deref()).is_some() {
                failed |= self.apply_now(d, uuid, m, front.as_deref(), false).is_err();
            }
        }
        if let Some(l) = grab(&self.live).get_mut(uuid) {
            l.ready = !failed;
            l.retry = failed.then(|| Instant::now() + RETRY);
        }
    }

    fn plate_seen(&self, uuid: &str, m: &Model, p: Option<Panel>) {
        if let Some(l) = grab(&self.live).get_mut(uuid) {
            l.panel = p;
        }
        let chosen = self.store.load(uuid, &m.id).ok().and_then(|b| b.panel);
        if let (Some(p), None) = (p, chosen) {
            (self.ports.plate)(p);
        }
    }

    /// Reads the plate again (the page asks while it is open: plates are swapped at any time).
    pub fn check_plate(&self, device: &str) -> Result<Option<Panel>, String> {
        let (d, uuid, m) = self.find(device)?;
        if !m.panels {
            return Ok(None);
        }
        self.buttons_ready(&d, m)?;
        let _work = grab(&self.work);
        let p = self.open(&d, m)?.panel().map_err(|e| e.to_string())?;
        let before = grab(&self.live).get(&uuid).and_then(|l| l.panel);
        if before != p {
            self.plate_seen(&uuid, m, p);
            (self.ports.changed)(());
        }
        Ok(p)
    }

    // ---- access -------------------------------------------------------------------------------

    fn find(&self, device: &str) -> Result<(DeviceInfo, String, &'static Model), String> {
        let d = grab(&self.devices).iter().find(|d| d.id == device).cloned().ok_or("The device is not connected.")?;
        let uuid = d.physical.clone().ok_or("This device is still being identified.")?;
        let m = model_of(&d).ok_or("Buttons cannot be assigned on this device.")?;
        Ok((d, uuid, m))
    }

    fn experimental(&self, m: &Model) -> bool {
        grab(&self.options).experimental.contains(&m.id)
    }

    fn buttons_ready(&self, d: &DeviceInfo, m: &Model) -> Result<(), String> {
        if m.best() == Evidence::Unsupported {
            return Err("No confirmed description of this mouse's button commands is known, so its buttons cannot be assigned.".into());
        }
        if m.buttons_on(d.connection) == Evidence::Unsupported {
            return Err(format!("Buttons cannot be assigned over {}. Connect the cable or the receiver: your assignments are kept and applied then.", ps_identity::label(d.connection)));
        }
        if !m.buttons_allowed(d.connection, self.experimental(m)) {
            return Err("The button commands of this model are not confirmed yet. Allow them first to try.".into());
        }
        (self.ports.access)(d)
    }

    fn open(&self, d: &DeviceInfo, m: &'static Model) -> Result<Remapper<Box<dyn Io>>, String> {
        let (io, tid, wait) = (self.ports.open)(d)?;
        Ok(Remapper::new(io, m, tid, wait).sharing(ps_hid::bus(&d.id)))
    }

    // ---- buttons ------------------------------------------------------------------------------

    /// Brings the wanted profile onto the mouse. Call with `work` held.
    fn apply_now(&self, d: &DeviceInfo, uuid: &str, m: &'static Model, front: Option<&str>, trial: bool) -> Result<Report, String> {
        let r = self.apply_inner(d, uuid, m, front, trial);
        if let Some(l) = grab(&self.live).get_mut(uuid) {
            l.error = r.as_ref().err().cloned();
        }
        r
    }

    fn apply_inner(&self, d: &DeviceInfo, uuid: &str, m: &'static Model, front: Option<&str>, trial: bool) -> Result<Report, String> {
        self.buttons_ready(d, m)?;
        let mut b = self.store.load(uuid, &m.id)?;
        let mut r = self.open(d, m)?;
        let err = |e: ps_core::Error| e.to_string();
        let profile = b.profile_for(front).cloned();
        if let Some(p) = &profile {
            b.guard(p, m)?;
        }
        if b.original.is_none() {
            if profile.is_none() {
                return Ok(Report::default());
            }
            let slot = r.active_profile().map_err(err)?;
            let entries = r.read_all(LIVE).map_err(err)?;
            b.original = Some(Original { format: 1, model: m.id.clone(), slot, taken: ps_profiles::now_unix(), entries });
        }
        let plan = b.plan(profile.as_ref(), m, max_dpi(m))?;
        // Written down before the mouse changes, so an interrupted apply can still be put back.
        b.touched.extend(plan.entries.iter().map(|e| (e.button, e.layer)));
        self.store.save(uuid, &b)?;
        // A program in front changes the working copy only: memory wears.
        let by_program = profile.as_ref().map(|p| &p.id) != b.active_profile().map(|p| &p.id);
        let slot = b.original.as_ref().map_or(1, |o| o.slot);
        let slots: &[u8] = if b.onboard && !m.live_only && !trial && !by_program { &[slot, LIVE] } else { &[LIVE] };
        let report = r.apply(slots, &plan.entries).map_err(|f| {
            if f.restored {
                format!("The assignments were not applied and the mouse is as it was: {}", f.error)
            } else {
                format!("The assignments were not applied and some buttons may have changed: {}. Unplug the mouse or switch it off and on to get its own assignments back.", f.error)
            }
        })?;
        if let Some(l) = grab(&self.live).get_mut(uuid) {
            l.applied = Some(profile.map(|p| p.id));
        }
        self.set_triggers();
        Ok(report)
    }

    /// Hands the programs of all applied profiles to the key listener.
    fn set_triggers(&self) {
        let live = grab(&self.live).clone();
        let mut out = Vec::new();
        for d in grab(&self.devices).iter() {
            let Some((uuid, m)) = d.physical.as_ref().zip(model_of(d)) else { continue };
            let Some(Some(Some(id))) = live.get(uuid).map(|l| l.applied.clone()) else { continue };
            let Ok(b) = self.store.load(uuid, &m.id) else { continue };
            if let Some(p) = b.profile(&id).and_then(|p| b.plan(Some(p), m, max_dpi(m)).ok()) {
                out.extend(p.triggers.into_iter().map(|t| Launch { vid: d.vid, pid: d.pid, device: d.id.clone(), vk: u16::from(t.usage) - 0x68 + 0x7C, path: t.path, args: t.args }));
            }
        }
        (self.ports.triggers)(out);
    }

    /// Makes a profile (or none) active and applies it.
    pub fn activate(&self, device: &str, id: Option<String>) -> Result<Applied, String> {
        let (d, uuid, m) = self.find(device)?;
        let _work = grab(&self.work);
        let mut b = self.store.load(&uuid, &m.id)?;
        let p = match &id {
            Some(i) => Some(b.profile(i).ok_or("That profile does not exist.")?.clone()),
            None => None,
        };
        let cautions = p.as_ref().map(|p| b.cautions(p, m)).unwrap_or_default();
        if let Some(p) = &p {
            b.guard(p, m)?;
        }
        // Without a connection that takes buttons the choice is kept for later.
        if let Err(e) = self.buttons_ready(&d, m) {
            if m.buttons_on(d.connection) == Evidence::Unsupported && m.best() != Evidence::Unsupported {
                b.active = id;
                self.store.save(&uuid, &b)?;
                (self.ports.changed)(());
                return Ok(Applied { report: None, cautions, trial: false });
            }
            return Err(e);
        }
        let running = grab(&self.live).get(&uuid).and_then(|l| l.trial.clone());
        let before = running.map_or(b.active.clone(), |t| t.before);
        let trial = cautions.iter().any(|c| c.code == "left_click") && before != id;
        let old = b.active.clone();
        b.active = id.clone();
        self.store.save(&uuid, &b)?;
        let r = self.apply_now(&d, &uuid, m, None, trial);
        if r.is_err() || trial {
            // Until it is confirmed (or if it failed) a restart brings the old profile back.
            let mut b = self.store.load(&uuid, &m.id)?;
            b.active = if trial { before.clone() } else { old };
            self.store.save(&uuid, &b)?;
        }
        let token = ps_profiles::now_unix().wrapping_mul(1000) ^ u64::from(rand_token());
        if let Some(l) = grab(&self.live).get_mut(&uuid) {
            l.trial = (trial && r.is_ok()).then(|| Trial { token, until: Instant::now() + self.ports.trial, before, profile: id });
        }
        if trial && r.is_ok() {
            let (tx, wait) = (self.tx.clone(), self.ports.trial);
            std::thread::spawn(move || {
                std::thread::sleep(wait);
                let _ = tx.send(Job::Revert(uuid, token));
            });
        }
        (self.ports.changed)(());
        Ok(Applied { report: Some(r?), cautions, trial })
    }

    /// The owner can still click: the trial profile stays.
    pub fn keep(&self, device: &str) -> Result<(), String> {
        let (d, uuid, m) = self.find(device)?;
        let _work = grab(&self.work);
        let t = grab(&self.live).get_mut(&uuid).and_then(|l| l.trial.take()).ok_or("There is nothing to confirm.")?;
        let mut b = self.store.load(&uuid, &m.id)?;
        b.active = t.profile;
        self.store.save(&uuid, &b)?;
        if b.onboard {
            self.apply_now(&d, &uuid, m, None, false)?;
        }
        (self.ports.changed)(());
        Ok(())
    }

    /// Ends a trial nobody confirmed (`token` 0: the owner asked).
    fn revert(&self, uuid: &str, token: u64) {
        let _work = grab(&self.work);
        let device = {
            let mut live = grab(&self.live);
            let Some(l) = live.get_mut(uuid) else { return };
            if !l.trial.as_ref().is_some_and(|t| token == 0 || t.token == token) {
                return;
            }
            l.trial = None;
            l.device.clone()
        };
        if let Ok((d, uuid, m)) = self.find(&device) {
            // The stored profile is still the one from before.
            if let Err(e) = self.apply_now(&d, &uuid, m, None, false) {
                log::warn!("taking the trial assignments back failed: {e}");
            }
        }
        (self.ports.changed)(());
    }

    pub fn revert_now(&self, device: &str) -> Result<(), String> {
        let (_, uuid, _) = self.find(device)?;
        self.revert(&uuid, 0);
        Ok(())
    }

    /// Whether a connected mouse has a button profile in use (for the tray's recovery entry).
    pub fn any_changed(&self) -> bool {
        grab(&self.live).values().any(|l| l.trial.is_some() || l.applied.clone().flatten().is_some())
    }

    /// Recovery: every button of every connected mouse as it was before Peripheral Studio.
    pub fn restore_all(&self) -> Vec<String> {
        let ids: Vec<String> = grab(&self.devices).iter().filter(|d| d.physical.is_some() && model_of(d).is_some()).map(|d| d.id.clone()).collect();
        ids.iter().filter_map(|d| self.restore(d).err()).collect()
    }

    pub fn restore(&self, device: &str) -> Result<(), String> {
        let (d, uuid, m) = self.find(device)?;
        let _work = grab(&self.work);
        let mut b = self.store.load(&uuid, &m.id)?;
        if let Some(l) = grab(&self.live).get_mut(&uuid) {
            l.trial = None;
        }
        b.active = None;
        self.store.save(&uuid, &b)?;
        let r = if b.touched.is_empty() { Ok(Report::default()) } else { self.apply_now(&d, &uuid, m, None, false) };
        if let Some(l) = grab(&self.live).get_mut(&uuid) {
            l.found = None;
        }
        self.set_triggers();
        (self.ports.changed)(());
        r.map(drop)
    }

    /// Changes the profiles or options of a device without touching the mouse.
    fn edit<T>(&self, device: &str, f: impl FnOnce(&mut Buttons, &'static Model) -> Result<T, String>) -> Result<T, String> {
        let (_, uuid, m) = self.find(device)?;
        let _work = grab(&self.work);
        let mut b = self.store.load(&uuid, &m.id)?;
        let v = f(&mut b, m)?;
        self.store.save(&uuid, &b)?;
        drop(_work);
        // App rules may have changed: the worker recomputes how often to look.
        let _ = self.tx.send(Job::Look);
        (self.ports.changed)(());
        Ok(v)
    }

    pub fn save_profile(&self, device: &str, p: ButtonProfile) -> Result<ButtonProfile, String> {
        self.edit(device, |b, m| {
            b.guard(&p, m)?;
            b.save(p, m, max_dpi(m))
        })
    }

    pub fn duplicate(&self, device: &str, id: &str) -> Result<ButtonProfile, String> {
        self.edit(device, |b, _| b.duplicate(id))
    }

    /// Deleting the profile in use gives the mouse its own assignments back first.
    pub fn delete(&self, device: &str, id: &str) -> Result<(), String> {
        let (d, uuid, m) = self.find(device)?;
        let in_use = self.store.load(&uuid, &m.id)?.active.as_deref() == Some(id);
        if in_use && self.buttons_ready(&d, m).is_ok() {
            self.activate(device, None)?;
        }
        self.edit(device, |b, _| {
            b.delete(id);
            Ok(())
        })
    }

    pub fn choose_panel(&self, device: &str, p: Option<Panel>) -> Result<(), String> {
        self.edit(device, |b, m| {
            if !m.panels {
                return Err("This mouse has no exchangeable side plates.".into());
            }
            b.panel = p;
            Ok(())
        })?;
        let (_, uuid, _) = self.find(device)?;
        if let Some(p) = p.or_else(|| grab(&self.live).get(&uuid).and_then(|l| l.panel)) {
            (self.ports.plate)(p);
        }
        Ok(())
    }

    /// Whether assignments are also stored in the mouse. Turning it off puts the stored ones back.
    pub fn set_onboard(&self, device: &str, on: bool) -> Result<(), String> {
        let (d, uuid, m) = self.find(device)?;
        if on && m.live_only {
            return Err("This mouse has no documented way to store assignments.".into());
        }
        self.buttons_ready(&d, m)?;
        let _work = grab(&self.work);
        let mut b = self.store.load(&uuid, &m.id)?;
        if b.onboard == on {
            return Ok(());
        }
        if let (false, Some(o)) = (on, &b.original) {
            let back = b.plan(None, m, max_dpi(m))?;
            self.open(&d, m)?.apply(&[o.slot], &back.entries).map_err(|f| format!("The stored assignments could not be put back: {}", f.error))?;
        }
        b.onboard = on;
        self.store.save(&uuid, &b)?;
        let r = if on && b.active.is_some() { self.apply_now(&d, &uuid, m, None, false).map(drop) } else { Ok(()) };
        if r.is_err() {
            let mut b = self.store.load(&uuid, &m.id)?;
            b.onboard = false;
            self.store.save(&uuid, &b)?;
        }
        (self.ports.changed)(());
        r
    }

    pub fn allow_experimental(&self, model_id: &str, on: bool) -> Result<(), String> {
        let m = model(model_id).filter(|m| m.best() == Evidence::Experimental).ok_or("Nothing to allow for this model.")?;
        {
            let mut o = grab(&self.options);
            if on { o.experimental.insert(m.id.clone()) } else { o.experimental.remove(&m.id) };
            ps_profiles::write_atomic(&self.ports.root.join("devices").join("options.json"), &serde_json::to_vec_pretty(&*o).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        }
        (self.ports.changed)(());
        Ok(())
    }

    pub fn export(&self, device: &str, id: &str, to: &Path) -> Result<(), String> {
        let (_, uuid, m) = self.find(device)?;
        self.store.export(&self.store.load(&uuid, &m.id)?, id, to)
    }

    pub fn import(&self, device: &str, from: &Path) -> Result<(ButtonProfile, usize), String> {
        self.edit(device, |b, m| self.store.import(b, m, max_dpi(m), from))
    }

    /// Reads what the buttons do now, for the page. Changes nothing.
    pub fn read(&self, device: &str) -> Result<(), String> {
        let (d, uuid, m) = self.find(device)?;
        self.buttons_ready(&d, m)?;
        let _work = grab(&self.work);
        let b = self.store.load(&uuid, &m.id)?;
        let mut r = self.open(&d, m)?;
        // Once buttons were changed, the mouse's own assignments are the saved ones.
        let found = if b.original.is_none() { Some(r.read_all(LIVE).map_err(|e| e.to_string())?) } else { None };
        let now = if m.settings.is_empty() { None } else { r.settings().ok() };
        if let Some(l) = grab(&self.live).get_mut(&uuid) {
            l.found = found.or(l.found.take());
            l.now = now.or(l.now.take());
        }
        (self.ports.changed)(());
        Ok(())
    }

    /// The program in front changed: use its profile, or go back to the active one.
    pub fn program_in_front(&self, exe: Option<String>) {
        if std::mem::replace(&mut *grab(&self.front), exe.clone()) == exe {
            return;
        }
        let list: Vec<DeviceInfo> = grab(&self.devices).iter().filter(|d| d.physical.is_some()).cloned().collect();
        for d in &list {
            let (Some(uuid), Some(m)) = (d.physical.clone(), model_of(d)) else { continue };
            let _work = grab(&self.work);
            let Ok(b) = self.store.load(&uuid, &m.id) else { continue };
            let want = b.profile_for(exe.as_deref()).map(|p| p.id.clone());
            let skip = grab(&self.live).get(&uuid).is_none_or(|l| !l.ready || l.trial.is_some() || l.applied.clone().flatten() == want);
            if b.has_app_rules() && !skip {
                if let Err(e) = self.apply_now(d, &uuid, m, exe.as_deref(), false) {
                    log::warn!("switching the button profile failed: {e}");
                }
                (self.ports.changed)(());
            }
        }
    }

    // ---- on-board settings --------------------------------------------------------------------

    /// Applies the wanted settings this connection can take and notes the others.
    fn sync_settings(&self, d: &DeviceInfo, uuid: &str, m: &'static Model) -> Result<(), String> {
        let want = self.store.wanted(uuid)?.on(conn(d.connection));
        let can = |s| ps_remap::registry::allowed(m.setting_on(s, d.connection), self.experimental(m));
        let mut now = OnBoard::default();
        let mut waiting = Vec::new();
        let mut sort = |s: Setting, set: bool| {
            if set && !can(s) {
                waiting.push(s);
            }
            set && can(s)
        };
        if sort(Setting::DpiStages, want.stages.is_some()) {
            now.stages = want.stages.clone();
        }
        if sort(Setting::Polling, want.polling.is_some()) {
            now.polling = want.polling;
        }
        if sort(Setting::Sleep, want.sleep.is_some()) {
            now.sleep = want.sleep;
        }
        if sort(Setting::LowBattery, want.low_battery.is_some()) {
            now.low_battery = want.low_battery;
        }
        let r = if now == OnBoard::default() {
            Ok(None)
        } else {
            (self.ports.access)(d).and_then(|()| self.open(d, m)).and_then(|mut r| {
                r.apply_settings(&now, max_dpi(m)).map_err(|e| e.to_string())?;
                r.settings().map(Some).map_err(|e| e.to_string())
            })
        };
        if let Some(l) = grab(&self.live).get_mut(uuid) {
            l.waiting = waiting;
            l.settings_error = r.as_ref().err().cloned();
            if let Ok(Some(n)) = &r {
                l.now = Some(n.clone());
            }
        }
        r.map(drop)
    }

    /// Saves the wanted settings and applies them where possible.
    pub fn save_settings(&self, device: &str, w: Wanted) -> Result<(), String> {
        let (d, uuid, m) = self.find(device)?;
        w.check(max_dpi(m))?;
        let _work = grab(&self.work);
        self.store.save_wanted(&uuid, &w)?;
        let r = self.sync_settings(&d, &uuid, m);
        (self.ports.changed)(());
        r
    }

    // ---- the window ---------------------------------------------------------------------------

    pub fn state(&self, device: &str) -> Result<Peripheral, String> {
        let (d, uuid, m) = self.find(device)?;
        let b = self.store.load(&uuid, &m.id)?;
        let live = grab(&self.live).get(&uuid).cloned().unwrap_or_default();
        let mut base: BTreeMap<Layer, BTreeMap<u8, Action>> = BTreeMap::new();
        for c in &m.controls {
            for layer in Layer::ALL {
                let read = live.found.as_ref().and_then(|f| f.iter().find(|e| e.button == c.id && e.layer == layer)).map(|e| Action::decode(e.binding));
                let a = if b.original.is_some() { b.effective(None, m, c.id, layer) } else { read.or_else(|| c.factory.map(Action::decode)) };
                if let Some(a) = a {
                    base.entry(layer).or_default().insert(c.id, a);
                }
            }
        }
        let razer = ps_devices::get(&m.id).and_then(|d| d.razer());
        Ok(Peripheral {
            uuid: uuid.clone(),
            model: m.id.clone(),
            controls: m.controls.iter().map(|c| ControlView { id: c.id, key: c.key.clone(), label: c.label.clone(), place: c.place.clone(), panel: c.panel, factory: c.factory.map(Action::decode) }).collect(),
            panels: m.panels,
            live_only: m.live_only,
            note: m.note.clone(),
            sources: m.sources.clone(),
            evidence: m.buttons_on(d.connection),
            best: m.best(),
            experimental: self.experimental(m),
            blocked: self.buttons_ready(&d, m).err(),
            max_dpi: max_dpi(m),
            rates: razer.map(|r| r.polling.clone()).filter(|r| !r.is_empty()).unwrap_or_else(|| vec![1000, 500, 125]),
            base_read: b.original.is_some() || live.found.is_some(),
            active: b.active.clone(),
            profiles: b.profiles,
            applied: live.applied.clone().flatten(),
            is_applied: live.applied.is_some(),
            onboard: b.onboard,
            base,
            panel_detected: live.panel,
            panel_chosen: b.panel,
            trial: live.trial.map(|t| TrialView { seconds: t.until.saturating_duration_since(Instant::now()).as_secs(), profile: t.profile }),
            error: live.error,
            settings: m.settings.iter().map(|s| (*s, m.setting_on(*s, d.connection))).collect(),
            settings_now: live.now,
            wanted: self.store.wanted(&uuid)?,
            waiting: live.waiting,
            settings_error: live.settings_error,
        })
    }

    pub fn identity(&self) -> IdentityState {
        let r = grab(&self.registry);
        let q = grab(&self.questions).clone();
        let later = grab(&self.later);
        IdentityState {
            devices: r
                .devices()
                .iter()
                .map(|d| IdentityDevice {
                    title: d.title().to_string(),
                    present: d.links.iter().filter(|l| r.is_present(&l.key)).map(|l| l.key.clone()).collect(),
                    others: r.others(&d.uuid),
                    device: d.clone(),
                })
                .collect(),
            open: q.len(),
            questions: q.into_iter().filter(|q| !later.contains(&q.key)).collect(),
            history: r.history().iter().rev().map(|u| UndoView { id: u.id.clone(), time: u.time, change: u.change, text: u.text.clone() }).collect(),
        }
    }

    /// "Later": asked again at the next start.
    pub fn ask_later(&self, key: &str) {
        grab(&self.later).insert(key.to_string());
        (self.ports.changed)(());
    }

    /// Runs a change of the registry, then looks at the devices again.
    pub fn identity_change(&self, f: impl FnOnce(&mut Registry) -> Result<(), String>) -> Result<IdentityState, String> {
        {
            let _work = grab(&self.work);
            f(&mut grab(&self.registry))?;
        }
        (self.ports.rescan)();
        (self.ports.changed)(());
        Ok(self.identity())
    }
}

fn rand_token() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    (std::collections::hash_map::RandomState::new().build_hasher().finish() as u32) | 1
}

/// Opens a real mouse. Only its control collection is used.
pub fn open_real(d: &DeviceInfo) -> Result<Opened, String> {
    let cols: Vec<_> = ps_hid::snapshot().map_err(|e| e.to_string())?.into_iter().filter(|c| c.physical_id == d.id).collect();
    let wait = if d.connection == Connection::Wired { Duration::from_micros(800) } else { Duration::from_millis(31) };
    let id = d.adapter.as_deref().unwrap_or_default();
    let (path, tid) = if id == razer_naga_pro::ADAPTER {
        (razer_naga_pro::control_collection(&cols).map_err(|e| e.to_string())?.path.clone(), 0x1F)
    } else {
        let p = ps_devices::get(id).and_then(|d| d.razer()).ok_or("This device is not a Razer mouse Peripheral Studio knows.")?;
        (razer_chroma::control_collection(p, &cols).map_err(|e| e.to_string())?.path.clone(), ps_devices::parse_hex(&p.transaction_id).unwrap_or(0x1F))
    };
    Ok((Box::new(ps_hid::FeatureChannel::open(&path).map_err(|e| e.to_string())?), tid, wait))
}

/// File name of the program in front. Asks Windows for the name only; the program is not opened
/// for reading and nothing is kept.
#[cfg(windows)]
fn front_program() -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: plain Win32 calls; the handle is closed and the buffer length is passed.
    let ok = unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        if pid == 0 {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        ok
    };
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    (ok != 0).then(|| path.rsplit('\\').next().unwrap_or_default().to_string()).filter(|s| !s.is_empty())
}

#[cfg(not(windows))]
fn front_program() -> Option<String> {
    None
}

/// Opens a program the owner assigned to a button, like a double-click on it would.
#[cfg(windows)]
pub fn launch(path: &str, args: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (verb, file, params) = (wide("open"), wide(path), wide(args));
    let dir = Path::new(path).parent().map(|p| wide(&p.to_string_lossy()));
    // SAFETY: all strings are zero-terminated and outlive the call.
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), params.as_ptr(), dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()), 1) };
    if r as usize <= 32 {
        log::warn!("a program assigned to a button could not be opened (code {})", r as usize);
    }
}

#[cfg(not(windows))]
pub fn launch(_: &str, _: &str) {}

#[cfg(test)]
#[path = "peripherals_tests.rs"]
mod tests;

// ---- commands ---------------------------------------------------------------------------------

type Per<'a> = tauri::State<'a, Arc<Peripherals>>;

async fn off<T: Send + 'static>(p: &Per<'_>, f: impl FnOnce(&Peripherals) -> Result<T, String> + Send + 'static) -> Result<T, String> {
    let p = p.inner().clone();
    tauri::async_runtime::spawn_blocking(move || f(&p)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn peripheral_state(p: Per<'_>, device: String) -> Result<Peripheral, String> {
    off(&p, move |p| p.state(&device)).await
}

#[tauri::command]
pub async fn peripheral_read(p: Per<'_>, device: String) -> Result<(), String> {
    off(&p, move |p| p.read(&device)).await
}

#[tauri::command]
pub async fn peripheral_plate(p: Per<'_>, device: String) -> Result<Option<Panel>, String> {
    off(&p, move |p| p.check_plate(&device)).await
}

#[tauri::command]
pub async fn buttons_save(p: Per<'_>, device: String, profile: ButtonProfile) -> Result<ButtonProfile, String> {
    off(&p, move |p| p.save_profile(&device, profile)).await
}

#[tauri::command]
pub async fn buttons_duplicate(p: Per<'_>, device: String, id: String) -> Result<ButtonProfile, String> {
    off(&p, move |p| p.duplicate(&device, &id)).await
}

#[tauri::command]
pub async fn buttons_delete(p: Per<'_>, device: String, id: String) -> Result<(), String> {
    off(&p, move |p| p.delete(&device, &id)).await
}

#[tauri::command]
pub async fn buttons_activate(p: Per<'_>, device: String, id: Option<String>) -> Result<Applied, String> {
    off(&p, move |p| p.activate(&device, id)).await
}

#[tauri::command]
pub async fn buttons_keep(p: Per<'_>, device: String) -> Result<(), String> {
    off(&p, move |p| p.keep(&device)).await
}

#[tauri::command]
pub async fn buttons_revert(p: Per<'_>, device: String) -> Result<(), String> {
    off(&p, move |p| p.revert_now(&device)).await
}

#[tauri::command]
pub async fn buttons_restore(p: Per<'_>, device: String) -> Result<(), String> {
    off(&p, move |p| p.restore(&device)).await
}

#[tauri::command]
pub async fn buttons_panel(p: Per<'_>, device: String, panel: Option<Panel>) -> Result<(), String> {
    off(&p, move |p| p.choose_panel(&device, panel)).await
}

#[tauri::command]
pub async fn buttons_onboard(p: Per<'_>, device: String, on: bool) -> Result<(), String> {
    off(&p, move |p| p.set_onboard(&device, on)).await
}

#[tauri::command]
pub async fn buttons_experimental(p: Per<'_>, model: String, on: bool) -> Result<(), String> {
    off(&p, move |p| p.allow_experimental(&model, on)).await
}

#[tauri::command]
pub async fn buttons_export(p: Per<'_>, device: String, id: String, path: PathBuf) -> Result<(), String> {
    off(&p, move |p| p.export(&device, &id, &path)).await
}

#[tauri::command]
pub async fn buttons_import(p: Per<'_>, device: String, path: PathBuf) -> Result<(ButtonProfile, usize), String> {
    off(&p, move |p| p.import(&device, &path)).await
}

#[tauri::command]
pub async fn peripheral_settings_save(p: Per<'_>, device: String, wanted: Wanted) -> Result<(), String> {
    off(&p, move |p| p.save_settings(&device, wanted)).await
}

#[tauri::command]
pub fn identity_state(p: Per<'_>) -> IdentityState {
    p.identity()
}

#[tauri::command]
pub fn identity_later(p: Per<'_>, key: String) {
    p.ask_later(&key);
}

/// The owner's decisions about which connections are one device.
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum IdentityOp {
    Link { key: String, uuid: String },
    Reject { key: String },
    Unlink { key: String },
    Merge { keep: String, other: String },
    Undo { id: String },
    Rename { uuid: String, name: String },
    Forget { key: String },
}

#[tauri::command]
pub async fn identity_change(p: Per<'_>, change: IdentityOp) -> Result<IdentityState, String> {
    off(&p, move |p| {
        p.identity_change(|r| match change {
            IdentityOp::Link { key, uuid } => r.link(&key, &uuid),
            IdentityOp::Reject { key } => r.reject(&key),
            IdentityOp::Unlink { key } => r.unlink(&key).map(drop),
            IdentityOp::Merge { keep, other } => r.merge(&keep, &other),
            IdentityOp::Undo { id } => r.undo(&id),
            IdentityOp::Rename { uuid, name } => r.rename(&uuid, &name),
            IdentityOp::Forget { key } => r.forget(&key),
        })
    })
    .await
}
