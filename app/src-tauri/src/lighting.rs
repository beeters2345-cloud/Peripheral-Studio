//! Lighting service: live previews, automatic device output, profiles.
//!
//! Every lighting change in the UI is a new [`Target`] for a device. There is no Save button:
//!
//! * The device's controller thread renders the target at 30 fps for the in-app preview
//!   (`rgb-frame` events), so the preview never waits for the hardware.
//! * When device output is allowed, an output thread makes the keyboard match the target:
//!   - **Native** targets (the F75's own firmware effects, its stored per-key table, off) are
//!     written with read-modify-write after a short debounce, and only the tables that differ are
//!     written. These are the official app's own commands; they are stored by the keyboard.
//!   - **Scene** targets (Chroma Studio layers, software effects) are streamed as volatile live
//!     frames at the official app's cadence. Nothing is written to the keyboard's memory except
//!     the one mode switch into per-key mode when streaming starts.
//! * A failed operation never blanks the keyboard: the keyboard keeps whatever it last showed,
//!   the error is reported, and the controller retries after a pause.
//!
//! Every path that sends to a device checks: output allowed for that adapter, identity
//! confirmed, cable connection, no vendor app sharing the channel.
//!
//! Devices without firmware effects (Razer Naga Pro, ASUS TUF A14 keyboard) only take streamed
//! scenes, through [`Lighting::soft_output_loop`]: the mouse gets volatile 3-zone frames at
//! Synapse's cadence; the ASUS backlight gets one of its four levels, written only when the level
//! changes and at most four times a second.
//!
//! Colour pipeline: effect → compositing → master brightness → **device calibration** →
//! **adaptive hardware compensation** (per-zone brightness limits, ps_rgb::adaptive) → hardware
//! encoding. Calibration (ps_rgb::calibration) is applied to every streamed frame and to
//! the colours of native targets the firmware takes as plain RGB (per-key table, single-colour
//! palette entries). It never changes the in-app preview, which shows the intended colours.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aula_f75::lighting::HardwareLighting;
use aula_f75::protocol::{self as p, LedBlock};
use ps_core::{DeviceInfo, Identity, LightingModel, Rgb};
use ps_profiles::{CalibrationState, LightingProfile, LightingSource, ProfileStore, SwitchOff};
use ps_rgb::adaptive::{AdaptiveProfile, AdaptiveState, Compensator, SidePanelProfile};
use ps_rgb::{AmbientParams, Calibration, Corrector, Engine, Scene};
use serde::{Deserialize, Serialize};

use crate::ambient::CaptureHub;
use crate::host::{AnyF75, Event, Host};

pub type SharedDevices = Arc<Mutex<Vec<DeviceInfo>>>;
type Handle = Arc<Mutex<Option<AnyF75>>>;

/// Wait after the last change before a native (stored) write, so a slider drag becomes one write.
const NATIVE_DEBOUNCE: Duration = Duration::from_millis(350);
/// Pause before retrying after a failed device operation.
const RETRY_AFTER: Duration = if cfg!(test) { Duration::from_millis(300) } else { Duration::from_secs(3) };
const FRAME_TIME: Duration = Duration::from_millis(33);

/// What a device should show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Target {
    /// Rendered by the keyboard's firmware (stored in the keyboard).
    Native { lighting: HardwareLighting },
    /// Rendered by Peripheral Studio and streamed while it runs.
    Scene { scene: Scene },
}

/// Profile-level options that decide whether the lighting is on at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Power {
    pub lights_on: bool,
    pub switch_off: SwitchOff,
}

impl Default for Power {
    fn default() -> Self {
        Self { lights_on: true, switch_off: SwitchOff::default() }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FramePayload {
    pub device: String,
    pub colors: Vec<Rgb>,
    /// The preview approximates a firmware effect (the keyboard draws it itself).
    pub approximate: bool,
}

/// Where the keyboard stands relative to the target, for the status line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncState {
    /// Device output is off or not possible; only the preview changes.
    PreviewOnly,
    /// A change is waiting for its debounce or being written.
    Pending,
    /// The keyboard shows the target (stored effect).
    Synced,
    /// Frames are being streamed.
    Streaming,
    /// The last operation failed; the keyboard keeps its previous lighting.
    Error,
}

/// What a device's output did last (for the diagnostics panel).
#[derive(Debug, Clone, Default)]
struct Health {
    last_ok: Option<Instant>,
    ok_message: Option<String>,
    last_error: Option<(Instant, String)>,
    /// Commands the device itself acknowledged (Naga: status OK reply; ASUS: level read back).
    confirmed: u64,
}

/// One step of the activation chain, as the diagnostics panel shows it.
#[derive(Debug, Clone, Serialize)]
pub struct DiagStep {
    pub id: &'static str,
    pub label: &'static str,
    /// `ok`, `wait` (needs something first), `action` (needs the owner), `fail`.
    pub state: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnostics {
    pub device: String,
    pub steps: Vec<DiagStep>,
    pub notices: Vec<String>,
    pub confirmed: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutputStatus {
    pub device: String,
    pub state: SyncState,
    pub message: String,
    /// Folder of the backup taken before the first write of this connection.
    pub backup: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Adapters allowed to receive writes and live frames.
    #[serde(default)]
    pub hardware_output: HashMap<String, bool>,
    /// Adapters whose first hardware contact (read-only identity check, then output when sync is
    /// on) the owner has permitted. Stage 4 devices stay untouched until listed here.
    #[serde(default)]
    pub permitted: Vec<String>,
    /// Side plate fitted to the Razer Naga Pro (only the 12-button plate is lit).
    #[serde(default)]
    pub naga_side_plate: razer_naga_pro::SidePlate,
    /// Caps Lock indicator drawn over streamed lighting on the F75.
    #[serde(default)]
    pub caps_indicator: CapsIndicator,
    /// Models the owner picked for devices whose USB ids several products share
    /// (`VVVV:PPPP` → device-database id).
    #[serde(default)]
    pub chosen_models: std::collections::BTreeMap<String, String>,
    /// Models the owner has several units of, on different connections (device-database ids).
    #[serde(default)]
    pub separate_models: std::collections::BTreeSet<String>,
    /// Regional arrangement per keyboard model (`ISO`, `JIS`…), where the owner chose one.
    #[serde(default)]
    pub keyboard_arrangements: std::collections::BTreeMap<String, String>,
    /// Brightness limit (percent) of a model on one connection: model → connection → limit.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub connection_brightness: std::collections::BTreeMap<String, std::collections::BTreeMap<String, u8>>,
}

/// Sensitivity, polling and battery of a database-driven mouse (read from the device).
#[derive(Debug, Clone, Serialize)]
pub struct Performance {
    pub dpi: Option<(u16, u16)>,
    pub max_dpi: u32,
    pub polling: Option<u32>,
    pub rates: Vec<u32>,
    pub battery: Option<u8>,
    pub charging: Option<bool>,
    /// What could not be read, in plain words.
    pub errors: Vec<String>,
}

/// The F75's Caps Lock key lights up in its firmware effects. While Peripheral Studio streams live
/// frames (Chroma Studio, Ambient Awareness) the keyboard shows only those frames, so the app draws
/// the indicator itself: the Caps Lock key's own LED (slot from the official app's key map) shows
/// `color` at `brightness` while Windows reports Caps Lock on. Firmware effects are left to the
/// firmware. No extra command is sent: the indicator is part of the frames already streaming.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CapsIndicator {
    pub enabled: bool,
    pub color: Rgb,
    /// 0..1.
    pub brightness: f32,
}

impl Default for CapsIndicator {
    fn default() -> Self {
        Self { enabled: true, color: Rgb::WHITE, brightness: 1.0 }
    }
}

impl CapsIndicator {
    /// The colour to draw, or `None` when nothing is drawn.
    fn shown(&self, caps_on: bool) -> Option<Rgb> {
        if !self.enabled || !caps_on {
            return None;
        }
        let k = if self.brightness.is_finite() { self.brightness.clamp(0.05, 1.0) } else { 1.0 };
        let s = |v: u8| (f32::from(v) * k).round() as u8;
        Some(Rgb::new(s(self.color.r), s(self.color.g), s(self.color.b)))
    }
}

/// Which colour stages the device gets (comparison in the calibration tools; never stored).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CompareMode {
    /// The effect's colours as rendered, without calibration or compensation.
    Original,
    /// Existing colour calibration only.
    Calibrated,
    /// Calibration and adaptive hardware compensation (the normal pipeline).
    #[default]
    Adaptive,
}

/// A test colour on some slots, on top of whatever the device shows (adaptive calibration wizard
/// and zone identification). Streamed only; nothing is stored in the device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneTest {
    pub slots: Vec<u16>,
    pub color: Rgb,
    /// Colour for every other slot (zone identification turns them off); `None` = the other
    /// zones keep their lighting.
    #[serde(default)]
    pub others: Option<Rgb>,
}

/// A colour before and after each stage, for the calibration tools.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Evaluated {
    pub calibrated: Rgb,
    pub compensated: Rgb,
}

/// Adapters that get lighting output and calibration.
pub const LIGHTING_ADAPTERS: &[&str] = &["aula-f75", razer_naga_pro::ADAPTER, asus_tuf_a14::ADAPTER];
/// Adapters whose hardware contact needs the owner's explicit permission first.
pub const PERMISSION_ADAPTERS: &[&str] = &[razer_naga_pro::ADAPTER, asus_tuf_a14::ADAPTER];

/// Whether this adapter (or device-database model) gets lighting output and calibration.
pub fn is_lighting_adapter(a: &str) -> bool {
    LIGHTING_ADAPTERS.contains(&a) || ps_devices::get(a).is_some_and(|d| razer_chroma::lighting_model(d).is_some()) || is_frame_model(a)
}

/// Devices driven by software frames through the AULA live, AULA SONiX or Bloody drivers.
pub fn is_frame_model(a: &str) -> bool {
    aula_f75::is_live_model(a) || aula_sonix::is_model(a) || bloody::is_model(a) || ps_drivers::is_direct(a) || ps_drivers::lamparray::is_adapter(a) || ps_drivers::laptop::is_adapter(a)
}

/// Whether the first hardware contact with this adapter (or model) needs the owner's permission.
/// Every database model Peripheral Studio can control does.
pub fn needs_permission(a: &str) -> bool {
    PERMISSION_ADAPTERS.contains(&a) || (razer_chroma::is_model(a) && ps_devices::get(a).is_some_and(|d| d.offered())) || is_frame_model(a) || ps_drivers::receivers::is_permission(a)
}

enum Msg {
    Target(Target),
    Power(Power),
    Key(u16),
    Preview(bool),
    /// Freeze animation time (preview and keyboard together); the last frame keeps streaming.
    Pause(bool),
    /// Preview this scene instead of the target (Chroma Studio while the profile uses a Quick
    /// Effect). The device keeps following the target.
    PreviewScene(Option<Scene>),
    /// The stored calibration changed (`None` = no calibration applied).
    Calibration(Option<Calibration>),
    /// The calibration wizard's working calibration, used instead of the stored one until
    /// cleared (`None`). Never stored.
    CalibrationPreview(Option<Calibration>),
    /// The stored adaptive compensation changed (`None` = none applied).
    Adaptive(Option<SidePanelProfile>),
    /// The adaptive wizard's working profile, used instead of the stored one until cleared.
    AdaptivePreview(Option<SidePanelProfile>),
    /// Which colour stages the device gets.
    Compare(CompareMode),
    /// A test colour on some slots (`None` = back to the lighting).
    ZoneTest(Option<ZoneTest>),
    /// A test pattern shown instead of the target, regardless of the power settings
    /// (calibration wizard). Streamed, so nothing is written to the keyboard's memory.
    Override(Option<Scene>),
    /// Re-check whether output is allowed (settings, conflicts, connection changed).
    Recheck,
    Stop,
}

struct Session {
    tx: Sender<Msg>,
    out: Arc<Output>,
    adapter: String,
    layout: Option<ps_core::Layout>,
    thread: std::thread::JoinHandle<()>,
}

/// Longest wait for a device to be given back when lighting stops. Giving the F75 its own effect
/// back takes about 0.6 s; a device that no longer answers must not hold up closing the app.
const STOP_LIMIT: Duration = Duration::from_millis(2500);

/// An open device without firmware effects.
enum Soft {
    /// Anything that shows streamed frames (see `ps-drivers`).
    Frame(Box<dyn ps_drivers::LightingDriver>),
    Asus(asus_tuf_a14::Backlight<Box<dyn asus_tuf_a14::acpi::Acpi>>),
}

fn is_streamed(h: &Option<Soft>) -> bool {
    matches!(h, Some(Soft::Frame(_)))
}

/// The computer's local time, for keyboards with a clock (the F75 Max shows it on its screen).
fn local_clock() -> aula_sonix::protocol::Clock {
    #[cfg(windows)]
    {
        // SAFETY: GetLocalTime only writes the SYSTEMTIME it is given.
        let t = unsafe {
            let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
            windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
            t
        };
        aula_sonix::protocol::Clock {
            year: t.wYear,
            month: t.wMonth as u8,
            day: t.wDay as u8,
            hour: t.wHour as u8,
            minute: t.wMinute as u8,
            second: t.wSecond as u8,
            weekday: t.wDayOfWeek as u8,
        }
    }
    #[cfg(not(windows))]
    {
        // UTC from the system clock (no time-zone database here): days since 1970-01-01.
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let days = (secs / 86_400) as i64;
        let (z, rem) = (days + 719_468, secs % 86_400);
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as u16;
        aula_sonix::protocol::Clock {
            year,
            month,
            day,
            hour: (rem / 3600) as u8,
            minute: (rem / 60 % 60) as u8,
            second: (rem % 60) as u8,
            weekday: ((days + 4).rem_euclid(7)) as u8,
        }
    }
}

