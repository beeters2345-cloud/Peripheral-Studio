//! The real output loops against simulated devices.
//!
//! Everything from `set_target` to the bytes a driver writes is the code the app runs; only the
//! last step (the USB transport or the ACPI driver) is simulated, with faults on request. That
//! proves how Peripheral Studio behaves, never how a real device does.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use asus_tuf_a14::sim::SimAcpi;
use aula_f75::protocol::{self as p, cmd};
use aula_f75::sim::SimKeyboard;
use ps_core::{Capabilities, Connection, DeviceInfo, DeviceKind, Error, Identity, Result, Rgb};
use ps_hid::mock::Mock;
use ps_rgb::{Color, Effect, Layer, Scene, ScreenFrame};
use razer_naga_pro::sim::SimNaga;

use super::*;
use crate::host::Host;

const NAGA: &str = razer_naga_pro::ADAPTER;
const ASUS: &str = asus_tuf_a14::ADAPTER;

/// Faults of one simulated device.
#[derive(Default)]
struct Faults {
    unplugged: bool,
    /// Calls that succeed before one fails.
    fail_after: Option<u32>,
    /// Every read returns nonsense.
    garble: bool,
    /// How long each call takes.
    delay: Duration,
}

/// A simulated device behind any driver's transport.
struct Wire<T> {
    dev: Arc<Mutex<T>>,
    faults: Arc<Mutex<Faults>>,
    /// Transports open on this device now, and the most there ever were.
    open: Arc<(AtomicI32, AtomicI32)>,
}

impl<T> Wire<T> {
    fn new(dev: &Arc<Mutex<T>>, l: &Line) -> Self {
        let n = l.open.0.fetch_add(1, Ordering::SeqCst) + 1;
        l.open.1.fetch_max(n, Ordering::SeqCst);
        Self { dev: dev.clone(), faults: l.faults.clone(), open: l.open.clone() }
    }
    fn call<R>(&self, f: impl FnOnce(&mut T) -> Result<R>) -> Result<R> {
        let delay = self.faults.lock().unwrap().delay;
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        let mut g = self.faults.lock().unwrap();
        if g.unplugged {
            return Err(Error::Hid("device not connected".into()));
        }
        match &mut g.fail_after {
            Some(0) => {
                g.fail_after = None;
                return Err(Error::Hid("transfer failed".into()));
            }
            Some(n) => *n -= 1,
            None => {}
        }
        drop(g);
        f(&mut self.dev.lock().unwrap())
    }
    fn garble(&self, buf: &mut [u8]) {
        if self.faults.lock().unwrap().garble {
            buf.iter_mut().skip(1).for_each(|b| *b ^= 0x5A);
        }
    }
}

impl<T> Drop for Wire<T> {
    fn drop(&mut self) {
        self.open.0.fetch_sub(1, Ordering::SeqCst);
    }
}

macro_rules! reports {
    ($t:ty, $d:ty) => {
        impl $t for Wire<$d> {
            fn set_feature(&mut self, r: &[u8]) -> Result<()> {
                self.call(|d| d.set_feature(r))
            }
            fn get_feature(&mut self, b: &mut [u8]) -> Result<usize> {
                let n = self.call(|d| d.get_feature(b))?;
                self.garble(b);
                Ok(n)
            }
        }
    };
}
reports!(aula_f75::device::FeatureIo, SimKeyboard);
reports!(razer_naga_pro::Io, SimNaga);

impl asus_tuf_a14::acpi::Acpi for Wire<SimAcpi> {
    fn call(&mut self, m: u32, a: &[u8]) -> Result<u32> {
        Wire::call(self, |d| d.call(m, a))
    }
}

/// The connection of one simulated device.
#[derive(Clone, Default)]
struct Line {
    faults: Arc<Mutex<Faults>>,
    open: Arc<(AtomicI32, AtomicI32)>,
    opened: Arc<AtomicU32>,
}

impl Line {
    fn set(&self, f: impl FnOnce(&mut Faults)) {
        f(&mut self.faults.lock().unwrap());
    }
}

#[derive(Clone)]
enum Sim {
    F75(Arc<Mutex<SimKeyboard>>),
    Naga(Arc<Mutex<SimNaga>>),
    Asus(Arc<Mutex<SimAcpi>>),
    Direct(Mock),
}

