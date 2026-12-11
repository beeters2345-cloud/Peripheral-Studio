//! Lighting service: previews, live output, persistent saves and profiles.
//!
//! * One render thread per device renders the current source (a Studio scene or a firmware-effect
//!   preview) at 30 fps and emits `rgb-frame` events for the in-app preview.
//! * When live output is on, a separate output thread sends only the most recent frame to the
//!   device, never faster than the adapter allows (frames are dropped, never queued).
//! * Persistent saves read-modify-write the keyboard's tables after a backup.
//!
//! Every path that sends to a device checks: hardware output enabled for that adapter (off by
//! default until a hardware test), identity confirmed, no vendor app sharing the channel.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aula_f75::lighting::HardwareLighting;
use aula_f75::protocol::{self as p, LedBlock};
use aula_f75::F75;
use ps_core::{DeviceInfo, Identity, Rgb};
use ps_hid::FeatureChannel;
use ps_profiles::{LightingProfile, ProfileStore};
use ps_rgb::{Engine, Scene};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

pub type SharedDevices = Arc<Mutex<Vec<DeviceInfo>>>;
type Handle = Arc<Mutex<Option<F75<FeatureChannel>>>>;

/// What a device's preview shows.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    Studio { scene: Scene },
    Hardware { lighting: HardwareLighting },
}