pub struct Lighting {
    host: Host,
    devices: SharedDevices,
    store: ProfileStore,
    settings_path: PathBuf,
    settings: Mutex<Settings>,
    handles: Mutex<HashMap<String, Handle>>,
    sessions: Mutex<HashMap<String, Session>>,
    /// Sessions that were told to stop and may still be giving their device back. A new session of
    /// the same device waits for them, so two never talk to one device.
    ending: Mutex<HashMap<String, std::thread::JoinHandle<()>>>,
    statuses: Mutex<HashMap<String, OutputStatus>>,
    /// What each device's output did last: confirmed writes and failures (diagnostics).
    health: Mutex<HashMap<String, Health>>,
    backup_root: PathBuf,
    /// Calibration presets per device model (adapter id), loaded on first use. Calibrating one
    /// device never changes another.
    calibration: Mutex<HashMap<String, CalibrationState>>,
    /// Adaptive hardware compensation per device model, loaded on first use.
    adaptive: Mutex<HashMap<String, AdaptiveState>>,
    hub: Arc<CaptureHub>,
    /// Loudness of the computer's audio output for Audio Meter layers (runs only while one is shown).
    audio: Arc<ps_capture::audio::AudioMeter>,
    /// Shared animation clock for desk scenes (unified Chroma Studio), so devices stay in step.
    epoch: Instant,
}

/// Reads the settings file. A damaged one is set aside, never overwritten: the owner's choices
/// in it can still be recovered, and every device stays off until allowed again.
fn read_settings(path: &std::path::Path) -> Settings {
    let Ok(bytes) = std::fs::read(path) else { return Settings::default() };
    match serde_json::from_slice(&bytes) {
        Ok(s) => s,
        Err(e) => {
            let kept = path.with_extension("damaged.json");
            let saved = std::fs::copy(path, &kept).is_ok();
            log::warn!("settings.json could not be read ({e}); starting with the defaults{}", if saved { ", the old file is kept as settings.damaged.json" } else { "" });
            Settings::default()
        }
    }
}