struct Rig {
    svc: Arc<Lighting>,
    devices: SharedDevices,
    hub: Arc<CaptureHub>,
    sims: Arc<Mutex<HashMap<String, (Sim, Line)>>>,
    frames: Arc<Mutex<HashMap<String, Vec<Rgb>>>>,
    root: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.svc.stop_all();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn info(id: &str, adapter: &str, layout: ps_core::Layout, kind: DeviceKind, lighting: LightingModel) -> DeviceInfo {
    DeviceInfo {
        id: id.into(),
        adapter: Some(adapter.into()),
        name: adapter.into(),
        vendor: "Simulated".into(),
        kind,
        connection: Connection::Wired,
        vid: 0,
        pid: 0,
        firmware: None,
        identity: Identity::Confirmed("simulated".into()),
        battery: None,
        interfaces: 1,
        conflicts: Vec::new(),
        notices: Vec::new(),
        capabilities: Capabilities { pages: Vec::new(), features: Vec::new() },
        layout: Some(layout),
        lighting: Some(lighting),
        definition: Some(adapter.into()),
        alternatives: Vec::new(),
        support: Default::default(),
        serial: None,
        twin: None,
        unit: None,
        physical: None,
        standby: Vec::new(),
    }
}

impl Rig {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!("ps-output-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&root).unwrap();
        let sims: Arc<Mutex<HashMap<String, (Sim, Line)>>> = Arc::default();
        let frames: Arc<Mutex<HashMap<String, Vec<Rgb>>>> = Arc::default();
        let find = {
            let sims = sims.clone();
            move |id: &str| {
                let (s, l) = sims.lock().unwrap().get(id).cloned().ok_or_else(|| Error::Hid("no such device".into()))?;
                l.opened.fetch_add(1, Ordering::SeqCst);
                if l.faults.lock().unwrap().unplugged { Err(Error::Hid("device not connected".into())) } else { Ok((s, l)) }
            }
        };
        let (f1, f2, f3, fr) = (find.clone(), find.clone(), find, frames.clone());
        let host = Host {
            emit: Box::new(move |e| {
                if let Event::Frame(f) = e {
                    fr.lock().unwrap().insert(f.device, f.colors);
                }
            }),
            f75: Box::new(move |d| match f1(&d.id)? {
                (Sim::F75(k), l) => aula_f75::F75::open_verified(Box::new(Wire::new(&k, &l)) as Box<dyn aula_f75::device::FeatureIo>, aula_f75::device::Timing::instant()),
                _ => panic!("the F75 driver was opened on another device"),
            }),
            frames: Box::new(move |d, o| match f2(&d.id)? {
                (Sim::Naga(n), l) => {
                    let mut n = razer_naga_pro::Naga::new(Wire::new(&n, &l), razer_naga_pro::Timing { reply_wait: Duration::ZERO, ..Default::default() });
                    n.firmware()?;
                    Ok(ps_drivers::existing::naga(n, o.naga_side_lit, ps_hid::bus(&d.id)))
                }
                (Sim::Direct(m), _) => Ok(Box::new(ps_drivers::direct::Direct::new(ps_devices::get(d.adapter.as_deref().unwrap()).unwrap(), d.connection, Box::new(m))?)),
                _ => panic!("a frame driver was opened on another device"),
            }),
            asus: Box::new(move || match f3(asus_tuf_a14::DEVICE_ID)? {
                (Sim::Asus(a), l) => Ok(Box::new(Wire::new(&a, &l))),
                _ => unreachable!(),
            }),
            auto_restore: Box::new(|| true),
            profiles: root.join("profiles"),
            root: root.clone(),
        };
        let hub = CaptureHub::new();
        let devices = SharedDevices::default();
        let svc = Lighting::new(host, devices.clone(), hub.clone());
        // The developer's own Caps Lock key must not colour a test frame.
        svc.set_caps_indicator(CapsIndicator { enabled: false, ..Default::default() }).unwrap();
        Self { svc, devices, hub, sims, frames, root }
    }