#[derive(Debug, Clone, Serialize)]
struct FramePayload {
    device: String,
    colors: Vec<Rgb>,
    /// The preview approximates a firmware effect.
    approximate: bool,
    /// Live output is sending these frames to the device.
    live: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LiveStatus {
    pub device: String,
    pub on: bool,
    pub message: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Adapters allowed to receive writes and live frames.
    #[serde(default)]
    pub hardware_output: HashMap<String, bool>,
}

enum Msg {
    Source(Source),
    LiveScene(Scene),
    Key(u16),
    Preview(bool),
    Live(bool),
    Stop,
}

struct Session {
    tx: Sender<Msg>,
}

pub struct Lighting {
    app: AppHandle,
    devices: SharedDevices,
    store: ProfileStore,
    settings_path: PathBuf,
    settings: Mutex<Settings>,
    handles: Mutex<HashMap<String, Handle>>,
    sessions: Mutex<HashMap<String, Session>>,
    /// Devices with live output on.
    live_on: Mutex<HashSet<String>>,
    backup_root: PathBuf,
}

fn app_data() -> PathBuf {
    ProfileStore::default_root().parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."))
}

impl Lighting {
    pub fn new(app: AppHandle, devices: SharedDevices) -> Arc<Self> {
        let settings_path = app_data().join("settings.json");
        let settings = std::fs::read(&settings_path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Arc::new(Self {
            app,
            devices,
            store: ProfileStore::new(ProfileStore::default_root()),
            settings_path,
            settings: Mutex::new(settings),
            handles: Mutex::new(HashMap::new()),
            sessions: Mutex::new(HashMap::new()),
            live_on: Mutex::new(HashSet::new()),
            backup_root: app_data().join("backups"),
        })
    }

    // ---- settings ---------------------------------------------------------------------------

    pub fn settings(&self) -> Settings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn set_hardware_output(&self, adapter: &str, on: bool) -> Result<Settings, String> {
        let mut s = self.settings.lock().map_err(|_| "settings lock")?;
        s.hardware_output.insert(adapter.to_string(), on);
        if let Some(dir) = self.settings_path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(&self.settings_path, serde_json::to_vec_pretty(&*s).expect("settings json")).map_err(|e| e.to_string())?;
        Ok(s.clone())
    }

    // ---- device access ----------------------------------------------------------------------

    fn device(&self, id: &str) -> Result<DeviceInfo, String> {
        self.devices
            .lock()
            .map_err(|_| "device list lock")?
            .iter()
            .find(|d| d.id == id)
            .cloned()
            .ok_or_else(|| "The device is not connected.".to_string())
    }

    /// Gate shared by every read or write on the device.
    fn check_access(&self, d: &DeviceInfo, writing: bool) -> Result<(), String> {
        if d.adapter.as_deref() != Some("aula-f75") || d.connection != ps_core::Connection::Wired {
            return Err("Lighting control is available for the AULA F75 over the cable only.".into());
        }
        if !d.conflicts.is_empty() {
            return Err(format!("{} is running and shares the keyboard. Close it first.", d.conflicts.join(", ")));
        }
        if !matches!(d.identity, Identity::Confirmed(_)) {
            return Err("The keyboard's identity is not verified, so nothing is sent to it.".into());
        }
        if writing && !self.settings().hardware_output.get("aula-f75").copied().unwrap_or(false) {
            return Err("Hardware output is off. Turn it on in the lighting page to send settings to the keyboard.".into());
        }
        Ok(())
    }

    fn handle(&self, d: &DeviceInfo) -> Result<Handle, String> {
        let h = self.handles.lock().map_err(|_| "handle lock")?.entry(d.id.clone()).or_default().clone();
        {
            let mut g = h.lock().map_err(|_| "device lock")?;
            if g.is_none() {
                let cols: Vec<_> = ps_hid::snapshot().map_err(|e| e.to_string())?.into_iter().filter(|c| c.physical_id == d.id).collect();
                *g = Some(aula_f75::open_wired(&cols).map_err(|e| format!("Could not open the keyboard: {e}"))?);
            }
        }
        Ok(h)
    }

    /// Runs `f` on the open device; drops the handle on error so the next call reopens it.
    fn with_device<T>(&self, d: &DeviceInfo, writing: bool, f: impl FnOnce(&mut F75<FeatureChannel>) -> ps_core::Result<T>) -> Result<T, String> {
        self.check_access(d, writing)?;
        let h = self.handle(d)?;
        let mut g = h.lock().map_err(|_| "device lock")?;
        let dev = g.as_mut().ok_or("device closed")?;
        if writing && dev.backup_dir().is_none() {
            let dir = dev.backup(&self.backup_root).map_err(|e| format!("Backup failed, nothing was written: {e}"))?;
            log::info!("F75 backup written to {}", dir.display());
        }
        let r = f(dev);
        if r.is_err() {
            *g = None;
        }
        r.map_err(|e| e.to_string())
    }

    /// Reads what the keyboard currently stores (read-only).
    pub fn read(&self, device: &str) -> Result<HardwareLighting, String> {
        let d = self.device(device)?;
        self.with_device(&d, false, |dev| {
            let led = dev.read_led()?;
            let pal = dev.read_palette()?;
            let pk = dev.read_per_key()?;
            Ok(HardwareLighting::from_tables(&led, &pal, &pk))
        })
    }

    /// Saves hardware lighting to the keyboard, in the order the official app uses
    /// (lighting block, then palette or per-key table). Refused while live output is on.
    pub fn apply(self: &Arc<Self>, device: &str, lighting: HardwareLighting) -> Result<String, String> {
        lighting.validate()?;
        if self.live_on.lock().map(|l| l.contains(device)).unwrap_or(false) {
            return Err("Turn off live Studio output before saving to the keyboard.".into());
        }
        let d = self.device(device)?;
        self.with_device(&d, true, |dev| {
            match &lighting {
                HardwareLighting::Off => {
                    dev.update_led(|b| b.set_effect(p::EFFECT_OFF))?;
                }
                HardwareLighting::Effect { effect, brightness, speed, colour, palette } => {
                    let id = *effect;
                    dev.update_led(|b| {
                        b.set_effect(id);
                        b.set_brightness(id, *brightness);
                        b.set_speed(id, *speed);
                        b.set_colour(id, *colour);
                    })?;
                    let mut pal = dev.read_palette()?;
                    let before = pal.clone();
                    for (slot, c) in palette.iter().enumerate() {
                        pal.set(id, slot, *c);
                    }
                    if pal != before {
                        dev.write_palette(&pal)?;
                    }
                }
                HardwareLighting::PerKey { colors } => {
                    dev.update_led(|b| b.set_effect(p::EFFECT_SELF_DEFINE))?;
                    dev.write_per_key(&HardwareLighting::per_key_table(colors))?;
                }
            }
            Ok(match dev.backup_dir() {
                Some(b) => format!("Saved to the keyboard. Backup of the previous settings: {}", b.display()),
                None => "Saved to the keyboard.".to_string(),
            })
        })
    }

    // ---- preview and live output ------------------------------------------------------------

    fn session(self: &Arc<Self>, device: &str) -> Sender<Msg> {
        let mut s = self.sessions.lock().expect("sessions lock");
        if let Some(sess) = s.get(device) {
            return sess.tx.clone();
        }
        let (tx, rx) = channel();
        let me = self.clone();
        let id = device.to_string();
        std::thread::Builder::new().name(format!("render-{id}")).spawn(move || me.render_loop(id, rx)).expect("spawn render thread");
        s.insert(device.to_string(), Session { tx: tx.clone() });
        tx
    }

    pub fn preview(self: &Arc<Self>, device: &str, source: Source) -> Result<(), String> {
        let d = self.device(device)?;
        if d.layout.is_none() {
            return Err("This device has no layout to preview.".into());
        }
        let tx = self.session(device);
        tx.send(Msg::Source(source)).map_err(|e| e.to_string())?;
        tx.send(Msg::Preview(true)).map_err(|e| e.to_string())
    }

    /// Updates the scene live output sends, without changing what the preview shows.
    pub fn live_scene(self: &Arc<Self>, device: &str, scene: Scene) -> Result<(), String> {
        self.session(device).send(Msg::LiveScene(scene)).map_err(|e| e.to_string())
    }

    pub fn preview_stop(&self, device: &str) {
        if let Some(s) = self.sessions.lock().expect("sessions lock").get(device) {
            let _ = s.tx.send(Msg::Preview(false));
        }
    }

    pub fn key(&self, device: &str, slot: u16) {
        if let Some(s) = self.sessions.lock().expect("sessions lock").get(device) {
            let _ = s.tx.send(Msg::Key(slot));
        }
    }

    /// Key presses from the physical keyboard (raw input), for reactive layers.
    pub fn key_from_hardware(&self, slot: u16) {
        for s in self.sessions.lock().expect("sessions lock").values() {
            let _ = s.tx.send(Msg::Key(slot));
        }
    }

    pub fn set_live(self: &Arc<Self>, device: &str, on: bool) -> Result<(), String> {
        if on {
            let d = self.device(device)?;
            self.check_access(&d, true)?;
        } else if !self.sessions.lock().expect("sessions lock").contains_key(device) {
            return Ok(());
        }
        self.session(device).send(Msg::Live(on)).map_err(|e| e.to_string())
    }

    pub fn stop_all(&self) {
        let sessions: Vec<_> = self.sessions.lock().expect("sessions lock").drain().collect();
        for (_, s) in sessions {
            let _ = s.tx.send(Msg::Stop);
        }
        // Give output threads time to restore the keyboard's effect.
        std::thread::sleep(Duration::from_millis(600));
    }

    fn render_loop(self: Arc<Self>, device: String, rx: Receiver<Msg>) {
        let Ok(d) = self.device(&device) else { return };
        let Some(layout) = d.layout.clone() else { return };
        let mut engine = Engine::new(&layout);
        let start = Instant::now();
        let mut source: Option<Source> = None;
        let mut live_scene: Option<Scene> = None;
        let mut preview = false;
        let mut live: Option<LiveOutput> = None;
        let frame_time = Duration::from_millis(33);
        loop {
            let tick = Instant::now();
            let t = start.elapsed().as_secs_f32();
            loop {
                match rx.try_recv() {
                    Ok(Msg::Source(s)) => {
                        if let Source::Studio { scene } = &s {
                            live_scene = Some(scene.clone());
                        }
                        source = Some(s);
                    }
                    Ok(Msg::LiveScene(s)) => live_scene = Some(s),
                    Ok(Msg::Key(slot)) => engine.hit(slot, t),
                    Ok(Msg::Preview(on)) => preview = on,
                    Ok(Msg::Live(true)) if live.is_none() => match LiveOutput::start(self.clone(), &d) {
                        Ok(l) => {
                            live = Some(l);
                            self.live_on.lock().expect("live lock").insert(device.clone());
                            self.status(&device, true, "Live output on: Studio frames are sent to the keyboard.");
                        }
                        Err(e) => self.status(&device, false, &e),
                    },
                    Ok(Msg::Live(false)) => {
                        if let Some(l) = live.take() {
                            l.stop();
                            self.live_on.lock().expect("live lock").remove(&device);
                            self.status(&device, false, "Live output off. The keyboard's own effect is restored.");
                        }
                    }
                    Ok(Msg::Live(true)) => {}
                    Ok(Msg::Stop) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        if let Some(l) = live.take() {
                            l.stop();
                            self.live_on.lock().expect("live lock").remove(&device);
                        }
                        return;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                }
            }
            if let Some(l) = &live
                && let Some(e) = l.error() {
                    live = None;
                    self.live_on.lock().expect("live lock").remove(&device);
                    self.status(&device, false, &format!("Live output stopped: {e}"));
                }
            if let (Some(l), Some(scene)) = (&live, &live_scene) {
                l.push(engine.render(scene, t));
            }
            if preview {
                let (scene, approximate, studio) = match &source {
                    Some(Source::Studio { scene }) => (scene.clone(), false, true),
                    Some(Source::Hardware { lighting }) => {
                        let (s, a) = lighting.preview();
                        (s, a, false)
                    }
                    None => (Scene::default(), false, false),
                };
                let colors = engine.render(&scene, t);
                let live = studio && live.is_some();
                let _ = self.app.emit("rgb-frame", FramePayload { device: device.clone(), colors, approximate, live });
            }
            let spent = tick.elapsed();
            if spent < frame_time {
                std::thread::sleep(frame_time - spent);
            }
        }
    }

    fn status(&self, device: &str, on: bool, message: &str) {
        let _ = self.app.emit("live-status", LiveStatus { device: device.to_string(), on, message: message.to_string() });
    }

    // ---- profiles ---------------------------------------------------------------------------

    pub fn store(&self) -> &ProfileStore {
        &self.store
    }

    pub fn profiles(&self, adapter: &str) -> Result<(Vec<LightingProfile>, Option<String>), String> {
        let list = self.store.list(adapter).map_err(|e| e.to_string())?;
        let active = self.store.active(adapter).map_err(|e| e.to_string())?;
        Ok((list, active))
    }
}

/// Sends the latest frame to the keyboard on its own thread.
struct LiveOutput {
    latest: Arc<Mutex<Option<Vec<Rgb>>>>,
    stop: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl LiveOutput {
    fn start(svc: Arc<Lighting>, d: &DeviceInfo) -> Result<Self, String> {
        // Per-key mode once, after the backup; the previous effect is restored on stop.
        let saved: LedBlock = svc.with_device(d, true, |dev| dev.enter_live_mode())?;
        let handle = svc.handle(d)?;
        let latest: Arc<Mutex<Option<Vec<Rgb>>>> = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));
        let error: Arc<Mutex<Option<String>>> = Arc::default();
        let (l2, s2, e2) = (latest.clone(), stop.clone(), error.clone());
        let thread = std::thread::Builder::new()
            .name("live-output".into())
            .spawn(move || {
                while !s2.load(Ordering::Relaxed) {
                    let frame = l2.lock().ok().and_then(|mut f| f.take());
                    let Some(frame) = frame else {
                        std::thread::sleep(Duration::from_millis(5));
                        continue;
                    };
                    let r = handle.lock().map_err(|_| "device lock".to_string()).and_then(|mut g| match g.as_mut() {
                        Some(dev) => dev.stream(&frame).map_err(|e| e.to_string()),
                        None => Err("device closed".into()),
                    });
                    if let Err(e) = r {
                        if let Ok(mut g) = handle.lock() {
                            *g = None;
                        }
                        *e2.lock().expect("error lock") = Some(e);
                        return;
                    }
                }
                let r = handle.lock().ok().and_then(|mut g| g.as_mut().map(|dev| dev.leave_live_mode(&saved)));
                if let Some(Err(e)) = r {
                    log::warn!("could not restore the keyboard's effect after live output: {e}");
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { latest, stop, error, thread: Some(thread) })
    }

    fn push(&self, frame: Vec<Rgb>) {
        if let Ok(mut f) = self.latest.lock() {
            *f = Some(frame);
        }
    }

    fn error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|e| e.clone())
    }

    fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