impl Lighting {
    pub fn new(host: Host, devices: SharedDevices, hub: Arc<CaptureHub>) -> Arc<Self> {
        let settings_path = host.root.join("settings.json");
        let settings = read_settings(&settings_path);
        let store = ProfileStore::new(&host.profiles);
        ps_discovery::set_permitted(settings.permitted.clone());
        ps_discovery::set_chosen(settings.chosen_models.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
        ps_discovery::set_separate(settings.separate_models.iter().cloned().collect());
        ps_discovery::set_arrangements(settings.keyboard_arrangements.clone());
        let backup_root = host.root.join("backups");
        Arc::new(Self {
            host,
            devices,
            store,
            settings_path,
            settings: Mutex::new(settings),
            handles: Mutex::new(HashMap::new()),
            sessions: Mutex::new(HashMap::new()),
            ending: Mutex::new(HashMap::new()),
            statuses: Mutex::new(HashMap::new()),
            health: Mutex::new(HashMap::new()),
            backup_root,
            calibration: Mutex::new(HashMap::new()),
            adaptive: Mutex::new(HashMap::new()),
            hub,
            audio: Arc::new(ps_capture::audio::AudioMeter::default()),
            epoch: Instant::now(),
        })
    }

    // ---- calibration ------------------------------------------------------------------------

    pub fn calibration_state(&self, adapter: &str) -> Result<CalibrationState, String> {
        if !is_lighting_adapter(adapter) {
            return Err("Calibration is not available for this device.".into());
        }
        let mut m = self.calibration.lock().map_err(|_| "calibration lock")?;
        if !m.contains_key(adapter) {
            let st = self.store.calibration(adapter).unwrap_or_else(|e| {
                log::warn!("calibration presets for {adapter} could not be read ({e}); starting without calibration");
                CalibrationState::default()
            });
            m.insert(adapter.to_string(), st);
        }
        Ok(m[adapter].clone())
    }

    /// Stores the presets and applies the active one to every connected keyboard of the model.
    pub fn save_calibration(&self, adapter: &str, state: CalibrationState) -> Result<CalibrationState, String> {
        if !is_lighting_adapter(adapter) {
            return Err("Calibration is not available for this device.".into());
        }
        let saved = self.store.save_calibration(adapter, state).map_err(|e| e.to_string())?;
        let applied = saved.applied();
        if let Ok(mut c) = self.calibration.lock() {
            c.insert(adapter.to_string(), saved.clone());
        }
        // Only devices of this model: calibrating the mouse never changes the keyboards.
        if let Ok(s) = self.sessions.lock() {
            for sess in s.values().filter(|x| x.adapter == adapter) {
                let _ = sess.tx.send(Msg::Calibration(applied));
            }
        }
        Ok(saved)
    }

    fn applied_calibration(&self, adapter: &str) -> Option<Calibration> {
        self.calibration_state(adapter).ok().and_then(|c| c.applied())
    }

    pub fn preview_calibration(self: &Arc<Self>, device: &str, cal: Option<Calibration>) -> Result<(), String> {
        self.session(device)?.send(Msg::CalibrationPreview(cal)).map_err(|e| e.to_string())
    }

    pub fn set_override(self: &Arc<Self>, device: &str, scene: Option<Scene>) -> Result<(), String> {
        self.session(device)?.send(Msg::Override(scene)).map_err(|e| e.to_string())
    }

    // ---- adaptive hardware compensation -----------------------------------------------------

    pub fn adaptive_state(&self, adapter: &str) -> Result<AdaptiveState, String> {
        if !is_lighting_adapter(adapter) {
            return Err("Adaptive calibration is not available for this device.".into());
        }
        let mut m = self.adaptive.lock().map_err(|_| "adaptive lock")?;
        if !m.contains_key(adapter) {
            let st = self.store.adaptive(adapter).map_err(|e| {
                log::warn!("adaptive calibration for {adapter} could not be read: {e}");
                "Your adaptive calibration file could not be read. It was left untouched; nothing is applied until it is fixed or replaced.".to_string()
            })?;
            m.insert(adapter.to_string(), st);
        }
        Ok(m[adapter].clone())
    }

    /// Stores the profiles and applies the active one to every connected device of the model.
    pub fn save_adaptive(&self, adapter: &str, state: AdaptiveState) -> Result<AdaptiveState, String> {
        if !is_lighting_adapter(adapter) {
            return Err("Adaptive calibration is not available for this device.".into());
        }
        let saved = self.store.save_adaptive(adapter, state).map_err(|e| e.to_string())?;
        let applied = saved.applied();
        if let Ok(mut c) = self.adaptive.lock() {
            c.insert(adapter.to_string(), saved.clone());
        }
        if let Ok(s) = self.sessions.lock() {
            for sess in s.values().filter(|x| x.adapter == adapter) {
                let _ = sess.tx.send(Msg::Adaptive(applied.clone()));
            }
        }
        Ok(saved)
    }

    fn applied_adaptive(&self, adapter: &str) -> Option<SidePanelProfile> {
        self.adaptive_state(adapter).ok().and_then(|s| s.applied())
    }

    pub fn preview_adaptive(self: &Arc<Self>, device: &str, profile: Option<SidePanelProfile>) -> Result<(), String> {
        self.session(device)?.send(Msg::AdaptivePreview(profile)).map_err(|e| e.to_string())
    }

    pub fn set_compare(self: &Arc<Self>, device: &str, mode: CompareMode) -> Result<(), String> {
        self.session(device)?.send(Msg::Compare(mode)).map_err(|e| e.to_string())
    }

    pub fn zone_test(self: &Arc<Self>, device: &str, test: Option<ZoneTest>) -> Result<(), String> {
        self.session(device)?.send(Msg::ZoneTest(test)).map_err(|e| e.to_string())
    }

    /// Live numbers of screen-controlled brightness on a single-zone white keyboard.
    pub fn mono_status(&self, device: &str) -> Option<MonoStatus> {
        self.sessions.lock().ok()?.get(device)?.out.mono.lock().ok()?.as_ref().copied()
    }

    /// The last frame handed to the device's output (after every colour stage), if any.
    pub fn last_sent(&self, device: &str) -> Option<Vec<Rgb>> {
        self.sessions.lock().ok()?.get(device)?.out.latest()
    }

    /// What the stored calibration and the given adaptive profile do to some colours.
    pub fn evaluate(&self, adapter: &str, profile: Option<AdaptiveProfile>, colors: &[Rgb]) -> Vec<Evaluated> {
        let cal = self.applied_calibration(adapter).unwrap_or_default().compile();
        let k = profile.map(|p| p.compile()).unwrap_or_default();
        colors
            .iter()
            .map(|c| {
                let calibrated = cal.apply_rgb(*c);
                Evaluated { calibrated, compensated: k.apply_rgb(calibrated) }
            })
            .collect()
    }

    pub fn set_caps_indicator(&self, caps: CapsIndicator) -> Result<Settings, String> {
        self.update_settings(|s| s.caps_indicator = caps)
    }

    /// The latest analysed frame of a layer's display (starts its sampler if needed).
    pub fn screen_frame(&self, p: &AmbientParams) -> Option<Arc<ps_rgb::ScreenFrame>> {
        self.hub.frame(p)
    }

    pub fn ambient_status(&self) -> Vec<crate::ambient::AmbientStatus> {
        self.hub.status()
    }

    // ---- settings ---------------------------------------------------------------------------

    pub fn settings(&self) -> Settings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn set_hardware_output(&self, adapter: &str, on: bool) -> Result<Settings, String> {
        let s = {
            let mut s = self.settings.lock().map_err(|_| "settings lock")?;
            s.hardware_output.insert(adapter.to_string(), on);
            // Switching Sync on is the owner's explicit consent for this device: it also grants
            // the hardware permission, so one switch activates it (Settings shows the same switch).
            if on && needs_permission(adapter) && !s.permitted.iter().any(|a| a == adapter) {
                s.permitted.push(adapter.to_string());
            }
            ps_discovery::set_permitted(s.permitted.clone());
            self.write_settings(&s)?;
            s.clone()
        };
        self.recheck_all();
        Ok(s)
    }

    /// Records the owner's permission for the first hardware contact with a Stage 4 device (or
    /// withdraws it). Discovery then runs the read-only identity check; output still needs sync.
    pub fn set_permitted(&self, adapter: &str, on: bool) -> Result<Settings, String> {
        if !needs_permission(adapter) {
            return Err("This device needs no separate permission.".into());
        }
        let s = self.update_settings(|s| {
            s.permitted.retain(|a| a != adapter);
            if on {
                s.permitted.push(adapter.to_string());
            }
            // One switch: allowing a device also syncs it; withdrawing stops all output.
            s.hardware_output.insert(adapter.to_string(), on);
        })?;
        ps_discovery::set_permitted(s.permitted.clone());
        self.recheck_all();
        Ok(s)
    }

    /// Records which model a device with shared USB ids is (`None` forgets the choice).
    pub fn set_model(&self, vid: u16, pid: u16, definition: Option<String>) -> Result<Settings, String> {
        let key = format!("{vid:04X}:{pid:04X}");
        if let Some(d) = &definition {
            let def = ps_devices::get(d).ok_or("Unknown model.")?;
            if def.matches(vid, pid).is_none() {
                return Err("That model does not use these USB ids.".into());
            }
        }
        let s = self.update_settings(|s| match definition {
            Some(d) => {
                s.chosen_models.insert(key, d);
            }
            None => {
                s.chosen_models.remove(&key);
            }
        })?;
        ps_discovery::set_chosen(s.chosen_models.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
        self.recheck_all();
        Ok(s)
    }

    /// Measurement builds: what the pretend screen shows.
    #[cfg(feature = "simulation")]
    pub fn feed_screen(&self, f: ps_rgb::ScreenFrame) {
        self.hub.feed(None, f);
    }

    /// Which regional arrangement a keyboard model has (`None` = as the database draws it).
    pub fn set_arrangement(&self, definition: &str, variant: Option<String>) -> Result<Settings, String> {
        let def = ps_devices::get(definition).ok_or("Unknown model.")?;
        if variant.as_ref().is_some_and(|v| !ps_devices::regional::options(def).contains(v)) {
            return Err("This keyboard is not known in that arrangement.".into());
        }
        let s = self.update_settings(|s| match variant {
            Some(v) => drop(s.keyboard_arrangements.insert(definition.to_string(), v)),
            None => drop(s.keyboard_arrangements.remove(definition)),
        })?;
        ps_discovery::set_arrangements(s.keyboard_arrangements.clone());
        Ok(s)
    }

    /// Records whether the owner has several units of a model on different connections
    /// ([`ps_core::DeviceInfo::twin`]).
    pub fn set_separate(&self, definition: &str, on: bool) -> Result<Settings, String> {
        ps_devices::get(definition).ok_or("Unknown model.")?;
        let s = self.update_settings(|s| {
            if on {
                s.separate_models.insert(definition.to_string());
            } else {
                s.separate_models.remove(definition);
            }
        })?;
        ps_discovery::set_separate(s.separate_models.iter().cloned().collect());
        Ok(s)
    }

    // ---- performance (database Razer mice) -------------------------------------------------

    fn razer_open(&self, device: &str) -> Result<(razer_chroma::Razer<ps_hid::FeatureChannel>, &'static ps_devices::Definition), String> {
        let d = self.device(device)?;
        let a = d.adapter.clone().unwrap_or_default();
        if !razer_chroma::is_model(&a) {
            return Err("Sensitivity and polling are not available for this device.".into());
        }
        // Reads and explicit setting changes need permission and a confirmed identity, not Sync.
        self.check_access(&d, false)?;
        let def = ps_devices::get(&a).ok_or("unknown model")?;
        let cols: Vec<_> = ps_hid::snapshot().map_err(|e| e.to_string())?.into_iter().filter(|c| c.physical_id == d.id).collect();
        let (r, _) = razer_chroma::open_verified(def, d.connection, &cols).map_err(|e| e.to_string())?;
        Ok((r, def))
    }

    /// Reads DPI, polling rate and battery. Read-only.
    pub fn performance(&self, device: &str) -> Result<Performance, String> {
        let (mut r, def) = self.razer_open(device)?;
        let p = def.razer().expect("razer model").clone();
        let bus = ps_hid::bus(device);
        let _bus = bus.lock();
        let mut errors = Vec::new();
        let dpi = if p.max_dpi > 0 { r.dpi().map_err(|e| errors.push(format!("DPI: {e}"))).ok() } else { None };
        let polling = if p.polling.is_empty() { None } else { r.polling().map_err(|e| errors.push(format!("Polling rate: {e}"))).ok() };
        let (battery, charging) = if p.battery {
            match r.battery() {
                Ok((b, c)) => (Some(b), Some(c)),
                Err(e) => {
                    errors.push(format!("Battery: {e}"));
                    (None, None)
                }
            }
        } else {
            (None, None)
        };
        Ok(Performance { dpi, max_dpi: p.max_dpi, polling, rates: p.polling.clone(), battery, charging, errors })
    }

    /// Sets the DPI on the owner's explicit request (validated against the sensor's range).
    pub fn set_dpi(&self, device: &str, x: u16, y: u16) -> Result<Performance, String> {
        {
            let (mut r, _) = self.razer_open(device)?;
            let bus = ps_hid::bus(device);
            let _bus = bus.lock();
            r.set_dpi(x, y).map_err(|e| e.to_string())?;
        }
        self.performance(device)
    }

    /// Sets the polling rate on the owner's explicit request (only rates the model offers).
    pub fn set_polling(&self, device: &str, hz: u32) -> Result<Performance, String> {
        {
            let (mut r, _) = self.razer_open(device)?;
            let bus = ps_hid::bus(device);
            let _bus = bus.lock();
            r.set_polling(hz).map_err(|e| e.to_string())?;
        }
        self.performance(device)
    }

    /// Limits a model's brightness on one connection (`None` or 100: no limit).
    pub fn set_connection_brightness(&self, adapter: &str, connection: ps_core::Connection, limit: Option<u8>) -> Result<Settings, String> {
        ps_devices::get(adapter).ok_or("Unknown model.")?;
        let c = serde_json::to_value(connection).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        self.update_settings(|s| {
            let m = s.connection_brightness.entry(adapter.to_string()).or_default();
            match limit.map(|l| l.clamp(5, 100)).filter(|l| *l < 100) {
                Some(l) => drop(m.insert(c, l)),
                None => drop(m.remove(&c)),
            }
            s.connection_brightness.retain(|_, m| !m.is_empty());
        })
    }

    fn connection_limit(&self, adapter: &str, device: &str) -> Option<u8> {
        let s = self.settings.lock().ok()?;
        let m = s.connection_brightness.get(adapter)?;
        let c = self.devices.lock().ok()?.iter().find(|d| d.id == device)?.connection;
        m.get(match c {
            ps_core::Connection::Wired => "wired",
            ps_core::Connection::Receiver => "receiver",
            ps_core::Connection::Bluetooth => "bluetooth",
        })
        .copied()
    }

    pub fn set_side_plate(&self, plate: razer_naga_pro::SidePlate) -> Result<Settings, String> {
        let s = self.update_settings(|s| s.naga_side_plate = plate)?;
        self.recheck_all();
        Ok(s)
    }

    fn update_settings(&self, f: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
        let mut s = self.settings.lock().map_err(|_| "settings lock")?;
        f(&mut s);
        self.write_settings(&s)?;
        Ok(s.clone())
    }

    /// Replaces the file in one step, so a crash or a full disk cannot leave half of it.
    fn write_settings(&self, s: &Settings) -> Result<(), String> {
        ps_profiles::write_atomic(&self.settings_path, &serde_json::to_vec_pretty(s).expect("settings json")).map_err(|e| e.to_string())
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
    pub fn check_access(&self, d: &DeviceInfo, writing: bool) -> Result<(), String> {
        let adapter = d.adapter.as_deref().unwrap_or("");
        let what = match d.kind {
            ps_core::DeviceKind::Mouse => "mouse",
            ps_core::DeviceKind::Mousepad => "mousepad",
            ps_core::DeviceKind::Keyboard => "keyboard",
            _ => "device",
        };
        match adapter {
            "aula-f75" if d.connection != ps_core::Connection::Wired => {
                return Err("Lighting control is available for the AULA F75 over the cable only.".into());
            }
            "aula-f75" => {}
            a if is_frame_model(a) && !ps_devices::get(a).and_then(|m| m.direct()).map_or(d.connection == ps_core::Connection::Wired, |p| p.works_over(d.connection)) => {
                return Err(format!("Lighting control for this {what} is available over the cable only."));
            }
            a if a == razer_naga_pro::ADAPTER && d.connection == ps_core::Connection::Bluetooth => {
                return Err("Lighting over Bluetooth is not supported on this mouse. Use the cable or the HyperSpeed receiver.".into());
            }
            a if razer_chroma::is_model(a) && d.connection == ps_core::Connection::Bluetooth => {
                return Err(format!("Control over Bluetooth is untested for this {what}. Use the cable or the HyperSpeed receiver."));
            }
            a if needs_permission(a) => {
                if !self.settings().permitted.iter().any(|p| p == a) {
                    return Err(format!("Turn on Sync with {what} to let Peripheral Studio control it. Until then changes show in the preview only."));
                }
            }
            _ => return Err("Lighting control is not available for this device.".into()),
        }
        if !d.conflicts.is_empty() {
            return Err(format!("{} is running and shares the {what}. Close it so the two apps do not fight over the lighting.", d.conflicts.join(", ")));
        }
        if !matches!(d.identity, Identity::Confirmed(_)) {
            return Err(format!("The {what}'s identity is not verified, so nothing is sent to it."));
        }
        if writing && !self.settings().hardware_output.get(adapter).copied().unwrap_or(false) {
            return Err("Device sync is off: changes show in the preview only.".into());
        }
        Ok(())
    }

    fn handle(&self, d: &DeviceInfo) -> Result<Handle, String> {
        let h = self.handles.lock().map_err(|_| "handle lock")?.entry(d.id.clone()).or_default().clone();
        {
            let mut g = h.lock().map_err(|_| "device lock")?;
            if g.is_none() {
                *g = Some((self.host.f75)(d).map_err(|e| format!("Could not open the keyboard: {e}"))?);
            }
        }
        Ok(h)
    }

    /// Runs `f` on the open device; drops the handle on error so the next call reopens it.
    /// The first write of a connection is preceded by a full backup.
    fn with_device<T>(&self, d: &DeviceInfo, writing: bool, f: impl FnOnce(&mut AnyF75) -> ps_core::Result<T>) -> Result<T, String> {
        self.check_access(d, writing)?;
        self.on_device(d, writing, f)
    }

    /// The keyboard's own effect, to give back later. Versions up to 0.4.0-alpha.4 left the
    /// keyboard in per-key mode with nothing stored there, so giving that back would leave it
    /// dark. In that case the effect saved in the active profile takes its place.
    fn own_effect(&self, d: &DeviceInfo) -> Result<LedBlock, String> {
        let (mut led, empty) = self.with_device(d, true, |dev| {
            let led = dev.read_led()?;
            let empty = led.effect() == p::EFFECT_SELF_DEFINE
                && matches!(HardwareLighting::from_tables(&led, &dev.read_palette()?, &dev.read_per_key()?), HardwareLighting::PerKey { colors } if colors.values().all(|c| *c == Rgb::BLACK));
            Ok((led, empty))
        })?;
        let saved = self.store.active("aula-f75").ok().flatten().and_then(|id| self.store.get("aula-f75", &id).ok());
        let saved = saved.and_then(|p| p.lighting.hardware).and_then(|v| serde_json::from_value::<HardwareLighting>(v).ok());
        if let (true, Some(h @ HardwareLighting::Effect { effect, brightness, speed, colour, .. })) = (empty, &saved)
            && h.validate().is_ok()
        {
            log::info!("the keyboard was left in empty per-key mode; the saved effect {effect} will be given back instead");
            led.set_effect(*effect);
            led.set_brightness(*effect, *brightness);
            led.set_speed(*effect, *speed);
            led.set_colour(*effect, *colour);
        }
        Ok(led)
    }

    /// [`Self::with_device`] after the caller checked access.
    fn on_device<T>(&self, d: &DeviceInfo, writing: bool, f: impl FnOnce(&mut AnyF75) -> ps_core::Result<T>) -> Result<T, String> {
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

    fn backup_of(&self, d: &DeviceInfo) -> Option<String> {
        let h = self.handles.lock().ok()?.get(&d.id)?.clone();
        let g = h.lock().ok()?;
        g.as_ref()?.backup_dir().map(|p| p.display().to_string())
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

    /// Writes per-key colours into the keyboard's own per-key table (Self-define), so they stay
    /// after Peripheral Studio closes. Only on an explicit request: never for animation.
    /// While a scene is streaming, the keyboard keeps streaming; the stored colours become what
    /// it shows once streaming ends (the restore on exit selects Self-define).
    pub fn store_per_key(self: &Arc<Self>, device: &str, colors: std::collections::BTreeMap<u16, Rgb>) -> Result<String, String> {
        let h = HardwareLighting::PerKey { colors };
        h.validate()?;
        // Stored colours are calibrated, so the keyboard shows them corrected without the app.
        let h = calibrate_native(&h, &self.applied_calibration("aula-f75").unwrap_or_default().compile());
        let HardwareLighting::PerKey { colors } = &h else { unreachable!() };
        let table = HardwareLighting::per_key_table(colors);
        let d = self.device(device)?;
        let out = self.session_out(device)?;
        self.with_device(&d, true, |dev| {
            if dev.read_per_key()? != table {
                dev.write_per_key(&table)?;
            }
            Ok(())
        })?;
        out.keep_self_define.store(true, Ordering::Relaxed);
        Ok("Stored in the keyboard's memory: it shows these colours without Peripheral Studio.".into())
    }

    // ---- targets ------------------------------------------------------------------------------

    fn session(self: &Arc<Self>, device: &str) -> Result<Sender<Msg>, String> {
        let mut s = self.sessions.lock().map_err(|_| "sessions lock")?;
        if let Some(sess) = s.get(device) {
            return Ok(sess.tx.clone());
        }
        let d = self.device(device)?;
        if d.layout.is_none() {
            return Err("This device has no lighting layout.".into());
        }
        let (tx, rx) = channel();
        let me = self.clone();
        let id = device.to_string();
        let out = Output::new();
        let out2 = out.clone();
        let before = self.ending.lock().ok().and_then(|mut e| e.remove(device));
        let thread = std::thread::Builder::new()
            .name(format!("lighting-{id}"))
            .spawn(move || {
                if let Some(b) = before {
                    let _ = b.join();
                }
                me.controller(id, rx, out2)
            })
            .map_err(|e| e.to_string())?;
        s.insert(device.to_string(), Session { tx: tx.clone(), out, adapter: d.adapter.clone().unwrap_or_default(), layout: d.layout.clone(), thread });
        Ok(tx)
    }

    fn session_out(self: &Arc<Self>, device: &str) -> Result<Arc<Output>, String> {
        self.session(device)?;
        self.sessions.lock().map_err(|_| "sessions lock")?.get(device).map(|s| s.out.clone()).ok_or_else(|| "no session".into())
    }

    /// The UI's single entry point: show `target` in the preview and, when output is allowed,
    /// on the keyboard. `power` is optional (unchanged when `None`).
    pub fn set_target(self: &Arc<Self>, device: &str, target: Target, power: Option<Power>) -> Result<(), String> {
        if let Target::Native { lighting } = &target {
            lighting.validate()?;
        }
        let tx = self.session(device)?;
        if let Some(pw) = power {
            tx.send(Msg::Power(pw)).map_err(|e| e.to_string())?;
        }
        tx.send(Msg::Target(target)).map_err(|e| e.to_string())
    }

    pub fn set_preview(self: &Arc<Self>, device: &str, on: bool) -> Result<(), String> {
        self.session(device)?.send(Msg::Preview(on)).map_err(|e| e.to_string())
    }

    pub fn set_paused(self: &Arc<Self>, device: &str, paused: bool) -> Result<(), String> {
        self.session(device)?.send(Msg::Pause(paused)).map_err(|e| e.to_string())
    }

    pub fn set_preview_scene(self: &Arc<Self>, device: &str, scene: Option<Scene>) -> Result<(), String> {
        self.session(device)?.send(Msg::PreviewScene(scene)).map_err(|e| e.to_string())
    }

    pub fn key(&self, device: &str, slot: u16) {
        if let Some(s) = self.sessions.lock().ok().as_ref().and_then(|s| s.get(device)) {
            let _ = s.tx.send(Msg::Key(slot));
        }
    }

    /// Key presses from a physical keyboard (raw input), for reactive layers: F75 keys go to F75
    /// sessions (by LED slot), presses on the laptop's own keyboard light the ASUS zone.
    pub fn key_from_hardware(&self, key: crate::keyinput::KeySource) {
        use crate::keyinput::KeySource;
        if let Ok(s) = self.sessions.lock() {
            for sess in s.values() {
                let slot = match (key, sess.adapter.as_str()) {
                    (KeySource::F75(slot), "aula-f75") => slot,
                    (KeySource::Internal, a) if a == asus_tuf_a14::ADAPTER => 0,
                    _ => continue,
                };
                let _ = sess.tx.send(Msg::Key(slot));
            }
        }
    }

    /// Live link numbers of every device being driven (Settings › Diagnostics).
    pub fn link_statuses(&self) -> Vec<LinkStatus> {
        let Ok(s) = self.sessions.lock() else { return Vec::new() };
        let mut v: Vec<LinkStatus> = s.iter().filter_map(|(id, sess)| sess.out.link_status(id)).collect();
        v.sort_by(|a, b| a.device.cmp(&b.device));
        v
    }

    pub fn status(&self, device: &str) -> Option<OutputStatus> {
        self.statuses.lock().ok()?.get(device).cloned()
    }

    /// The device list changed (plug, unplug, vendor app started or stopped).
    pub fn devices_changed(self: &Arc<Self>) {
        let list = self.devices.lock().map(|d| d.clone()).unwrap_or_default();
        // Controllers of devices that left stop; their next connection starts fresh. So do those
        // whose model or drawing changed (the owner picked another model): the old session would
        // keep sending the old model's lights.
        let ended: Vec<(String, bool)> = self
            .sessions
            .lock()
            .map(|s| {
                s.iter()
                    .filter_map(|(id, x)| match list.iter().find(|d| &d.id == id) {
                        None => Some((id.clone(), false)),
                        Some(d) => (d.adapter.as_deref().unwrap_or_default() != x.adapter || d.layout != x.layout).then(|| (id.clone(), true)),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut previewed = Vec::new();
        for (id, here) in ended {
            if let Some(s) = self.sessions.lock().ok().and_then(|mut s| s.remove(&id)) {
                if here && s.out.preview.load(Ordering::Relaxed) {
                    previewed.push(id.clone());
                }
                self.end(&id, s);
            }
        }
        if let Ok(mut h) = self.handles.lock() {
            h.retain(|id, _| list.iter().any(|d| &d.id == id));
        }
        // A newly connected device gets its active profile straight away (unless the owner paused
        // the lighting from the tray or turned automatic restoring off).
        if (self.host.auto_restore)() {
            let mut restored = 0;
            for d in list.iter().filter(|d| d.layout.is_some() && d.adapter.as_deref().is_some_and(is_lighting_adapter)) {
                let adapter = d.adapter.clone().unwrap_or_default();
                let known = self.sessions.lock().map(|s| s.contains_key(&d.id)).unwrap_or(true);
                if !known && let Some((target, power)) = self.active_target(&adapter) {
                    if self.set_target(&d.id, target, Some(power)).is_ok() {
                        restored += 1;
                    }
                }
            }
            if restored > 0 {
                crate::shell::mark(&format!("lighting restored on {restored} device(s)"));
            }
        }
        for id in previewed {
            let _ = self.set_preview(&id, true);
        }
        self.recheck_all();
    }

    /// Tells a session to stop and keeps its thread for the next session of the device.
    fn end(&self, id: &str, s: Session) {
        let _ = s.tx.send(Msg::Stop);
        if let Ok(mut e) = self.ending.lock() {
            e.retain(|_, t| !t.is_finished());
            e.insert(id.to_string(), s.thread);
        }
    }

    /// Connected lighting devices: (device id, adapter, name).
    pub fn lighting_devices(&self) -> Vec<(String, String, String)> {
        self.devices
            .lock()
            .map(|l| {
                l.iter()
                    .filter(|d| d.layout.is_some() && d.adapter.as_deref().is_some_and(is_lighting_adapter))
                    .map(|d| (d.id.clone(), d.adapter.clone().unwrap_or_default(), d.name.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Makes `id` the active profile of `adapter` and applies it to its connected devices (tray).
    pub fn activate_and_apply(self: &Arc<Self>, adapter: &str, id: &str) -> Result<(), String> {
        self.store.set_active(adapter, Some(id)).map_err(|e| e.to_string())?;
        let prof = self.store.get(adapter, id).map_err(|e| e.to_string())?;
        let (target, power) = target_of(&prof);
        for (dev, a, _) in self.lighting_devices() {
            if a == adapter {
                self.set_target(&dev, target.clone(), Some(power))?;
            }
        }
        Ok(())
    }

    /// Stops all live lighting (devices go back to their own stored effect) until resumed (tray).
    pub fn pause_all(self: &Arc<Self>) {
        crate::shell::set_paused(true);
        let me = self.clone();
        std::thread::spawn(move || me.stop_all());
    }

    /// Applies every connected device's active profile again (tray).
    pub fn resume_all(self: &Arc<Self>) {
        crate::shell::set_paused(false);
        for (dev, adapter, _) in self.lighting_devices() {
            if let Some((target, power)) = self.active_target(&adapter) {
                let _ = self.set_target(&dev, target, Some(power));
            }
        }
    }

    fn recheck_all(&self) {
        if let Ok(s) = self.sessions.lock() {
            for sess in s.values() {
                let _ = sess.tx.send(Msg::Recheck);
            }
        }
    }

    /// The active profile's target, if there is an active profile.
    fn active_target(&self, adapter: &str) -> Option<(Target, Power)> {
        let id = self.store.active(adapter).ok()??;
        let prof = self.store.get(adapter, &id).ok()?;
        Some(target_of(&prof))
    }

    /// The window is gone: ends everything that belongs to an open page (previews, calibration
    /// drafts and test colours), so no device stays on a test colour nobody can switch off.
    pub fn forget_interface(&self) {
        if let Ok(s) = self.sessions.lock() {
            for sess in s.values() {
                for m in [
                    Msg::Preview(false),
                    Msg::PreviewScene(None),
                    Msg::CalibrationPreview(None),
                    Msg::AdaptivePreview(None),
                    Msg::Override(None),
                    Msg::Compare(CompareMode::default()),
                    Msg::ZoneTest(None),
                    Msg::Pause(false),
                ] {
                    let _ = sess.tx.send(m);
                }
            }
        }
    }

    /// Stops every controller; streaming devices get their stored effect back.
    pub fn stop_all(&self) {
        let sessions: Vec<_> = self.sessions.lock().map(|mut s| s.drain().collect()).unwrap_or_default();
        for (id, s) in sessions {
            self.end(&id, s);
        }
        // Until every device has been given back (a fixed pause was too short for a busy one).
        let until = Instant::now() + STOP_LIMIT;
        while self.ending.lock().is_ok_and(|e| e.values().any(|t| !t.is_finished())) {
            if Instant::now() >= until {
                log::warn!("a device did not finish giving its lighting back in time");
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn emit_status(&self, st: OutputStatus) {
        if let Ok(mut h) = self.health.lock() {
            let e = h.entry(st.device.clone()).or_default();
            match st.state {
                SyncState::Synced | SyncState::Streaming => {
                    e.last_ok = Some(Instant::now());
                    e.ok_message = Some(st.message.clone());
                }
                SyncState::Error => e.last_error = Some((Instant::now(), st.message.clone())),
                _ => {}
            }
        }
        let changed = self.statuses.lock().map(|mut m| {
            let prev = m.insert(st.device.clone(), st.clone());
            prev.map(|p| p.state != st.state || p.message != st.message).unwrap_or(true)
        });
        if changed.unwrap_or(true) {
            (self.host.emit)(Event::Status(st));
        }
    }

    // ---- controller -------------------------------------------------------------------------

    /// Renders the preview and drives the output thread for one device.
    fn controller(self: Arc<Self>, device: String, rx: Receiver<Msg>, out: Arc<Output>) {
        let Ok(d) = self.device(&device) else { return };
        let Some(layout) = d.layout.clone() else { return };
        let mut engine = Engine::new(&layout);
        let mut target: Option<Target> = None;
        let mut power = Power::default();
        let mut preview = false;
        // Animation clock: advances only while not paused.
        let mut t = 0.0f32;
        let mut last = Instant::now();
        let mut paused = false;
        let mut preview_scene: Option<Scene> = None;
        let adapter = d.adapter.clone().unwrap_or_default();
        let mono_levels = match d.lighting {
            Some(LightingModel::Monochrome { levels }) => Some(levels.max(2)),
            _ => None,
        };
        engine.set_monochrome(mono_levels.is_some());
        let mut quantizer = asus_tuf_a14::Quantizer::default();
        let mut battery = BatteryWatch::default();
        let mut stored_cal: Corrector = self.applied_calibration(&adapter).unwrap_or_default().compile();
        let mut preview_cal: Option<Corrector> = None;
        let mut stored_adapt: Compensator = self.applied_adaptive(&adapter).map(|p| p.compile()).unwrap_or_default();
        let mut preview_adapt: Option<Compensator> = None;
        let mut compare = CompareMode::default();
        let mut zone_test: Option<ZoneTest> = None;
        let identity = Corrector::default();
        // The F75's Caps Lock LED (from the key map), for the indicator over streamed lighting.
        let caps_slot = if adapter == "aula-f75" { layout.keys.iter().find(|k| k.id == "CapsLock").and_then(|k| k.led) } else { None };
        let mut override_scene: Option<Scene> = None;
        // A zone test colour is also on the screen (the calibration swatch): Ambient layers keep
        // the screen from before the test meanwhile, so no other zone copies it. Released when
        // the test ends and, by the guard, whenever this session ends.
        let _hold = HoldGuard(self.hub.clone(), device.clone());
        let hub = self.hub.clone();
        let screens = move |p: &AmbientParams| hub.frame(p);
        let out_thread = {
            let me = self.clone();
            let out = out.clone();
            let id = device.clone();
            let soft = adapter != "aula-f75";
            std::thread::Builder::new()
                .name(format!("output-{id}"))
                .spawn(move || if soft { me.soft_output_loop(id, out) } else { me.output_loop(id, out) })
                .ok()
        };
        let idle = Idle;
        // A device that takes frames at a fixed pace gets them rendered at that pace, so each
        // frame it shows is exactly one interval further on (rendering at 30 fps for a mouse that
        // takes one frame per 46 ms made the animation advance unevenly: visible as stutter).
        // The Naga takes one every 23 ms over the cable, 46 ms over the receiver.
        let frame_time = if adapter == razer_naga_pro::ADAPTER {
            razer_naga_pro::frame_interval(d.connection)
        } else if let Some(p) = ps_devices::get(&adapter).and_then(|def| def.razer()) {
            razer_chroma::Timing::for_params(p, d.connection).frame_interval
        } else if aula_f75::is_live_model(&adapter) {
            aula_f75::live::LiveKeyboard::<ps_hid::FeatureChannel>::frame_interval()
        } else if aula_sonix::is_model(&adapter) {
            aula_sonix::Timing::default().frame_interval
        } else if bloody::is_model(&adapter) {
            Duration::from_millis(40)
        } else if let Some(p) = ps_devices::get(&adapter).and_then(|def| def.direct()) {
            Duration::from_millis(u64::from(p.frame_ms.unwrap_or(40)))
        } else {
            FRAME_TIME
        };
        if let Ok(mut l) = out.link.lock() {
            l.nominal_ms = frame_time.as_secs_f32() * 1000.0;
            l.adaptive = adapter != "aula-f75" && !aula_f75::is_live_model(&adapter);
        }
        let mut period_stats = Timing::new("render period", &device);
        let mut work_stats = Timing::new("render work", &device);
        let mut last_tick = Instant::now();
        loop {
            let tick = Instant::now();
            period_stats.add(tick - last_tick);
            last_tick = tick;
            if !paused {
                t += (tick - last).as_secs_f32();
            }
            last = tick;
            let mut dirty = false;
            loop {
                match rx.recv_timeout(Duration::ZERO) {
                    Ok(Msg::Target(tg)) => {
                        target = Some(tg);
                        dirty = true;
                    }
                    Ok(Msg::Power(pw)) => {
                        power = pw;
                        dirty = true;
                    }
                    Ok(Msg::Key(slot)) => engine.hit(slot, t),
                    Ok(Msg::Preview(on)) => {
                        preview = on;
                        out.preview.store(on, Ordering::Relaxed);
                    }
                    Ok(Msg::Pause(p)) => paused = p,
                    Ok(Msg::PreviewScene(sc)) => preview_scene = sc,
                    Ok(Msg::Calibration(c)) => {
                        stored_cal = c.unwrap_or_default().compile();
                        dirty = true;
                    }
                    Ok(Msg::CalibrationPreview(c)) => {
                        preview_cal = c.map(|c| c.compile());
                        dirty = true;
                    }
                    Ok(Msg::Override(sc)) => {
                        override_scene = sc;
                        dirty = true;
                    }
                    Ok(Msg::Adaptive(p)) => {
                        stored_adapt = p.map(|p| p.compile()).unwrap_or_default();
                        dirty = true;
                    }
                    Ok(Msg::AdaptivePreview(p)) => {
                        preview_adapt = p.map(|p| p.compile());
                        dirty = true;
                    }
                    Ok(Msg::Compare(m)) => {
                        compare = m;
                        dirty = true;
                    }
                    Ok(Msg::ZoneTest(z)) => {
                        self.hub.hold(&device, z.is_some());
                        zone_test = z;
                        dirty = true;
                    }
                    Ok(Msg::Recheck) => out.recheck.store(true, Ordering::Relaxed),
                    Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => {
                        out.stop.store(true, Ordering::Relaxed);
                        if let Some(h) = out_thread {
                            let _ = h.join();
                        }
                        return;
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                }
            }
            // Lighting switched off by the profile or by the switch-off rules.
            let on_battery = battery.on_battery();
            let dark = !power.lights_on || idle.dark(&power.switch_off, on_battery);
            let cal_full = preview_cal.as_ref().unwrap_or(&stored_cal);
            // Native (firmware) targets and the white keyboard have no adaptive zones: there the
            // comparison is device wide, as before.
            let cal = if compare == CompareMode::Original { &identity } else { cal_full };
            let adapt = preview_adapt.as_ref().unwrap_or(&stored_adapt);
            // A wizard test pattern replaces the target and ignores the power settings. A zone
            // test colour needs a streamed scene underneath (the device's own, or black).
            let shown = match (&override_scene, &zone_test) {
                (Some(sc), _) => Some(Target::Scene { scene: sc.clone() }),
                (None, Some(_)) => Some(match target.as_ref() {
                    Some(Target::Scene { scene }) => Target::Scene { scene: scene.clone() },
                    _ => Target::Scene { scene: Scene::default() },
                }),
                (None, None) => target.as_ref().map(|tg| effective(tg, dark)),
            };
            let caps = caps_slot.and_then(|slot| {
                let c = self.settings.lock().ok()?.caps_indicator;
                c.shown(crate::keyinput::caps_lock()).filter(|_| !dark && override_scene.is_none()).map(|c| (slot as usize, c))
            });
            if dirty || dark != out.dark.load(Ordering::Relaxed) {
                out.dark.store(dark, Ordering::Relaxed);
                if let Some(sh) = &shown {
                    out.set_target(calibrated(sh, cal));
                }
            }
            let (mut scene, approximate) = match &shown {
                Some(Target::Scene { scene }) => (scene.clone(), false),
                Some(Target::Native { lighting }) if mono_levels.is_none() && adapter == "aula-f75" => lighting.preview(),
                _ => (Scene::default(), false),
            };
            // Battery rule: brightness cap while the computer runs on battery (streamed scenes).
            if power.switch_off.battery && on_battery {
                scene.brightness *= f32::from(power.switch_off.battery_brightness.min(100)) / 100.0;
            }
            // The owner's limit for this connection, e.g. to save the battery when wireless.
            if let Some(limit) = self.connection_limit(&adapter, &device) {
                scene.brightness *= f32::from(limit) / 100.0;
            }
            // Desk scenes share one clock so every device animates in step.
            let t = if scene.placement.is_some() { self.epoch.elapsed().as_secs_f32() } else { t };
            let streaming = matches!(shown, Some(Target::Scene { .. }));
            if scene.uses_audio() || preview_scene.as_ref().is_some_and(|s| s.uses_audio()) {
                engine.set_audio(self.audio.level());
            }
            let mut target_frame = None;
            if streaming {
                let colors = engine.render_with(&scene, t, &screens);
                if let Some(levels) = mono_levels {
                    // Single white zone: the brightest key decides; the calibration acts as the
                    // brightness response curve; the result is one of the hardware's levels, and
                    // the preview shows exactly that level.
                    let v = colors.first().map(|c| c.r.max(c.g).max(c.b)).unwrap_or(0);
                    let v = cal.apply_rgb(Rgb::new(v, v, v));
                    let x = f32::from(v.r.max(v.g).max(v.b)) / 255.0;
                    // Screen-driven brightness gets the layer's dead band and a minimum time per
                    // level (no oscillation); other effects keep the plain quantizer.
                    match scene.ambient_layers().next() {
                        Some(p) => quantizer.configure(p.mono.hysteresis, p.mono.dwell()),
                        None => quantizer.configure(asus_tuf_a14::Quantizer::HYSTERESIS, 0.0),
                    }
                    let level = quantizer.level_at(x, self.epoch.elapsed().as_secs_f32()).min(levels - 1);
                    let status = engine.mono_reading().map(|r| MonoStatus {
                        coverage: r.coverage,
                        luminance: r.luminance,
                        target: r.target,
                        logical: r.requested,
                        requested: x,
                        level,
                        levels,
                        hardware: Some(out.hw_level.load(Ordering::Relaxed)).filter(|l| *l != u8::MAX),
                    });
                    if let Ok(mut m) = out.mono.lock() {
                        *m = status;
                    }
                    // The keyboard's own breathing fades smoothly, so the preview does too.
                    let g = if adapter == asus_tuf_a14::ADAPTER && asus_breathe(&scene).is_some() {
                        v.r.max(v.g).max(v.b)
                    } else {
                        (u32::from(level) * 255 / u32::from(levels - 1)) as u8
                    };
                    let shown = vec![Rgb::new(g, g, g); colors.len().max(1)];
                    out.push(shown.clone());
                    target_frame = Some(shown);
                } else {
                    let (device_frame, colors) = finish_frame(colors, caps, zone_test.as_ref(), cal_full, adapt, compare);
                    out.push(device_frame);
                    target_frame = Some(colors);
                }
            }
            if preview {
                let (colors, approximate) = match (&preview_scene, target_frame) {
                    (Some(sc), _) => (engine.render_with(sc, t, &screens), false),
                    (None, Some(c)) => (c, false),
                    (None, None) => (engine.render_with(&scene, t, &screens), approximate),
                };
                (self.host.emit)(Event::Frame(FramePayload { device: device.clone(), colors, approximate }));
            }
            let spent = tick.elapsed();
            work_stats.add(spent);
            let frame_time = out.pace(frame_time);
            if spent < frame_time {
                std::thread::sleep(frame_time - spent);
            }
        }
    }

    /// Makes the keyboard follow the controller's target.
    fn output_loop(self: Arc<Self>, device: String, out: Arc<Output>) {
        let mut applied: u64 = 0;
        // The keyboard's own effect from before live lighting, kept until it was given back or
        // replaced. Read before the mode switch: if that switch fails half-way, a later attempt
        // would only find per-key mode.
        let mut before: Option<LedBlock> = None;
        let mut streaming = false;
        let mut stream_stats = Timing::new("frame write", &device);
        let mut streamed_seq: u64 = 0;
        let mut retry_at: Option<Instant> = None;
        let mut last_access_check = Instant::now() - Duration::from_secs(10);
        let mut allowed: Result<(), String> = Err(String::new());
        loop {
            if out.stop.load(Ordering::Relaxed) {
                if let Some(before) = before.take() {
                    // After an explicit "store in keyboard", the stored per-key colours stay on.
                    if !out.keep_self_define.load(Ordering::Relaxed) {
                        self.leave_streaming(&device, &before);
                    }
                }
                return;
            }
            let (version, changed, target) = out.snapshot();
            let Some(target) = target else {
                std::thread::sleep(Duration::from_millis(15));
                continue;
            };
            // Re-evaluate access when asked, and every second.
            if out.recheck.swap(false, Ordering::Relaxed) || last_access_check.elapsed() > Duration::from_secs(1) {
                last_access_check = Instant::now();
                let now = self.device(&device).and_then(|d| self.check_access(&d, true));
                if now.is_err() && allowed.is_ok() {
                    // Output became impossible: stop streaming cleanly if the device is still there.
                    streaming = false;
                    if let Some(before) = before.take() {
                        self.leave_streaming(&device, &before);
                    }
                }
                if now.is_ok() && allowed.is_err() {
                    applied = 0; // re-apply the target now that output is possible
                }
                allowed = now;
            }
            if let Err(why) = &allowed {
                self.report(&device, SyncState::PreviewOnly, why);
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            if let Some(at) = retry_at {
                if Instant::now() < at {
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                }
                retry_at = None;
                applied = 0;
            }
            match target {
                Target::Scene { .. } => {
                    if !streaming {
                        let start = self.device(&device).and_then(|d| {
                            if before.is_none() {
                                before = Some(self.own_effect(&d)?);
                            }
                            self.with_device(&d, true, |dev| dev.enter_live_mode())
                        });
                        match start {
                            Ok(_) => {
                                streaming = true;
                                self.report(&device, SyncState::Streaming, "Live: the keyboard shows the preview.");
                            }
                            Err(e) => {
                                self.report(&device, SyncState::Error, &format!("Could not start live lighting: {e}. The keyboard keeps its current lighting."));
                                retry_at = Some(Instant::now() + RETRY_AFTER);
                                continue;
                            }
                        }
                    }
                    let frame = out.latest();
                    let Some(frame) = frame else {
                        std::thread::sleep(Duration::from_millis(5));
                        continue;
                    };
                    let r = self.device(&device).and_then(|d| {
                        let h = self.handle(&d)?;
                        let mut g = h.lock().map_err(|_| "device lock".to_string())?;
                        let dev = g.as_mut().ok_or("device closed")?;
                        let t0 = Instant::now();
                        let r = dev.stream(&frame).map_err(|e| e.to_string());
                        stream_stats.add(t0.elapsed());
                        match &r {
                            Ok(()) => {
                                let seq = out.seq();
                                out.link_sent(t0, seq, streamed_seq);
                                streamed_seq = seq;
                            }
                            Err(e) => out.link_failed(e),
                        }
                        if r.is_err() {
                            *g = None;
                        }
                        r
                    });
                    match r {
                        Ok(()) => {
                            applied = version;
                            self.report(&device, SyncState::Streaming, "Live: the keyboard shows the preview.");
                        }
                        Err(e) => {
                            // The handle is gone; per-key mode stays set in the keyboard until the
                            // next successful start or the restore on exit.
                            self.report(&device, SyncState::Error, &format!("Live lighting interrupted: {e}. Retrying."));
                            retry_at = Some(Instant::now() + RETRY_AFTER);
                        }
                    }
                }
                Target::Native { lighting } => {
                    if version == applied {
                        std::thread::sleep(Duration::from_millis(15));
                        continue;
                    }
                    if changed.elapsed() < NATIVE_DEBOUNCE {
                        self.report(&device, SyncState::Pending, "Applying…");
                        std::thread::sleep(Duration::from_millis(15));
                        continue;
                    }
                    let r = self.device(&device).and_then(|d| self.with_device(&d, true, |dev| apply_native(dev, &lighting)));
                    match r {
                        Ok(()) => {
                            streaming = false;
                            before = None; // the block now holds the native effect
                            out.keep_self_define.store(false, Ordering::Relaxed);
                            applied = version;
                            self.report(&device, SyncState::Synced, "Applied to the keyboard.");
                        }
                        Err(e) => {
                            self.report(&device, SyncState::Error, &format!("Not applied: {e}. The keyboard keeps its previous lighting."));
                            retry_at = Some(Instant::now() + RETRY_AFTER);
                        }
                    }
                }
            }
        }
    }

    /// Output for devices without firmware effects (Naga Pro, ASUS keyboard): streamed scenes only.
    fn soft_output_loop(self: Arc<Self>, device: String, out: Arc<Output>) {
        let mut handle: Option<Soft> = None;
        let mut allowed: Result<(), String> = Err(String::new());
        let mut last_check = Instant::now() - Duration::from_secs(10);
        let mut retry_at: Option<Instant> = None;
        // ASUS: the Fn keys change the level in firmware; a change seen while the requested
        // level stays the same is kept (no write fighting the keys) until the lighting changes.
        let mut requested: Option<u8> = None;
        let mut requested_since = Instant::now();
        let mut last_read = Instant::now();
        let mut fn_hold: Option<u8> = None;
        // The last frame the mouse took (or found unchanged); the next new one is sent as soon as allowed.
        let mut sent_seq: u64 = 0;
        let mut gap_stats = Timing::new("send gap", &device);
        let mut tx_stats = Timing::new("frame transaction", &device);
        let mut last_send: Option<Instant> = None;
        loop {
            if out.stop.load(Ordering::Relaxed) {
                if let Some(Soft::Asus(b)) = &mut handle
                    && out.dark.load(Ordering::Relaxed)
                {
                    // Switched off by a rule when Peripheral Studio stops: give back the level it found.
                    let _ = b.restore();
                }
                return;
            }
            if out.recheck.swap(false, Ordering::Relaxed) || last_check.elapsed() > Duration::from_secs(1) {
                last_check = Instant::now();
                allowed = self.device(&device).and_then(|d| self.check_access(&d, true));
                if allowed.is_err() {
                    handle = None;
                }
            }
            if let Err(why) = &allowed {
                self.report(&device, SyncState::PreviewOnly, why);
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            if let Some(at) = retry_at {
                if Instant::now() < at {
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                }
                retry_at = None;
            }
            let (_, _, target) = out.snapshot();
            if !matches!(target, Some(Target::Scene { .. })) {
                std::thread::sleep(Duration::from_millis(15));
                continue;
            }
            let seq = out.seq();
            let Some(frame) = out.latest() else {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            };
            let naga = is_streamed(&handle);
            if naga && seq == sent_seq {
                // Already sent: sleep until the next rendered frame (the controller renders one
                // every frame time, still ones too, so keepalives still happen).
                out.wait_newer(sent_seq, Duration::from_millis(50));
                continue;
            }
            if handle.is_none() {
                match self.open_soft(&device) {
                    Ok(h) => handle = Some(h),
                    Err(e) => {
                        self.report(&device, SyncState::Error, &format!("Could not open the device: {e}. Retrying."));
                        retry_at = Some(Instant::now() + RETRY_AFTER);
                        continue;
                    }
                }
            }
            let r: Result<(), String> = match handle.as_mut().expect("handle") {
                Soft::Frame(drv) => {
                    drv.set_options(&ps_drivers::Options { naga_side_lit: self.settings().naga_side_plate.lit(), clock: None });
                    let c: Vec<[u8; 3]> = frame.iter().map(|p| [p.r, p.g, p.b]).collect();
                    let t0 = Instant::now();
                    match drv.frame(&c) {
                        Ok(ps_drivers::FrameResult::Sent) => {
                            tx_stats.add(t0.elapsed());
                            out.link_sent(t0, seq, sent_seq);
                            if let Some(l) = last_send {
                                gap_stats.add(t0 - l);
                            }
                            last_send = Some(t0);
                            sent_seq = seq;
                            self.confirm(&device);
                            self.report(&device, SyncState::Streaming, drv.live_message());
                            Ok(())
                        }
                        Ok(ps_drivers::FrameResult::Unchanged) => {
                            out.link_unchanged(seq, sent_seq);
                            sent_seq = seq;
                            Ok(())
                        }
                        // The device is still within its frame time: keep this frame (or a newer
                        // one) and send it as soon as it is due. Marking it sent dropped most frames.
                        Ok(ps_drivers::FrameResult::TooSoon) => Ok(()),
                        Err(e) => Err(e.to_string()),
                    }
                }
                Soft::Asus(b) => {
                    use asus_tuf_a14::acpi::{Mode, Speed};
                    let top = f32::from(asus_tuf_a14::LEVELS - 1);
                    // A single Breathing layer uses the keyboard's own smooth breathing at the
                    // layer's peak level; everything else is streamed as levels in static mode.
                    let breathe = match &target {
                        Some(Target::Scene { scene }) => asus_breathe(scene),
                        _ => None,
                    }
                    .map(|(peak, speed)| ((peak * top).round() as u8, speed))
                    .filter(|(level, _)| *level > 0);
                    let (level, mode, speed) = match breathe {
                        Some((level, speed)) => (level, Mode::Breathe, speed),
                        None => {
                            let v = frame.first().map(|p| p.r.max(p.g).max(p.b)).unwrap_or(0);
                            (((f32::from(v) / 255.0) * top).round() as u8, Mode::Static, Speed::Normal)
                        }
                    };
                    let mode_set = b.ensure_mode(mode, speed);
                    if let Ok(true) = mode_set {
                        self.confirm(&device);
                    }
                    if requested != Some(level) {
                        requested = Some(level);
                        requested_since = Instant::now();
                        fn_hold = None;
                    }
                    // A steady level: every 2 s, check whether the Fn keys changed it.
                    if requested_since.elapsed() > Duration::from_secs(3) && last_read.elapsed() > Duration::from_secs(2) {
                        last_read = Instant::now();
                        let read = b.read_level();
                        if read.is_ok() {
                            self.confirm(&device);
                        }
                        if let Ok(now) = read {
                            out.hw_level.store(now, Ordering::Relaxed);
                        }
                        if let Ok(now) = read
                            && b.written().is_some_and(|w| w != now)
                        {
                            b.adopt(now);
                            fn_hold = Some(level);
                            self.report(&device, SyncState::Synced, &format!(
                                "Set to {} with the Fn keys. Peripheral Studio keeps it until you change the lighting.",
                                asus_tuf_a14::LEVEL_NAMES[now as usize]
                            ));
                        }
                    }
                    if let Err(e) = mode_set {
                        Err(e.to_string())
                    } else if fn_hold == Some(level) {
                        Ok(())
                    } else {
                        match b.set_level(level) {
                            Ok(r @ (asus_tuf_a14::SetResult::Written | asus_tuf_a14::SetResult::Unchanged)) => {
                                if r == asus_tuf_a14::SetResult::Written {
                                    self.confirm(&device);
                                }
                                // Written levels are read back by `set_level` before it reports success.
                                if let Some(w) = b.written() {
                                    out.hw_level.store(w, Ordering::Relaxed);
                                }
                                let name = asus_tuf_a14::LEVEL_NAMES[level as usize];
                                let msg = match breathe {
                                    Some((_, s)) => format!("Applied: the keyboard's own breathing up to {name} ({}).", match s { Speed::Slow => "slow", Speed::Normal => "normal", Speed::Fast => "fast" }),
                                    None => format!("Applied: backlight {name} (read back from the keyboard)."),
                                };
                                self.report(&device, SyncState::Synced, &msg);
                                Ok(())
                            }
                            Ok(asus_tuf_a14::SetResult::TooSoon) => Ok(()),
                            Err(e) => Err(e.to_string()),
                        }
                    }
                }
            };
            if let Err(e) = r {
                out.link_failed(&e);
                handle = None;
                self.report(&device, SyncState::Error, &format!("Lighting interrupted: {e}. The device keeps its last lighting. Retrying."));
                retry_at = Some(Instant::now() + RETRY_AFTER);
            }
            std::thread::sleep(Duration::from_millis(if is_streamed(&handle) { 1 } else { 10 }));
        }
    }

    fn open_soft(&self, device: &str) -> Result<Soft, String> {
        let d = self.device(device)?;
        self.check_access(&d, true)?;
        match d.adapter.as_deref() {
            Some(a) if ps_drivers::is_frame_device(a) => {
                let o = ps_drivers::Options { naga_side_lit: self.settings().naga_side_plate.lit(), clock: Some(local_clock()) };
                Ok(Soft::Frame((self.host.frames)(&d, &o).map_err(|e| e.to_string())?))
            }
            Some(a) if a == asus_tuf_a14::ADAPTER => {
                let acpi = (self.host.asus)().map_err(|e| e.to_string())?;
                let mut b = asus_tuf_a14::Backlight::new(acpi);
                b.probe().map_err(|e| e.to_string())?;
                Ok(Soft::Asus(b))
            }
            _ => Err("no output path for this device".into()),
        }
    }

    /// Gives the keyboard the effect back that it showed before live lighting. This also has to
    /// work right after the owner turned Sync off, so only the other conditions are checked (the
    /// right keyboard, on the cable, no other app using it): it undoes our own change.
    fn leave_streaming(&self, device: &str, before: &LedBlock) {
        let r = self.device(device).and_then(|d| {
            self.check_access(&d, false)?;
            self.on_device(&d, true, |dev| dev.leave_live_mode(before))
        });
        if let Err(e) = r {
            log::warn!("could not restore the keyboard's effect after live lighting: {e}");
        }
    }

    /// Counts a command the device acknowledged itself.
    fn confirm(&self, device: &str) {
        if let Ok(mut h) = self.health.lock() {
            let e = h.entry(device.to_string()).or_default();
            e.confirmed += 1;
            e.last_ok = Some(Instant::now());
        }
    }

    /// Where a device stands: detected → authorised → connected → synchronised → responding.
    pub fn diagnostics(&self, device: &str) -> Result<Diagnostics, String> {
        let d = self.device(device)?;
        let adapter = d.adapter.clone().unwrap_or_default();
        let settings = self.settings();
        let gated = needs_permission(&adapter);
        let what = match d.kind {
            ps_core::DeviceKind::Mouse => "mouse",
            ps_core::DeviceKind::Mousepad => "mousepad",
            ps_core::DeviceKind::Keyboard => "keyboard",
            _ => "device",
        };
        let step = |id, label, state, detail: String| DiagStep { id, label, state, detail };
        let mut steps = Vec::new();
        steps.push(step("detected", "Detected", "ok", format!("{} ({:?}).", d.name, d.connection)));
        let authorised = !gated || settings.permitted.iter().any(|a| a == &adapter);
        steps.push(if !gated {
            step("authorised", "Authorised", "ok", "No separate permission needed.".into())
        } else if authorised {
            step("authorised", "Authorised", "ok", "You allowed Peripheral Studio to control it.".into())
        } else {
            step("authorised", "Authorised", "action", format!("Turn on Sync with {what} (or Settings → Hardware tests) to allow control."))
        });
        let connected = matches!(d.identity, Identity::Confirmed(_)) && d.conflicts.is_empty();
        steps.push(match (&d.identity, d.conflicts.is_empty()) {
            (_, false) => step("connected", "Connected", "fail", format!("{} is running and drives this {what}. Quit it, then Peripheral Studio connects within seconds.", d.conflicts.join(", "))),
            (Identity::Confirmed(m), true) => step("connected", "Connected", "ok", m.clone()),
            (Identity::IdsOnly(_), true) if !authorised => step("connected", "Connected", "wait", "Checked once you allow control.".into()),
            (Identity::IdsOnly(m) | Identity::Deferred(m), true) => step("connected", "Connected", "fail", format!("{m} Retrying every few seconds.")),
            (Identity::Mismatch(m), true) => step("connected", "Connected", "fail", m.clone()),
        });
        let synced = settings.hardware_output.get(&adapter).copied().unwrap_or(false);
        let access = self.check_access(&d, true);
        steps.push(match (&access, synced) {
            (Ok(()), _) => step("synced", "Synchronised", "ok", "Lighting changes are sent to the device.".into()),
            (Err(_), false) => step("synced", "Synchronised", "action", format!("Sync with {what} is off: changes show in the preview only.")),
            (Err(e), true) => step("synced", "Synchronised", "wait", e.clone()),
        });
        let health = self.health.lock().ok().and_then(|h| h.get(device).cloned()).unwrap_or_default();
        let fresh_error = health.last_error.as_ref().filter(|(at, _)| health.last_ok.is_none_or(|ok| *at > ok)).map(|(_, m)| m.clone());
        steps.push(match (&fresh_error, health.last_ok, access.is_ok()) {
            (Some(m), _, _) => step("responding", "Responding", "fail", format!("Communication failure: {m}")),
            (None, Some(at), true) => step("responding", "Responding", "ok", format!(
                "{} Last confirmed {:.0} s ago{}.",
                health.ok_message.clone().unwrap_or_default(),
                at.elapsed().as_secs_f32(),
                if health.confirmed > 0 { format!("; {} commands acknowledged by the device", health.confirmed) } else { String::new() }
            )),
            (None, _, true) => step("responding", "Responding", "wait", "Waiting for the first confirmed command.".into()),
            (None, _, false) => step("responding", "Responding", "wait", "Nothing is sent until the steps above are done.".into()),
        });
        let _ = connected;
        Ok(Diagnostics { device: device.to_string(), steps, notices: d.notices.clone(), confirmed: health.confirmed })
    }

    fn report(&self, device: &str, state: SyncState, message: &str) {
        let backup = self.device(device).ok().and_then(|d| self.backup_of(&d));
        self.emit_status(OutputStatus { device: device.to_string(), state, message: message.to_string(), backup });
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

/// What a profile asks the device to show.
pub fn target_of(p: &LightingProfile) -> (Target, Power) {
    let l = &p.lighting;
    let power = Power { lights_on: l.lights_on, switch_off: l.switch_off };
    if p.adapter != "aula-f75" {
        // No firmware effects: Quick Effects are single software effects.
        let quick = l.hardware.clone().and_then(|v| serde_json::from_value::<QuickLighting>(v).ok());
        let scene = match (l.source, &l.studio, quick) {
            (LightingSource::Studio, Some(scene), _) => scene.clone(),
            (_, _, Some(q)) => q.scene(),
            (_, Some(scene), None) => scene.clone(),
            _ => Scene::default(),
        };
        return (Target::Scene { scene }, power);
    }
    let hw = l.hardware.clone().and_then(|v| serde_json::from_value::<HardwareLighting>(v).ok());
    let target = match (l.source, &l.studio, hw) {
        (LightingSource::Studio, Some(scene), _) => Target::Scene { scene: scene.clone() },
        (_, _, Some(h)) => Target::Native { lighting: h },
        (_, Some(scene), None) => Target::Scene { scene: scene.clone() },
        _ => Target::Native { lighting: HardwareLighting::Off },
    };
    (target, power)
}

/// Quick Effect of a device without firmware effects: one software effect at a brightness.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuickLighting {
    /// Always `"quick"`.
    pub mode: String,
    pub effect: ps_rgb::Effect,
    #[serde(default = "one")]
    pub brightness: f32,
}

fn one() -> f32 {
    1.0
}

impl QuickLighting {
    pub fn scene(&self) -> Scene {
        if self.mode != "quick" {
            return Scene::default();
        }
        Scene {
            layers: vec![ps_rgb::Layer {
                id: "quick".into(),
                name: "Quick effect".into(),
                visible: true,
                opacity: 1.0,
                blend: ps_rgb::BlendMode::Normal,
                effect: self.effect.clone(),
                mask: None,
                group: None,
            }],
            brightness: self.brightness.clamp(0.0, 1.0),
            ..Scene::default()
        }
    }
}

/// The target with the lighting switched off when `dark`: streamed scenes go black without any
/// stored write; firmware effects switch to the firmware's Off.
fn effective(t: &Target, dark: bool) -> Target {
    match (t, dark) {
        (_, false) => t.clone(),
        (Target::Scene { .. }, true) => Target::Scene { scene: Scene::default() },
        (Target::Native { .. }, true) => Target::Native { lighting: HardwareLighting::Off },
    }
}

/// The target as the keyboard should receive it. Streamed scenes are calibrated frame by frame.
fn calibrated(t: &Target, cal: &Corrector) -> Target {
    match t {
        Target::Native { lighting } => Target::Native { lighting: calibrate_native(lighting, cal) },
        Target::Scene { .. } => t.clone(),
    }
}

/// Calibrates the colours of a firmware lighting state where the firmware takes them as plain
/// RGB values:
///
/// * per-key table (Self-define): every key, fully;
/// * effects with a chosen colour (palette slot 0..6): the palette, so the effect's base colours
///   are corrected. Brightness steps, fades and blends are still computed by the firmware;
/// * "Colourful" mode and effects without a colour choice: unchanged, because the firmware picks
///   those colours itself and Peripheral Studio cannot reach them.
pub fn calibrate_native(h: &HardwareLighting, cal: &Corrector) -> HardwareLighting {
    if cal.is_identity() {
        return h.clone();
    }
    match h {
        HardwareLighting::PerKey { colors } => HardwareLighting::PerKey { colors: colors.iter().map(|(s, c)| (*s, cal.apply_rgb(*c))).collect() },
        HardwareLighting::Effect { effect, brightness, speed, colour, palette } => {
            let chosen = p::effect(*effect).is_some_and(|i| i.colour) && *colour != p::COLOURFUL;
            let palette = if chosen { palette.iter().map(|c| cal.apply_rgb(*c)).collect() } else { palette.clone() };
            HardwareLighting::Effect { effect: *effect, brightness: *brightness, speed: *speed, colour: *colour, palette }
        }
        HardwareLighting::Off => HardwareLighting::Off,
    }
}

/// Writes a native lighting state with the official app's sequence, touching only tables that
/// differ from what the keyboard already holds.
pub fn apply_native(dev: &mut AnyF75, lighting: &HardwareLighting) -> ps_core::Result<()> {
    match lighting {
        HardwareLighting::Off => {
            dev.update_led(|b| b.set_effect(p::EFFECT_OFF))?;
        }
        HardwareLighting::Effect { effect, brightness, speed, colour, palette } => {
            let id = *effect;
            // Palette first: the effect then starts with the right colours.
            let mut pal = dev.read_palette()?;
            let before = pal.clone();
            for (slot, c) in palette.iter().enumerate() {
                pal.set(id, slot, *c);
            }
            if pal != before {
                dev.write_palette(&pal)?;
            }
            dev.update_led(|b| {
                b.set_effect(id);
                b.set_brightness(id, *brightness);
                b.set_speed(id, *speed);
                b.set_colour(id, *colour);
            })?;
        }
        HardwareLighting::PerKey { colors } => {
            let table = HardwareLighting::per_key_table(colors);
            if dev.read_per_key()? != table {
                dev.write_per_key(&table)?;
            }
            dev.update_led(|b| b.set_effect(p::EFFECT_SELF_DEFINE))?;
        }
    }
    Ok(())
}

/// Shared state between a controller and its output thread.
struct Output {
    stop: AtomicBool,
    /// Per-key colours were stored on request: leave Self-define selected when streaming ends.
    keep_self_define: AtomicBool,
    recheck: AtomicBool,
    dark: AtomicBool,
    /// The window shows this device (kept so that a restarted session carries on with it).
    preview: AtomicBool,
    version: AtomicU64,
    state: Mutex<(Instant, Option<Target>)>,
    frame: Mutex<Option<Vec<Rgb>>>,
    /// Signalled with every pushed frame: output threads sleep on it instead of polling.
    frame_ready: std::sync::Condvar,
    /// Counts pushed frames, so a streaming device sends each rendered frame exactly once.
    frame_seq: AtomicU64,
    /// Single-zone white keyboard: the level the keyboard last confirmed (read back after a
    /// write, or seen after an Fn-key change); 255 = not known yet.
    hw_level: AtomicU8,
    /// Single-zone white keyboard with an Ambient layer: the last measurement (live view).
    mono: Mutex<Option<MonoStatus>>,
    /// Live link numbers for Settings › Diagnostics (counters only: no colours, no input).
    link: Mutex<Link>,
    /// The pace the device actually takes frames at, in µs (0 = its nominal pace): the
    /// controller renders no faster, so every frame shown is one even step further on.
    pace_us: AtomicU64,
}

/// What reaching one device costs, measured on its output thread.
#[derive(Debug, Default)]
struct Link {
    nominal_ms: f32,
    /// The driver refuses early frames instead of sleeping, so a write's duration is its
    /// transaction time and may set the render pace. The F75 family paces inside the write.
    adaptive: bool,
    sent: u64,
    unchanged: u64,
    /// Rendered frames replaced by a newer one before the device could take them. Expected
    /// whenever rendering is faster than the device; only the newest frame is ever kept.
    superseded: u64,
    failed: u64,
    write_ewma_ms: f32,
    write_peak_ms: f32,
    last_ok: Option<Instant>,
    last_error: Option<(Instant, String)>,
    /// Frame start times of the last two seconds, for the delivered rate.
    recent: std::collections::VecDeque<Instant>,
    last_start: Option<Instant>,
    gap_ewma_ms: f32,
}

/// [`Link`] as shown in Settings › Diagnostics.
#[derive(Debug, Clone, Serialize)]
pub struct LinkStatus {
    pub device: String,
    /// The pace the protocol allows (ms per frame).
    pub nominal_ms: f32,
    /// The pace frames are rendered at now: the nominal pace, or slower if writes take longer.
    pub render_ms: f32,
    /// Frames that reached the device per second over the last two seconds.
    pub fps: f32,
    pub sent: u64,
    pub unchanged: u64,
    pub superseded: u64,
    pub failed: u64,
    pub write_ms: f32,
    pub write_peak_ms: f32,
    pub gap_ms: f32,
    /// Milliseconds since the last successful write.
    pub last_ok_ms: Option<u64>,
    pub last_error: Option<String>,
    /// Frames waiting to be sent: always 0 or 1 (only the newest frame is kept).
    pub queue: u8,
}

/// Live numbers of screen-controlled brightness on a single-zone white keyboard.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct MonoStatus {
    /// Share of white or near-white content on the selected display, 0..1.
    pub coverage: f32,
    /// Perceived brightness of the display, 0..1.
    pub luminance: f32,
    /// Logical brightness the current frame asks for (before smoothing), 0..1.
    pub target: f32,
    /// Logical brightness after smoothing, 0..1.
    pub logical: f32,
    /// What is handed to the level stage (after the brightness response curve), 0..1.
    pub requested: f32,
    /// Hardware level chosen for it (0..levels-1).
    pub level: u8,
    pub levels: u8,
    /// Level the keyboard last confirmed, if known.
    pub hardware: Option<u8>,
}

impl Output {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            stop: AtomicBool::new(false),
            keep_self_define: AtomicBool::new(false),
            recheck: AtomicBool::new(true),
            dark: AtomicBool::new(false),
            preview: AtomicBool::new(false),
            version: AtomicU64::new(0),
            state: Mutex::new((Instant::now(), None)),
            frame: Mutex::new(None),
            frame_ready: std::sync::Condvar::new(),
            frame_seq: AtomicU64::new(0),
            hw_level: AtomicU8::new(u8::MAX),
            mono: Mutex::new(None),
            link: Mutex::new(Link::default()),
            pace_us: AtomicU64::new(0),
        })
    }

    /// A frame reached the device: `started` when its write began, `seq` its number, `prev` the
    /// number of the frame sent before it.
    fn link_sent(&self, started: Instant, seq: u64, prev: u64) {
        let write = started.elapsed().as_secs_f32() * 1000.0;
        let Ok(mut l) = self.link.lock() else { return };
        l.sent += 1;
        if prev > 0 && seq > prev + 1 {
            l.superseded += seq - prev - 1;
        }
        l.write_ewma_ms = if l.write_ewma_ms == 0.0 { write } else { l.write_ewma_ms * 0.8 + write * 0.2 };
        l.write_peak_ms = (l.write_peak_ms * 0.98).max(write);
        if let Some(prev) = l.last_start {
            let gap = (started - prev).as_secs_f32() * 1000.0;
            if gap < 1000.0 {
                l.gap_ewma_ms = if l.gap_ewma_ms == 0.0 { gap } else { l.gap_ewma_ms * 0.8 + gap * 0.2 };
            }
        }
        l.last_start = Some(started);
        l.last_ok = Some(Instant::now());
        l.recent.push_back(started);
        while l.recent.front().is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
            l.recent.pop_front();
        }
        // Writes that take longer than the nominal frame time set the render pace (2 ms margin,
        // so a frame is always ready when the device is).
        let pace = if l.adaptive && l.write_ewma_ms > l.nominal_ms { ((l.write_ewma_ms + 2.0) * 1000.0) as u64 } else { 0 };
        self.pace_us.store(pace, Ordering::Relaxed);
    }

    fn link_unchanged(&self, seq: u64, prev: u64) {
        if let Ok(mut l) = self.link.lock() {
            l.unchanged += 1;
            if prev > 0 && seq > prev + 1 {
                l.superseded += seq - prev - 1;
            }
            l.last_ok = Some(Instant::now());
        }
    }

    fn link_failed(&self, why: &str) {
        if let Ok(mut l) = self.link.lock() {
            l.failed += 1;
            l.last_error = Some((Instant::now(), why.to_string()));
        }
    }

    fn pace(&self, nominal: Duration) -> Duration {
        nominal.max(Duration::from_micros(self.pace_us.load(Ordering::Relaxed)))
    }

    fn link_status(&self, device: &str) -> Option<LinkStatus> {
        let l = self.link.lock().ok()?;
        if l.sent == 0 && l.failed == 0 && l.unchanged == 0 {
            return None;
        }
        let fps = l.recent.iter().filter(|t| t.elapsed() <= Duration::from_secs(2)).count() as f32 / 2.0;
        let nominal = Duration::from_secs_f32(l.nominal_ms / 1000.0);
        Some(LinkStatus {
            device: device.to_string(),
            nominal_ms: l.nominal_ms,
            render_ms: self.pace(nominal).as_secs_f32() * 1000.0,
            fps,
            sent: l.sent,
            unchanged: l.unchanged,
            superseded: l.superseded,
            failed: l.failed,
            write_ms: l.write_ewma_ms,
            write_peak_ms: l.write_peak_ms,
            gap_ms: l.gap_ewma_ms,
            last_ok_ms: l.last_ok.map(|t| t.elapsed().as_millis() as u64),
            last_error: l.last_error.as_ref().filter(|(t, _)| t.elapsed() < Duration::from_secs(60)).map(|(_, e)| e.clone()),
            queue: u8::from(self.seq() > 0 && l.last_ok.is_none()),
        })
    }

    fn set_target(&self, t: Target) {
        if let Ok(mut s) = self.state.lock() {
            if s.1.as_ref() == Some(&t) {
                return;
            }
            *s = (Instant::now(), Some(t));
            self.version.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn snapshot(&self) -> (u64, Instant, Option<Target>) {
        let s = self.state.lock().expect("output state");
        (self.version.load(Ordering::Relaxed), s.0, s.1.clone())
    }

    fn push(&self, frame: Vec<Rgb>) {
        if let Ok(mut f) = self.frame.lock() {
            *f = Some(frame);
            self.frame_seq.fetch_add(1, Ordering::Release);
        }
        self.frame_ready.notify_all();
    }

    /// Sleeps until a frame newer than `seen` is pushed, or `max` passes (so stop requests and
    /// setting changes are still noticed). Replaces a 1 ms polling loop: ~1000 wake-ups a second
    /// per device while waiting for frames rendered every 23–50 ms.
    fn wait_newer(&self, seen: u64, max: Duration) {
        let Ok(mut g) = self.frame.lock() else { return };
        let until = Instant::now() + max;
        while self.seq() == seen && !self.stop.load(Ordering::Relaxed) {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            match self.frame_ready.wait_timeout(g, left) {
                Ok((ng, _)) => g = ng,
                Err(_) => return,
            }
        }
    }

    fn seq(&self) -> u64 {
        self.frame_seq.load(Ordering::Acquire)
    }

    /// The most recent frame (kept, so it is re-sent until a newer one arrives).
    fn latest(&self) -> Option<Vec<Rgb>> {
        self.frame.lock().ok().and_then(|f| f.clone())
    }
}

/// Releases a device's calibration hold on the screen capture when its session ends.
struct HoldGuard(Arc<CaptureHub>, String);

impl Drop for HoldGuard {
    fn drop(&mut self) {
        self.0.hold(&self.1, false);
    }
}

/// The colour stages after rendering, for devices with RGB zones. Returns the frame for the
/// device and the frame for the preview (the intended colours).
///
/// Per slot:
/// 1. the rendered effect (already at the user's brightness, applied by the engine);
/// 2. test colours and the Caps Lock indicator replace it (they are requested colours);
/// 3. standard colour calibration;
/// 4. adaptive hardware compensation, **only** on the slots the compensator covers (the zones
///    the owner selected). Every other slot skips this stage entirely.
///
/// The comparison modes of the calibration tools act only on the compensated slots, so the other
/// zones keep their normal output while the owner compares.
pub(crate) fn finish_frame(
    mut colors: Vec<Rgb>,
    caps: Option<(usize, Rgb)>,
    zone_test: Option<&ZoneTest>,
    cal: &Corrector,
    adapt: &Compensator,
    compare: CompareMode,
) -> (Vec<Rgb>, Vec<Rgb>) {
    if let Some((slot, c)) = caps
        && let Some(px) = colors.get_mut(slot)
    {
        *px = c;
    }
    if let Some(zt) = zone_test {
        for (i, px) in colors.iter_mut().enumerate() {
            if zt.slots.iter().any(|s| *s as usize == i) {
                *px = zt.color;
            } else if let Some(o) = zt.others {
                *px = o;
            }
        }
    }
    let mut device = colors.clone();
    for (i, px) in device.iter_mut().enumerate() {
        let covered = adapt.covers(i);
        let c = if covered && compare == CompareMode::Original { *px } else { cal.apply_rgb(*px) };
        *px = if covered && compare == CompareMode::Adaptive { adapt.apply_slot(i, c) } else { c };
    }
    (device, colors)
}

/// The ASUS keyboard breathes smoothly in firmware (G-Helper's and Armoury Crate's Breathe mode),
/// while stepping through its four levels in software looks stepped. A scene that is one visible
/// Breathing layer on the device alone (not a desk scene, which shares one clock across devices)
/// therefore uses the firmware mode: returns the peak brightness 0..1 and the speed. Measured on
/// the FA401WV: Slow is smooth; Normal already looks stepped, so speeds below 0.8 use Slow.
fn asus_breathe(scene: &Scene) -> Option<(f32, asus_tuf_a14::acpi::Speed)> {
    use asus_tuf_a14::acpi::Speed;
    if scene.placement.is_some() {
        return None;
    }
    let mut shown = scene.layers.iter().filter(|l| scene.shown(l) && l.opacity > 0.0);
    let (Some(l), None) = (shown.next(), shown.next()) else { return None };
    let ps_rgb::Effect::Breathing { colors, speed } = &l.effect else { return None };
    let peak = colors.iter().map(|c| c.r.max(c.g).max(c.b)).max().unwrap_or(255);
    let peak = f32::from(peak) / 255.0 * l.opacity.clamp(0.0, 1.0) * scene.brightness.clamp(0.0, 1.0);
    Some((peak, if *speed < 0.8 { Speed::Slow } else if *speed < 0.95 { Speed::Normal } else { Speed::Fast }))
}

/// Timing samples for one output path, logged every 5 s at debug level
/// (`RUST_LOG=peripheral_studio=debug`): median, 95th percentile and maximum, in ms.
struct Timing {
    what: &'static str,
    device: String,
    samples: Vec<f32>,
    since: Instant,
}

impl Timing {
    fn new(what: &'static str, device: &str) -> Self {
        Self { what, device: device.to_string(), samples: Vec::new(), since: Instant::now() }
    }

    fn add(&mut self, d: Duration) {
        if !log::log_enabled!(log::Level::Debug) {
            return;
        }
        self.samples.push(d.as_secs_f32() * 1000.0);
        if self.since.elapsed() >= Duration::from_secs(5) {
            let v = &mut self.samples;
            v.sort_by(f32::total_cmp);
            let at = |q: f32| v[((v.len() - 1) as f32 * q) as usize];
            log::debug!("timing {} {}: n={} median {:.1} p95 {:.1} max {:.1} ms", self.device, self.what, v.len(), at(0.5), at(0.95), at(1.0));
            v.clear();
            self.since = Instant::now();
        }
    }
}

/// Idle and display-off detection for the SWITCH OFF LIGHTING rules.
#[derive(Default)]
struct Idle;

impl Idle {
    fn dark(&self, rules: &SwitchOff, on_battery: bool) -> bool {
        let idle = idle_seconds();
        (rules.idle && idle >= u64::from(rules.idle_minutes.clamp(1, 15)) * 60)
            || (rules.battery && on_battery && idle >= u64::from(rules.battery_idle_minutes.clamp(1, 15)) * 60)
            || (rules.display_off && crate::keyinput::display_off())
    }
}

/// Power source, checked at most once a second.
#[derive(Default)]
struct BatteryWatch {
    at: Option<Instant>,
    on: bool,
}

impl BatteryWatch {
    fn on_battery(&mut self) -> bool {
        if self.at.is_none_or(|a| a.elapsed() > Duration::from_secs(1)) {
            self.at = Some(Instant::now());
            self.on = asus_tuf_a14::system::on_battery().unwrap_or(false);
        }
        self.on
    }
}

#[cfg(windows)]
fn idle_seconds() -> u64 {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: plain Win32 calls with a correctly sized struct.
    let ok = unsafe { GetLastInputInfo(&mut info) };
    if ok == 0 {
        return 0;
    }
    let now = unsafe { GetTickCount() };
    u64::from(now.wrapping_sub(info.dwTime)) / 1000
}

#[cfg(not(windows))]
fn idle_seconds() -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warm() -> Corrector {
        let mut c = Calibration::default();
        c.white.blue = 0.5;
        c.compile()
    }

    /// Every effect type, rendered on the Naga Pro's three zones over a few seconds.
    fn naga_frames() -> Vec<Vec<Rgb>> {
        use ps_rgb::effects::{AudioParams, Direction, Keyframes, Rotation};
        use ps_rgb::{BlendMode, Effect, Layer};
        let c = vec![Rgb::new(255, 40, 0), Rgb::new(0, 255, 200), Rgb::WHITE];
        let effects = vec![
            Effect::Static { color: Rgb::new(255, 0, 255) },
            Effect::Breathing { colors: c.clone(), speed: 0.8 },
            Effect::Spectrum { speed: 0.8 },
            Effect::Wave { colors: c.clone(), speed: 0.8, direction: Direction::Right, width: 0.5 },
            Effect::Gradient { colors: c.clone(), direction: Direction::Right },
            Effect::Reactive { color: Rgb::new(255, 255, 0), duration: 2.0 },
            Effect::Ripple { color: Rgb::new(0, 255, 0), speed: 0.8, width: 0.4 },
            Effect::Starlight { colors: c.clone(), density: 0.8, speed: 0.8 },
            Effect::Fire { speed: 0.8, intensity: 1.0 },
            Effect::Wheel { colors: c.clone(), speed: 0.8, rotation: Rotation::default() },
            Effect::Rain { colors: c.clone(), speed: 0.8, density: 0.8 },
            Effect::Snake { colors: c.clone(), speed: 0.8, length: 0.5 },
            Effect::Paint { colors: [(0u16, Rgb::WHITE), (1, Rgb::new(255, 0, 0)), (2, Rgb::new(0, 0, 255))].into_iter().collect() },
            Effect::Keyframes(Keyframes::default()),
            Effect::Audio(AudioParams::default()),
        ];
        let layout = razer_naga_pro::layout();
        let mut out = Vec::new();
        for e in effects {
            let mut engine = Engine::new(&layout);
            engine.set_audio(0.7);
            for slot in 0..3 {
                engine.hit(slot, 0.0);
            }
            let scene = Scene {
                layers: vec![Layer { id: "x".into(), name: "x".into(), visible: true, opacity: 1.0, blend: BlendMode::Normal, effect: e, mask: None, group: None }],
                brightness: 0.9,
                ..Scene::default()
            };
            for i in 0..12 {
                out.push(engine.render(&scene, i as f32 * 0.35));
            }
        }
        // Ambient Awareness and Chroma Studio output arrive as the same rendered frames; a few
        // screen-like colours stand in for them.
        out.push(vec![Rgb::new(250, 250, 250), Rgb::new(30, 90, 200), Rgb::new(255, 128, 0)]);
        out
    }

    fn side_panel(limit: f32) -> Compensator {
        let mut z = ps_rgb::ZoneCalibration::new(razer_naga_pro::protocol::LED_SIDE as u16);
        for p in &mut z.points {
            p.max = limit;
        }
        SidePanelProfile { zones: vec![z], ..SidePanelProfile::default() }.compile()
    }

    #[test]
    fn adaptive_compensation_reaches_only_the_selected_zone_in_every_effect() {
        let cal = warm();
        let adapt = side_panel(0.3);
        let side = razer_naga_pro::protocol::LED_SIDE;
        let mut limited = 0;
        for frame in naga_frames() {
            let (dev, preview) = finish_frame(frame.clone(), None, None, &cal, &adapt, CompareMode::Adaptive);
            assert_eq!(preview, frame, "the preview keeps the intended colours");
            for (i, (d, f)) in dev.iter().zip(&frame).enumerate() {
                let normal = cal.apply_rgb(*f);
                if i == side {
                    assert!(d.r <= normal.r && d.g <= normal.g && d.b <= normal.b, "never brighter: {f:?} → {d:?}");
                    assert!(d.r.max(d.g).max(d.b) <= 77, "limited to 30 %: {d:?}");
                    limited += usize::from(*d != normal);
                } else {
                    assert_eq!(*d, normal, "zone {i} unaffected: calibration only");
                }
            }
        }
        assert!(limited > 10, "the side panel was actually limited");
    }

    #[test]
    fn no_zone_selected_means_calibration_only_everywhere() {
        let cal = warm();
        let none = SidePanelProfile::default().compile();
        for frame in naga_frames() {
            let (dev, _) = finish_frame(frame.clone(), None, None, &cal, &none, CompareMode::Adaptive);
            assert_eq!(dev, frame.iter().map(|c| cal.apply_rgb(*c)).collect::<Vec<_>>());
        }
    }

    #[test]
    fn compare_modes_and_tests_affect_only_the_compensated_zone() {
        let cal = warm();
        let adapt = side_panel(0.3);
        let frame = vec![Rgb::WHITE; 3];
        let (orig, _) = finish_frame(frame.clone(), None, None, &cal, &adapt, CompareMode::Original);
        assert_eq!(orig[2], Rgb::WHITE, "side panel: no correction at all");
        assert_eq!((orig[0], orig[1]), (cal.apply_rgb(Rgb::WHITE), cal.apply_rgb(Rgb::WHITE)), "wheel and logo keep their calibration");
        let (calibrated, _) = finish_frame(frame.clone(), None, None, &cal, &adapt, CompareMode::Calibrated);
        assert_eq!(calibrated, vec![cal.apply_rgb(Rgb::WHITE); 3]);
        // A spectrum-test colour on the side panel: the other zones keep their lighting.
        let zt = ZoneTest { slots: vec![2], color: Rgb::new(0, 255, 0), others: None };
        let (dev, prev) = finish_frame(vec![Rgb::new(10, 20, 30); 3], None, Some(&zt), &cal, &adapt, CompareMode::Adaptive);
        assert_eq!((prev[0], prev[1], prev[2]), (Rgb::new(10, 20, 30), Rgb::new(10, 20, 30), Rgb::new(0, 255, 0)));
        assert_eq!(dev[0], cal.apply_rgb(Rgb::new(10, 20, 30)));
        // Zone identification: only the zone being identified is lit.
        let id = ZoneTest { slots: vec![1], color: Rgb::new(64, 64, 64), others: Some(Rgb::BLACK) };
        let (dev, _) = finish_frame(vec![Rgb::WHITE; 3], None, Some(&id), &Corrector::default(), &Compensator::default(), CompareMode::Adaptive);
        assert_eq!(dev, vec![Rgb::BLACK, Rgb::new(64, 64, 64), Rgb::BLACK]);
    }

    #[test]
    fn native_calibration_covers_only_colours_the_firmware_takes_as_rgb() {
        let k = warm();
        let pal = vec![Rgb::WHITE; 7];
        // Breathing (colour choice) with palette slot 0: palette corrected.
        let h = HardwareLighting::Effect { effect: 2, brightness: 9, speed: 2, colour: 0, palette: pal.clone() };
        let HardwareLighting::Effect { palette, brightness, .. } = calibrate_native(&h, &k) else { panic!() };
        assert_eq!(palette[0], Rgb::new(255, 255, 128));
        assert_eq!(brightness, 9, "firmware settings untouched");
        // Colourful mode and rainbow effects: unchanged.
        let h = HardwareLighting::Effect { effect: 2, brightness: 9, speed: 2, colour: p::COLOURFUL, palette: pal.clone() };
        assert_eq!(calibrate_native(&h, &k), h);
        let h = HardwareLighting::Effect { effect: 3, brightness: 9, speed: 2, colour: 0, palette: pal };
        assert_eq!(calibrate_native(&h, &k), h);
        // Per-key: every key.
        let h = HardwareLighting::PerKey { colors: [(5u16, Rgb::WHITE)].into_iter().collect() };
        let HardwareLighting::PerKey { colors } = calibrate_native(&h, &k) else { panic!() };
        assert_eq!(colors[&5], Rgb::new(255, 255, 128));
        // No calibration: identical.
        let h = HardwareLighting::PerKey { colors: [(5u16, Rgb::WHITE)].into_iter().collect() };
        assert_eq!(calibrate_native(&h, &Corrector::default()), h);
        assert_eq!(calibrate_native(&HardwareLighting::Off, &k), HardwareLighting::Off);
    }

    #[test]
    fn quick_effects_of_software_devices_become_scenes() {
        let mut p = LightingProfile { id: "a".into(), name: "A".into(), adapter: razer_naga_pro::ADAPTER.into(), modified: 0, lighting: Default::default() };
        p.lighting.hardware = Some(serde_json::json!({"mode": "quick", "effect": {"type": "static", "color": "#ff0000"}, "brightness": 0.5}));
        let (t, _) = target_of(&p);
        let Target::Scene { scene } = t else { panic!("scene expected") };
        assert_eq!(scene.layers.len(), 1);
        assert_eq!(scene.brightness, 0.5);
        // An F75 hardware block on a mouse profile is never sent as a native target.
        p.lighting.hardware = Some(serde_json::json!({"mode": "off"}));
        assert!(matches!(target_of(&p).0, Target::Scene { .. }));
    }

    #[test]
    fn scene_targets_pass_through_unchanged() {
        let t = Target::Scene { scene: Scene::default() };
        assert_eq!(calibrated(&t, &warm()), t);
    }

    /// Settings written by an earlier version keep every choice, and a later version's extra
    /// permission (a wireless receiver) survives a round trip.
    #[test]
    fn settings_of_earlier_versions_keep_every_choice() {
        let old = r##"{"hardware_output":{"aula-f75":true,"razer-naga-pro":true,"asus-tuf-a14":false},"permitted":["razer-naga-pro","asus-tuf-a14"],"naga_side_plate":"twelve","caps_indicator":{"enabled":true,"color":"#00ff80","brightness":0.4},"chosen_models":{"0C45:800A":"aula-f108-pro"}}"##;
        let plate = serde_json::to_value(razer_naga_pro::SidePlate::default()).unwrap();
        let mut v: serde_json::Value = serde_json::from_str(old).unwrap();
        v["naga_side_plate"] = plate;
        let s: Settings = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(s.hardware_output.get("aula-f75"), Some(&true));
        assert_eq!(s.permitted, ["razer-naga-pro", "asus-tuf-a14"]);
        assert_eq!((s.caps_indicator.color, s.caps_indicator.brightness), (Rgb::new(0, 255, 128), 0.4));
        let again = serde_json::to_value(&s).unwrap();
        for k in ["hardware_output", "permitted", "naga_side_plate", "chosen_models"] {
            assert_eq!(again[k], v[k], "{k}");
        }
        // The oldest files have only the output switches.
        let first: Settings = serde_json::from_str(r#"{"hardware_output":{"aula-f75":true}}"#).unwrap();
        assert!(first.permitted.is_empty() && first.caps_indicator.enabled);
    }

    /// Nothing experimental is allowed by default, and the verified devices stay reachable.
    #[test]
    fn verified_devices_need_no_experimental_switch() {
        for a in ["aula-f75", razer_naga_pro::ADAPTER, asus_tuf_a14::ADAPTER] {
            assert!(is_lighting_adapter(a), "{a}");
            assert!(!ps_drivers::is_direct(a) && !ps_drivers::lamparray::is_adapter(a));
        }
        assert!(!needs_permission("aula-f75"));
        assert!(needs_permission(razer_naga_pro::ADAPTER) && needs_permission(asus_tuf_a14::ADAPTER));
        assert!(Settings::default().permitted.is_empty() && Settings::default().hardware_output.is_empty());
    }
}

#[cfg(test)]
#[path = "lighting_tests.rs"]
mod output_tests;