    fn add(&self, d: DeviceInfo, sim: Sim) -> Line {
        let l = Line::default();
        self.sims.lock().unwrap().insert(d.id.clone(), (sim, l.clone()));
        let a = d.adapter.clone().unwrap();
        self.devices.lock().unwrap().push(d);
        self.svc.set_hardware_output(&a, true).unwrap();
        self.svc.devices_changed();
        l
    }
    fn naga(&self, id: &str) -> (Arc<Mutex<SimNaga>>, Line) {
        let s = Arc::new(Mutex::new(SimNaga::default()));
        let l = self.add(info(id, NAGA, razer_naga_pro::layout(), DeviceKind::Mouse, LightingModel::ZoneRgb), Sim::Naga(s.clone()));
        (s, l)
    }
    /// An F75 showing firmware effect 5.
    fn f75(&self, id: &str) -> (Arc<Mutex<SimKeyboard>>, Line) {
        let mut led = LedBlock([0; p::LED_LEN]);
        led.0[p::LED_LEN - 2..].copy_from_slice(&p::SIGNATURE);
        led.set_effect(5);
        let s = Arc::new(Mutex::new(SimKeyboard::new(&led.0, &[0; p::PALETTE_LEN], &[0; p::PERKEY_LEN])));
        let l = self.add(info(id, "aula-f75", aula_f75::layout::layout(), DeviceKind::Keyboard, LightingModel::PerKeyRgb), Sim::F75(s.clone()));
        (s, l)
    }
    fn asus(&self, level: u8) -> (Arc<Mutex<SimAcpi>>, Line) {
        let s = Arc::new(Mutex::new(SimAcpi::new(level)));
        let l = self.add(info(asus_tuf_a14::DEVICE_ID, ASUS, asus_tuf_a14::layout::layout(), DeviceKind::Keyboard, LightingModel::Monochrome { levels: 4 }), Sim::Asus(s.clone()));
        (s, l)
    }
    fn show(&self, id: &str, scene: Scene) {
        self.svc.set_target(id, Target::Scene { scene }, None).unwrap();
    }
    fn state(&self, id: &str) -> Option<SyncState> {
        self.svc.status(id).map(|s| s.state)
    }
    /// Changes how discovery describes a device, as a new scan would.
    fn edit(&self, id: &str, f: impl FnOnce(&mut DeviceInfo)) {
        f(self.devices.lock().unwrap().iter_mut().find(|d| d.id == id).unwrap());
        self.svc.devices_changed();
    }
    fn remove(&self, id: &str) -> DeviceInfo {
        let mut l = self.devices.lock().unwrap();
        let i = l.iter().position(|d| d.id == id).unwrap();
        let d = l.remove(i);
        drop(l);
        self.svc.devices_changed();
        d
    }
}

fn wait(what: &str, mut ok: impl FnMut() -> bool) {
    let until = Instant::now() + Duration::from_secs(8);
    while !ok() {
        assert!(Instant::now() < until, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
fn layer(effect: Effect) -> Layer {
    Layer { id: "x".into(), name: "x".into(), visible: true, opacity: 1.0, blend: ps_rgb::BlendMode::Normal, effect, mask: None, group: None }
}
fn scene(effect: Effect) -> Scene {
    Scene { layers: vec![layer(effect)], ..Scene::default() }
}
fn solid(r: u8, g: u8, b: u8) -> Scene {
    scene(Effect::Static { color: Rgb::new(r, g, b) })
}
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
fn red() -> Scene {
    solid(255, 0, 0)
}
fn effect_of(k: &Arc<Mutex<SimKeyboard>>) -> u8 {
    LedBlock(k.lock().unwrap().led).effect()
}
fn screen(level: f32) -> ScreenFrame {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    ScreenFrame::analyze(32, 18, &[Color { r: level, g: level, b: level }; 32 * 18], SEQ.fetch_add(1, Ordering::Relaxed)).unwrap()
}

#[test]
fn colours_and_brightness_arrive_on_every_kind_of_device() {
    let r = Rig::new();
    let (n, _) = r.naga("naga");
    let (k, _) = r.f75("f75");
    let (a, _) = r.asus(1);
    r.show("naga", red());
    r.show("f75", red());
    r.show(asus_tuf_a14::DEVICE_ID, solid(255, 255, 255));
    wait("mouse", || n.lock().unwrap().leds == [RED; 3] && n.lock().unwrap().custom_mode);
    wait("keyboard", || k.lock().unwrap().last_live().is_some_and(|f| f.contains(&Rgb::new(255, 0, 0)) && f.iter().all(|c| c.g == 0 && c.b == 0)));
    wait("laptop", || a.lock().unwrap().level == 3);
    for (b, mouse, level) in [(0.5, 128, 2), (0.0, 0, 0), (1.0, 255, 3)] {
        for (id, s) in [("naga", red()), (asus_tuf_a14::DEVICE_ID, solid(255, 255, 255))] {
            r.show(id, Scene { brightness: b, ..s });
        }
        wait("mouse brightness", || n.lock().unwrap().leds.iter().all(|l| l[0].abs_diff(mouse) <= 1 && l[1] == 0));
        wait("laptop level", || a.lock().unwrap().level == level);
    }
    // Only levels 0-3 ever reached the laptop, and only its backlight device.
    assert!(a.lock().unwrap().sets.iter().all(|v| (0x80..=0x83).contains(v)));
}

/// Several devices at once, two of them the same model: each gets its own colours only.
#[test]
fn frames_never_reach_another_device() {
    let r = Rig::new();
    let (a, _) = r.naga("naga-1");
    let (b, _) = r.naga("naga-2");
    let (k, _) = r.f75("f75");
    let (l, _) = r.asus(2);
    r.show("naga-1", red());
    r.show("naga-2", solid(0, 255, 0));
    r.show("f75", solid(0, 0, 255));
    wait("all lit", || a.lock().unwrap().leds == [RED; 3] && b.lock().unwrap().leds == [GREEN; 3] && k.lock().unwrap().live.len() > 5);
    // Rapid edits on one mouse leave the others alone.
    for i in 0..100u8 {
        r.show("naga-1", solid(255, i, 0));
    }
    wait("last edit", || a.lock().unwrap().leds == [[255, 99, 0]; 3]);
    pause(300);
    let rows = |n: &Arc<Mutex<SimNaga>>| -> Vec<[u8; 9]> {
        n.lock().unwrap().received.iter().filter(|x| (x[6], x[7]) == (0x0F, 0x03)).map(|x| x[13..22].try_into().unwrap()).collect()
    };
    assert!(rows(&b).iter().all(|f| f == &[0, 255, 0, 0, 255, 0, 0, 255, 0]), "the second mouse saw only green");
    assert!(rows(&a).iter().all(|f| f[2] == 0 && (f[0] == 255 || f == &[0; 9])));
    assert!(k.lock().unwrap().live.iter().all(|(_, f)| p::decode_live(f).iter().all(|c| c.r == 0 && c.g == 0)));
    assert!(l.lock().unwrap().sets.is_empty() && l.lock().unwrap().modes.is_empty(), "no target: nothing sent to the laptop");
}

/// Calibration, adaptive limits and test colours stay on their model and their zone.
#[test]
fn calibration_stays_on_its_device_and_zone() {
    let r = Rig::new();
    let (n, _) = r.naga("naga");
    let (k, _) = r.f75("f75");
    for id in ["naga", "f75"] {
        r.show(id, solid(200, 200, 200));
    }
    let key = |k: &Arc<Mutex<SimKeyboard>>| k.lock().unwrap().last_live().and_then(|f| f.into_iter().find(|c| c.r > 0));
    wait("both lit", || n.lock().unwrap().leds == [[200; 3]; 3] && key(&k) == Some(Rgb::new(200, 200, 200)));
    let mut c = Calibration::default();
    c.white.blue = 0.5;
    r.svc.preview_calibration("naga", Some(c)).unwrap();
    wait("mouse calibrated", || n.lock().unwrap().leds.iter().all(|l| l[2] < 190));
    let calibrated = n.lock().unwrap().leds[0];
    assert_eq!(key(&k), Some(Rgb::new(200, 200, 200)), "the keyboard is not calibrated");
    // A limit on the side panel changes the side panel.
    let side = razer_naga_pro::protocol::LED_SIDE;
    let mut z = ps_rgb::ZoneCalibration::new(side as u16);
    z.points.iter_mut().for_each(|p| p.max = 0.3);
    r.svc.preview_adaptive("naga", Some(SidePanelProfile { zones: vec![z], ..Default::default() })).unwrap();
    wait("side limited", || n.lock().unwrap().leds[side][0] < 80);
    let leds = n.lock().unwrap().leds;
    assert!(leds.iter().enumerate().all(|(i, l)| i == side || *l == calibrated), "{leds:?}");
    // A test colour on one zone, then back.
    r.svc.zone_test("naga", Some(ZoneTest { slots: vec![side as u16], color: Rgb::new(0, 255, 0), others: None })).unwrap();
    wait("test colour", || n.lock().unwrap().leds[side][0] == 0 && n.lock().unwrap().leds[side][1] > 0);
    assert!(n.lock().unwrap().leds.iter().enumerate().all(|(i, l)| i == side || *l == calibrated));
    r.svc.zone_test("naga", None).unwrap();
    r.svc.preview_adaptive("naga", None).unwrap();
    r.svc.preview_calibration("naga", None).unwrap();
    wait("back to normal", || n.lock().unwrap().leds == [[200; 3]; 3]);
    assert_eq!(key(&k), Some(Rgb::new(200, 200, 200)));
}

/// A window released while a calibration dialog was open leaves no test colour or draft behind.
#[test]
fn a_released_window_ends_its_tests() {
    let r = Rig::new();
    let (n, _) = r.naga("naga");
    r.show("naga", solid(200, 200, 200));
    wait("lit", || n.lock().unwrap().leds == [[200; 3]; 3]);
    let mut c = Calibration::default();
    c.white.blue = 0.5;
    r.svc.preview_calibration("naga", Some(c)).unwrap();
    r.svc.zone_test("naga", Some(ZoneTest { slots: vec![0], color: Rgb::new(0, 255, 0), others: Some(Rgb::BLACK) })).unwrap();
    wait("test colour", || n.lock().unwrap().leds[1] == [0; 3]);
    r.svc.forget_interface();
    wait("own lighting again", || n.lock().unwrap().leds == [[200; 3]; 3]);
}

/// Turning Sync off, closing the app and unplugging: the F75 gets its own effect back.
#[test]
fn the_keyboard_gets_its_own_effect_back() {
    let r = Rig::new();
    let (k, l) = r.f75("f75");
    r.show("f75", red());
    wait("live", || k.lock().unwrap().live.len() > 3);
    assert_eq!(effect_of(&k), p::EFFECT_SELF_DEFINE);
    r.svc.set_hardware_output("aula-f75", false).unwrap();
    wait("restored after Sync off", || effect_of(&k) == 5);
    let sent = k.lock().unwrap().log.len();
    pause(300);
    assert_eq!(k.lock().unwrap().log.len(), sent, "nothing more is sent once Sync is off");
    r.svc.set_hardware_output("aula-f75", true).unwrap();
    wait("live again", || effect_of(&k) == p::EFFECT_SELF_DEFINE);
    let t = Instant::now();
    r.svc.stop_all();
    assert_eq!(effect_of(&k), 5, "restored before stop_all returned");
    assert!(t.elapsed() < STOP_LIMIT);
    assert_eq!(l.open.1.load(Ordering::SeqCst), 1, "never two transports on one keyboard");
    // Nothing but lighting commands was written.
    assert!(k.lock().unwrap().sent_commands().iter().all(|c| aula_f75::device::READ_ALLOW.contains(c) || aula_f75::device::WRITE_ALLOW.contains(c)));
}

/// An earlier version left the keyboard in per-key mode with nothing stored: it gets the effect
/// saved in the profile, not darkness. Stored per-key colours are the owner's and stay.
#[test]
fn a_keyboard_left_empty_gets_the_saved_effect() {
    for stored in [false, true] {
        let r = Rig::new();
        let hardware = HardwareLighting::Effect { effect: 3, brightness: 7, speed: 2, colour: 0, palette: vec![Rgb::WHITE; 7] };
        let profile = serde_json::json!({ "id": "", "name": "Mine", "adapter": "aula-f75", "modified": 0, "lighting": { "source": "studio", "hardware": hardware, "studio": red() } });
        let saved = r.svc.store.save(serde_json::from_value(profile).unwrap()).unwrap();
        r.svc.store.set_active("aula-f75", Some(&saved.id)).unwrap();
        let mut led = LedBlock([0; p::LED_LEN]);
        led.0[p::LED_LEN - 2..].copy_from_slice(&p::SIGNATURE);
        led.set_effect(p::EFFECT_SELF_DEFINE);
        let colours = if stored { [(10u16, Rgb::new(0, 0, 255))].into() } else { std::collections::BTreeMap::new() };
        let table = HardwareLighting::per_key_table(&colours);
        let k = Arc::new(Mutex::new(SimKeyboard::new(&led.0, &[0; p::PALETTE_LEN], &table.0)));
        r.add(info("f75", "aula-f75", aula_f75::layout::layout(), DeviceKind::Keyboard, LightingModel::PerKeyRgb), Sim::F75(k.clone()));
        wait("live", || k.lock().unwrap().live.len() > 3);
        r.svc.set_hardware_output("aula-f75", false).unwrap();
        if stored {
            pause(400);
            assert_eq!(effect_of(&k), p::EFFECT_SELF_DEFINE);
        } else {
            wait("saved effect", || effect_of(&k) == 3);
        }
    }
}

/// The keyboard fails half-way while live lighting starts: its own effect is still known later.
#[test]
fn a_failure_while_starting_does_not_lose_the_stored_effect() {
    // The start takes about 30 transfers (identity, backup twice, mode switch and read-back).
    for calls in [1, 20, 33, 34, 35, 36, 37, 38, 39, 40, 41] {
        let r = Rig::new();
        let (k, l) = r.f75("f75");
        l.set(|f| f.fail_after = Some(calls));
        r.show("f75", red());
        wait("live after the failure", || k.lock().unwrap().live.len() > 3);
        r.svc.stop_all();
        assert_eq!(effect_of(&k), 5, "failure after {calls} calls");
    }
}

#[test]
fn unplugging_while_frames_flow_recovers() {
    let r = Rig::new();
    let (n, l) = r.naga("naga");
    let (k, lk) = r.f75("f75");
    r.show("naga", red());
    r.show("f75", red());
    wait("streaming", || r.state("naga") == Some(SyncState::Streaming) && k.lock().unwrap().live.len() > 3);
    // The cable is pulled in the middle of a transfer; discovery has not noticed yet.
    l.set(|f| f.unplugged = true);
    lk.set(|f| f.unplugged = true);
    wait("reported", || r.state("naga") == Some(SyncState::Error) && r.state("f75") == Some(SyncState::Error));
    // It comes back before discovery noticed: lighting resumes by itself.
    n.lock().unwrap().leds = [[0; 3]; 3];
    l.set(|f| f.unplugged = false);
    lk.set(|f| f.unplugged = false);
    let frames = k.lock().unwrap().live.len();
    wait("resumed", || n.lock().unwrap().leds == [RED; 3] && k.lock().unwrap().live.len() > frames + 3);
    // Now discovery removes it: the session ends and the transport closes.
    let d = r.remove("naga");
    wait("closed", || l.open.0.load(Ordering::SeqCst) == 0);
    assert!(r.svc.set_target("naga", Target::Scene { scene: red() }, None).is_err(), "no session for a device that is gone");
    // Plugged in again: a fresh session.
    n.lock().unwrap().leds = [[0; 3]; 3];
    r.devices.lock().unwrap().push(d);
    r.svc.devices_changed();
    r.show("naga", solid(0, 255, 0));
    wait("green", || n.lock().unwrap().leds == [GREEN; 3]);
    assert_eq!(l.open.1.load(Ordering::SeqCst), 1);
}

/// Sleep: discovery can no longer confirm the device; wake: it can.
#[test]
fn sleep_and_wake() {
    let r = Rig::new();
    let (n, l) = r.naga("naga");
    r.show("naga", red());
    wait("lit", || n.lock().unwrap().leds == [RED; 3]);
    r.edit("naga", |d| d.identity = Identity::Deferred("asleep".into()));
    wait("closed", || l.open.0.load(Ordering::SeqCst) == 0);
    assert_eq!(r.state("naga"), Some(SyncState::PreviewOnly));
    let sent = n.lock().unwrap().received.len();
    pause(200);
    assert_eq!(n.lock().unwrap().received.len(), sent, "a sleeping device is left alone");
    n.lock().unwrap().leds = [[0; 3]; 3];
    n.lock().unwrap().custom_mode = false;
    r.edit("naga", |d| d.identity = Identity::Confirmed("awake".into()));
    wait("lit again", || n.lock().unwrap().leds == [RED; 3] && n.lock().unwrap().custom_mode);
}

#[test]
fn a_vendor_app_or_a_lost_identity_stops_output_at_once() {
    let r = Rig::new();
    let (n, _) = r.naga("naga");
    let (k, _) = r.f75("f75");
    for (id, change) in [("naga", 0), ("f75", 1)] {
        r.show(id, red());
        wait("live", || r.state(id) == Some(SyncState::Streaming));
        r.edit(id, |d| if change == 0 { d.conflicts = vec!["Razer Synapse".into()] } else { d.identity = Identity::Mismatch("another keyboard".into()) });
        wait("stopped", || r.state(id) == Some(SyncState::PreviewOnly));
    }
    let sent = (n.lock().unwrap().received.len(), k.lock().unwrap().log.len());
    pause(200);
    assert_eq!((n.lock().unwrap().received.len(), k.lock().unwrap().log.len()), sent);
}

#[test]
fn nonsense_replies_are_an_error_and_not_a_success() {
    let r = Rig::new();
    let (n, l) = r.naga("naga");
    r.show("naga", red());
    wait("live", || r.state("naga") == Some(SyncState::Streaming));
    l.set(|f| f.garble = true);
    wait("error", || r.state("naga") == Some(SyncState::Error));
    let opened = l.opened.load(Ordering::SeqCst);
    pause(700);
    let tries = l.opened.load(Ordering::SeqCst) - opened;
    assert!((1..=4).contains(&tries), "retries are spaced out: {tries}");
    l.set(|f| f.garble = false);
    n.lock().unwrap().leds = [[0; 3]; 3];
    wait("recovered", || n.lock().unwrap().leds == [RED; 3]);
}

/// A device that answers very slowly holds up neither the others nor closing the app.
#[test]
fn a_stuck_device_does_not_slow_the_others() {
    let r = Rig::new();
    let (_, slow) = r.naga("slow");
    let (fast, _) = r.naga("fast");
    let (k, _) = r.f75("f75");
    let spectrum = || scene(Effect::Spectrum { speed: 1.0 });
    slow.set(|f| f.delay = Duration::from_millis(400));
    for id in ["slow", "fast", "f75"] {
        r.show(id, spectrum());
    }
    wait("running", || fast.lock().unwrap().received.len() > 5 && k.lock().unwrap().live.len() > 5);
    let before = (fast.lock().unwrap().received.len(), k.lock().unwrap().live.len());
    pause(2000);
    let (m, f) = (fast.lock().unwrap().received.len() - before.0, k.lock().unwrap().live.len() - before.1);
    assert!(m >= 40 && f >= 25, "in 2 s: mouse {m}, keyboard {f}");
    slow.set(|f| f.delay = Duration::from_secs(4));
    pause(100);
    let t = Instant::now();
    r.svc.stop_all();
    assert!(t.elapsed() < STOP_LIMIT + Duration::from_millis(700), "{:?}", t.elapsed());
    slow.set(|f| f.delay = Duration::ZERO);
}

/// A slider drag on the F75 is one stored write, and the last value wins.
#[test]
fn rapid_changes_are_not_written_one_by_one() {
    let r = Rig::new();
    let (k, _) = r.f75("f75");
    for i in 0..200u32 {
        let lighting = HardwareLighting::Effect { effect: 3, brightness: (i % 9) as u8 + 1, speed: 2, colour: p::COLOURFUL, palette: vec![Rgb::WHITE; 7] };
        r.svc.set_target("f75", Target::Native { lighting }, None).unwrap();
        pause(2);
    }
    wait("applied", || r.state("f75") == Some(SyncState::Synced));
    pause(500);
    let k = k.lock().unwrap();
    assert!(k.writes(cmd::LED_WRITE) <= 2, "{} writes for one drag", k.writes(cmd::LED_WRITE));
    assert_eq!((LedBlock(k.led).effect(), LedBlock(k.led).brightness(3)), (3, Some((199 % 9) as u8 + 1)));
    assert!(k.live.is_empty(), "a firmware effect is not streamed");
}

/// Each rendered frame is sent once, in order, no faster than the device takes them; two devices
/// on one desk show the same moment.
#[test]
fn frames_keep_step() {
    let r = Rig::new();
    let (a, _) = r.naga("naga-1");
    let (b, _) = r.naga("naga-2");
    let desk = Scene { placement: Some(ps_rgb::Placement { x: 0.1, y: 0.1, w: 0.2, h: 0.2, aspect: 1.6 }), ..scene(Effect::Spectrum { speed: 0.5 }) };
    r.show("naga-1", desk.clone());
    pause(150); // the second one joins later and still shows the same moment
    r.show("naga-2", desk);
    wait("both", || b.lock().unwrap().received.len() > 10);
    for _ in 0..20 {
        let (x, y) = (a.lock().unwrap().leds[0], b.lock().unwrap().leds[0]);
        assert!(x.iter().zip(&y).all(|(x, y)| x.abs_diff(*y) <= 40), "out of step: {x:?} {y:?}");
        pause(30);
    }
    for l in r.svc.link_statuses() {
        assert!(l.failed == 0 && l.queue <= 1 && l.fps <= 1000.0 / l.nominal_ms + 2.0, "{l:?}");
        assert!(l.gap_ms >= l.nominal_ms * 0.9, "{l:?}");
    }
}

/// The owner picks another model for shared USB ids: the old model's session must not go on.
#[test]
fn a_changed_model_gets_a_new_session() {
    let r = Rig::new();
    let (n, l) = r.naga("mouse");
    r.show("mouse", red());
    r.svc.set_preview("mouse", true).unwrap();
    wait("live", || n.lock().unwrap().leds == [RED; 3] && r.frames.lock().unwrap().contains_key("mouse"));
    r.edit("mouse", |d| {
        let l = d.layout.as_mut().unwrap();
        l.keys.pop();
    });
    r.frames.lock().unwrap().clear();
    r.show("mouse", solid(0, 255, 0));
    wait("preview carries on", || r.frames.lock().unwrap().contains_key("mouse"));
    wait("new session", || n.lock().unwrap().leds[0] == GREEN);
    assert_eq!(l.open.1.load(Ordering::SeqCst), 1, "the old session let go first");
    // A model without a driver gets nothing.
    r.edit("mouse", |d| d.adapter = Some("no-such-model".into()));
    wait("closed", || l.open.0.load(Ordering::SeqCst) == 0);
}

/// Experimental drivers: control is taken once and given back however the session ends.
#[test]
fn experimental_devices_are_given_back() {
    ps_devices::set_experimental(true);
    let id = "corsair-k55-rgb-pro-xt";
    let def = ps_devices::get(id).expect("K55 definition");
    let layout = ps_devices::layout(def).unwrap();
    let release = {
        let m = Mock::new();
        let mut d = ps_drivers::direct::Direct::new(def, Connection::Wired, Box::new(m.clone())).unwrap();
        use ps_drivers::LightingDriver;
        d.frame(&[[1; 3]; 8]).unwrap();
        m.take();
        d.release().unwrap();
        m.take()
    };
    assert!(!release.is_empty());
    for how in 0..3 {
        let r = Rig::new();
        let m = Mock::new();
        r.add(info("k55", id, layout.clone(), DeviceKind::Keyboard, LightingModel::ZoneRgb), Sim::Direct(m.clone()));
        r.show("k55", red());
        wait("live", || r.state("k55") == Some(SyncState::Streaming));
        match how {
            0 => r.svc.stop_all(),
            1 => drop(r.svc.set_hardware_output(id, false).unwrap()),
            _ => drop(r.remove("k55")),
        }
        let mut all = Vec::new();
        wait("given back", || {
            all.extend(m.take());
            all.ends_with(&release)
        });
        pause(150);
        assert!(m.take().is_empty(), "nothing after giving it back ({how})");
    }
}

/// Sync is off until the owner turns it on, for each model separately.
#[test]
fn nothing_is_sent_without_consent() {
    let r = Rig::new();
    let (n, l) = r.naga("naga");
    r.svc.set_hardware_output(NAGA, false).unwrap();
    r.show("naga", red());
    pause(300);
    assert_eq!((n.lock().unwrap().received.len(), l.opened.load(Ordering::SeqCst)), (0, 0));
    r.svc.set_hardware_output(ASUS, true).unwrap();
    pause(200);
    assert!(n.lock().unwrap().received.is_empty(), "consent for another model is not consent");
}

/// The ASUS keyboard follows the screen in its four levels, without flicker, and keeps an Fn-key
/// change until the lighting changes.
#[test]
fn laptop_brightness_follows_the_screen() {
    let r = Rig::new();
    let (a, _) = r.asus(1);
    let level = || a.lock().unwrap().level;
    r.hub.feed(None, screen(0.0));
    r.show(asus_tuf_a14::DEVICE_ID, scene(Effect::Ambient(AmbientParams::default())));
    let show = |v: f32, want: &dyn Fn(u8) -> bool| {
        let until = Instant::now() + Duration::from_secs(8);
        while !want(level()) {
            assert!(Instant::now() < until, "screen {v}: level {}", level());
            r.hub.feed(None, screen(v));
            pause(33);
        }
    };
    show(1.0, &|l| l == 3);
    show(0.0, &|l| l == 0);
    show(1.0, &|l| l == 3);
    // A still picture causes no more writes.
    let writes = a.lock().unwrap().sets.len();
    for _ in 0..30 {
        r.hub.feed(None, screen(1.0));
        pause(33);
    }
    assert_eq!(a.lock().unwrap().sets.len(), writes);
    let s = r.svc.mono_status(asus_tuf_a14::DEVICE_ID).unwrap();
    assert_eq!((s.level, s.hardware), (3, Some(3)));
}

/// Twenty start-stop rounds leave no thread, no open device and no reference behind.
#[test]
fn sessions_leave_nothing_behind() {
    let r = Rig::new();
    let (_, l) = r.naga("naga");
    let (_, k) = r.f75("f75");
    for i in 0..20u8 {
        r.show("naga", solid(i, 0, 0));
        r.show("f75", solid(i, 0, 0));
        pause(20);
        r.svc.stop_all();
        assert!(r.svc.sessions.lock().unwrap().is_empty());
    }
    let naga = r.remove("naga");
    let f75 = r.remove("f75");
    drop((naga, f75));
    wait("everything closed", || l.open.0.load(Ordering::SeqCst) + k.open.0.load(Ordering::SeqCst) == 0);
    wait("no thread holds the service", || Arc::strong_count(&r.svc) == 1);
}

/// Settings survive a damaged file, and a write never leaves half a file.
#[test]
fn a_damaged_settings_file_is_kept() {
    let r = Rig::new();
    let f = r.root.join("settings.json");
    r.svc.set_hardware_output(NAGA, true).unwrap();
    assert!(read_settings(&f).hardware_output[NAGA]);
    std::fs::write(&f, "{\"hardware_output\": {\"aula").unwrap();
    assert!(read_settings(&f).hardware_output.is_empty(), "every device off");
    assert_eq!(std::fs::read_to_string(r.root.join("settings.damaged.json")).unwrap(), "{\"hardware_output\": {\"aula");
}

/// A minute of ambient lighting on four devices with cables pulled now and then. Run on its own:
/// `cargo test -p peripheral-studio --bins soak -- --ignored`.
#[test]
#[ignore = "takes a minute"]
fn soak_ambient() {
    let r = Rig::new();
    let (a, la) = r.naga("naga-1");
    r.naga("naga-2");
    let (k, lk) = r.f75("f75");
    r.asus(1);
    let ids = ["naga-1", "naga-2", "f75", asus_tuf_a14::DEVICE_ID];
    for id in ids {
        r.show(id, scene(Effect::Ambient(AmbientParams::default())));
    }
    let start = Instant::now();
    let mut memory = Vec::new();
    while start.elapsed() < Duration::from_secs(60) {
        let t = start.elapsed().as_secs_f32();
        r.hub.feed(None, screen(0.5 + 0.5 * (t * 1.3).sin()));
        la.set(|f| f.unplugged = (t as u32) % 20 == 10);
        lk.set(|f| f.unplugged = (t as u32) % 20 == 15);
        // The simulators keep a log; it is not the app's memory.
        a.lock().unwrap().received.clear();
        k.lock().unwrap().live.clear();
        k.lock().unwrap().log.clear();
        if memory.len() < t as usize / 5 {
            memory.push(private_bytes());
        }
        pause(33);
    }
    println!("private bytes every 5 s: {memory:?}");
    for l in r.svc.link_statuses() {
        println!("{}: {:.1} fps, sent {}, failed {}", l.device, l.fps, l.sent, l.failed);
    }
    let (early, late) = (memory[2], *memory.last().unwrap());
    assert!(late < early + 3_000_000, "memory grew from {early} to {late}");
    assert!(ids.iter().all(|i| r.state(i) != Some(SyncState::Error)));
}

fn private_bytes() -> u64 {
    #[cfg(windows)]
    // SAFETY: plain Win32 call with a correctly sized struct on this process.
    unsafe {
        use windows_sys::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
        let mut c: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb);
        c.PagefileUsage as u64
    }
    #[cfg(not(windows))]
    0
}
