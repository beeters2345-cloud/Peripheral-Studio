//! The button and identity service with simulated mice: reconnects, restarts, plate swaps, failed
//! writes, trials and links. Nothing here is a hardware test.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use ps_core::{Capabilities, DeviceKind};
use ps_remap::action::{Binding, MouseButton};
use ps_remap::protocol::Stages;
use ps_remap::sim::SimMouse;

use super::*;

const NAGA: &str = "razer-naga-pro";

struct Rig {
    per: Arc<Peripherals>,
    devices: SharedDevices,
    mice: Arc<Mutex<HashMap<String, SimMouse>>>,
    launches: Arc<Mutex<Vec<Launch>>>,
    plates: Arc<Mutex<Vec<Panel>>>,
    auto: Arc<AtomicBool>,
    root: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.per.stop();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn info(id: &str, model: &str, connection: Connection) -> DeviceInfo {
    let bt = connection == Connection::Bluetooth;
    DeviceInfo {
        id: id.into(),
        adapter: Some(model.into()),
        name: model.into(),
        vendor: "Razer".into(),
        kind: DeviceKind::Mouse,
        connection,
        vid: if bt { 0x068E } else { 0x1532 },
        pid: match connection {
            Connection::Wired => 0x8F,
            Connection::Receiver => 0x90,
            Connection::Bluetooth => 0x92,
        },
        firmware: None,
        identity: if bt { Identity::IdsOnly("bluetooth".into()) } else { Identity::Confirmed("simulated".into()) },
        battery: None,
        interfaces: 1,
        conflicts: Vec::new(),
        notices: Vec::new(),
        capabilities: Capabilities { pages: Vec::new(), features: Vec::new() },
        layout: None,
        lighting: None,
        definition: Some(model.into()),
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
        let root = std::env::temp_dir().join(format!("ps-peripherals-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        Self::at(root, Duration::from_secs(60))
    }

    fn at(root: PathBuf, trial: Duration) -> Self {
        std::fs::create_dir_all(&root).unwrap();
        let mice: Arc<Mutex<HashMap<String, SimMouse>>> = Arc::default();
        let (launches, plates, auto) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())), Arc::new(AtomicBool::new(true)));
        let devices = SharedDevices::default();
        let (m, l, p, a) = (mice.clone(), launches.clone(), plates.clone(), auto.clone());
        let ports = Ports {
            open: Box::new(move |d| {
                let io = m.lock().unwrap().get(&d.id).cloned().ok_or("not connected")?;
                Ok((Box::new(io), 0x1F, Duration::ZERO))
            }),
            access: Box::new(|d| if d.conflicts.is_empty() { Ok(()) } else { Err("another program is running".into()) }),
            changed: Box::new(|()| {}),
            triggers: Box::new(move |x| *l.lock().unwrap() = x),
            plate: Box::new(move |x| p.lock().unwrap().push(x)),
            auto: Box::new(move || a.load(Ordering::Relaxed)),
            separate: Box::new(Vec::new),
            rescan: Box::new(|| {}),
            root: root.clone(),
            trial,
        };
        Self { per: Peripherals::new(ports, devices.clone()), devices, mice, launches, plates, auto, root }
    }

    /// Same data folder, new process.
    fn restart(self) -> Self {
        let root = self.root.clone();
        self.per.stop();
        let next = Self::at(root, Duration::from_secs(60));
        *next.mice.lock().unwrap() = self.mice.lock().unwrap().clone();
        std::mem::forget(self);
        next
    }

    fn mouse(&self, id: &str) -> SimMouse {
        self.mice.lock().unwrap().entry(id.into()).or_insert_with(|| SimMouse::new(model(NAGA).unwrap())).clone()
    }

    /// One scan: discovery asks the registry, lists each device once, and the service looks.
    fn connect(&self, list: &[(&str, Connection)]) -> Vec<DeviceInfo> {
        let found: Vec<DeviceInfo> = list.iter().map(|(id, c)| info(id, NAGA, *c)).collect();
        for d in &found {
            self.mouse(&d.id);
        }
        let ids = self.per.identify(&found.iter().collect::<Vec<_>>());
        let mut shown: Vec<DeviceInfo> = Vec::new();
        for mut d in found {
            d.physical = ids.physical.get(&d.id).cloned();
            if !ids.waiting.contains_key(&d.id) && !shown.iter().any(|s| s.physical == d.physical) {
                shown.push(d);
            }
        }
        *self.devices.lock().unwrap() = shown.clone();
        self.per.look();
        shown
    }

    fn active(&self, id: &str, set: &[(u8, Action)]) -> String {
        let mut p = ButtonProfile { name: "Test".into(), ..Default::default() };
        for (b, a) in set {
            p.set(Layer::Standard, *b, Some(a.clone()));
        }
        let p = self.per.save_profile(id, p).unwrap();
        self.per.activate(id, Some(p.id.clone())).unwrap();
        p.id
    }
}

fn key(usage: u8) -> Action {
    Action::Key { mods: 0, usage }
}

const W: (&str, Connection) = ("usb", Connection::Wired);
const R: (&str, Connection) = ("air", Connection::Receiver);
const B: (&str, Connection) = ("bt", Connection::Bluetooth);

fn link(r: &Rig) {
    let q = r.per.identity().questions[0].clone();
    r.per.identity_change(|g| g.link(&q.key, &q.candidates[0].uuid)).unwrap();
}

#[test]
fn assignments_follow_the_mouse_from_the_cable_to_the_receiver_and_back() {
    let r = Rig::new();
    r.connect(&[W]);
    r.active("usb", &[(0x40, key(0x14))]);
    assert_eq!(r.mouse("usb").binding(0, 0x40, 0).data[1], 0x14);
    // The receiver: a question first, nothing applied to a device that may be another one.
    r.connect(&[R]);
    assert!(r.mouse("air").state().writes.is_empty());
    link(&r);
    r.connect(&[R]);
    assert_eq!(r.mouse("air").binding(0, 0x40, 0).data[1], 0x14);
    // Back on the cable the mouse has forgotten its working copy.
    r.mouse("usb").power_cycle();
    r.connect(&[W]);
    assert_eq!(r.mouse("usb").binding(0, 0x40, 0).data[1], 0x14);
    // Looking again writes nothing.
    let n = r.mouse("usb").state().writes.len();
    r.connect(&[W]);
    r.connect(&[W]);
    assert_eq!(r.mouse("usb").state().writes.len(), n);
}

#[test]
fn cable_and_receiver_together_are_one_card_and_one_writer() {
    let r = Rig::new();
    r.connect(&[W]);
    r.active("usb", &[(0x40, key(0x14))]);
    r.connect(&[R]);
    link(&r);
    let shown = r.connect(&[W, R]);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].id, "usb");
    assert!(r.mouse("air").state().writes.is_empty(), "the second connection is left alone");
}

#[test]
fn bluetooth_keeps_the_choice_for_a_connection_that_can() {
    let r = Rig::new();
    r.connect(&[W]);
    let first = r.active("usb", &[(0x40, key(0x14))]);
    r.connect(&[B]);
    link(&r);
    r.connect(&[B]);
    assert!(r.mouse("bt").state().writes.is_empty() && r.mouse("bt").state().table.len() == r.mouse("usb").state().table.len());
    let s = r.per.state("bt").unwrap();
    assert!(s.blocked.unwrap().contains("Bluetooth"));
    assert_eq!(s.active, Some(first));
    // Changed over Bluetooth, applied at the next cable.
    let mut p = s.profiles[0].clone();
    p.set(Layer::Standard, 0x40, Some(key(0x15)));
    r.per.save_profile("bt", p.clone()).unwrap();
    let a = r.per.activate("bt", Some(p.id)).unwrap();
    assert!(a.report.is_none());
    r.per.save_settings("bt", Wanted { all: OnBoard { polling: Some(500), ..Default::default() }, ..Default::default() }).unwrap();
    assert_eq!(r.per.state("bt").unwrap().waiting, [Setting::Polling]);
    assert_eq!(r.mouse("bt").state().writes.len(), 0);
    r.connect(&[W]);
    assert_eq!(r.mouse("usb").binding(0, 0x40, 0).data[1], 0x15);
    let s = r.per.state("usb").unwrap();
    assert_eq!((s.settings_now.unwrap().polling, s.waiting.len()), (Some(500), 0));
}

#[test]
fn a_restart_brings_the_profile_back_unless_the_owner_turned_that_off() {
    let r = Rig::new();
    r.connect(&[W]);
    let id = r.active("usb", &[(0x40, key(0x14))]);
    r.mouse("usb").power_cycle();
    let r = r.restart();
    r.connect(&[W]);
    assert_eq!(r.per.state("usb").unwrap().applied, Some(id));
    assert_eq!(r.mouse("usb").binding(0, 0x40, 0).data[1], 0x14);
    r.mouse("usb").power_cycle();
    let r = r.restart();
    r.auto.store(false, Ordering::Relaxed);
    r.connect(&[W]);
    assert_eq!(r.mouse("usb").binding(0, 0x40, 0).data[1], 0x1E, "its own assignment");
}

#[test]
fn two_identical_mice_keep_their_own_assignments() {
    let r = Rig::new();
    let two = [("one", Connection::Wired), ("two", Connection::Wired)];
    assert_eq!(r.connect(&two).len(), 2);
    r.active("one", &[(0x40, key(0x14))]);
    r.active("two", &[(0x40, key(0x15))]);
    assert_eq!((r.mouse("one").binding(0, 0x40, 0).data[1], r.mouse("two").binding(0, 0x40, 0).data[1]), (0x14, 0x15));
    for m in ["one", "two"] {
        r.mouse(m).power_cycle();
    }
    let r = r.restart();
    r.connect(&two);
    assert_eq!((r.mouse("one").binding(0, 0x40, 0).data[1], r.mouse("two").binding(0, 0x40, 0).data[1]), (0x14, 0x15));
}

#[test]
fn the_plate_is_reported_and_the_owners_choice_wins() {
    let r = Rig::new();
    r.mouse("usb").fit(Some(Panel::Six));
    r.connect(&[W]);
    assert_eq!(*r.plates.lock().unwrap(), [Panel::Six]);
    r.mouse("usb").fit(Some(Panel::Two));
    assert_eq!(r.per.check_plate("usb").unwrap(), Some(Panel::Two));
    assert_eq!(r.plates.lock().unwrap().last(), Some(&Panel::Two));
    r.per.choose_panel("usb", Some(Panel::Twelve)).unwrap();
    r.mouse("usb").fit(Some(Panel::Six));
    r.per.check_plate("usb").unwrap();
    assert_eq!(r.plates.lock().unwrap().last(), Some(&Panel::Twelve));
    let s = r.per.state("usb").unwrap();
    assert_eq!((s.panel_detected, s.panel_chosen), (Some(Panel::Six), Some(Panel::Twelve)));
}

#[test]
fn moving_the_left_click_is_undone_without_a_confirmation() {
    let root = std::env::temp_dir().join(format!("ps-peripherals-trial-{}", std::process::id()));
    let r = Rig::at(root, Duration::from_millis(300));
    r.connect(&[W]);
    let swap = [(0x01, Action::Mouse { button: MouseButton::Right }), (0x02, Action::Mouse { button: MouseButton::Left })];
    let id = r.active("usb", &swap);
    assert_eq!(r.mouse("usb").binding(0, 1, 0).data[0], 2);
    assert_eq!(r.per.state("usb").unwrap().active, None, "not kept before it is confirmed");
    let start = Instant::now();
    while r.mouse("usb").binding(0, 1, 0).data[0] != 1 && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(r.mouse("usb").binding(0, 1, 0).data[0], 1);
    // Confirmed: it stays.
    r.per.activate("usb", Some(id.clone())).unwrap();
    r.per.keep("usb").unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(r.mouse("usb").binding(0, 1, 0).data[0], 2);
    assert_eq!(r.per.state("usb").unwrap().active, Some(id));
    // Recovery from the tray.
    assert!(r.per.restore_all().is_empty());
    assert_eq!(r.mouse("usb").binding(0, 1, 0).data[0], 1);
}

#[test]
fn a_failed_write_is_reported_and_the_old_profile_stays() {
    let r = Rig::new();
    r.connect(&[W]);
    let good = r.active("usb", &[(0x40, key(0x14))]);
    let p = r.per.save_profile("usb", {
        let mut p = ButtonProfile { name: "Second".into(), ..Default::default() };
        p.set(Layer::Standard, 0x41, Some(key(0x15)));
        p
    });
    r.mouse("usb").state().fail_write = Some(1);
    let e = r.per.activate("usb", Some(p.unwrap().id)).unwrap_err();
    assert!(e.contains("as it was"), "{e}");
    let s = r.per.state("usb").unwrap();
    assert_eq!((s.active, s.error.is_some()), (Some(good), true));
    assert_eq!(r.mouse("usb").binding(0, 0x40, 0).data[1], 0x14);
}

#[test]
fn a_sleeping_mouse_is_tried_again() {
    let r = Rig::new();
    r.connect(&[R]);
    r.active("air", &[(0x40, key(0x14))]);
    r.mouse("air").power_cycle();
    r.connect(&[]);
    r.mouse("air").state().asleep = true;
    r.connect(&[R]);
    let l = grab(&r.per.live).values().next().cloned().unwrap();
    assert!(!l.ready && l.retry.is_some());
    r.mouse("air").state().asleep = false;
    grab(&r.per.live).values_mut().for_each(|l| l.retry = Some(Instant::now()));
    r.per.look();
    assert_eq!(r.mouse("air").binding(0, 0x40, 0).data[1], 0x14);
}

#[test]
fn programs_and_app_profiles() {
    let r = Rig::new();
    r.connect(&[W]);
    let everyday = r.active("usb", &[(0x40, Action::Launch { path: "C:/tool.exe".into(), args: "-x".into() })]);
    let l = r.launches.lock().unwrap().clone();
    assert_eq!((l.len(), l[0].vk, l[0].pid, l[0].path.as_str()), (1, 0x7C, 0x8F, "C:/tool.exe"));
    let mut game = ButtonProfile { name: "Game".into(), apps: vec!["game.exe".into()], ..Default::default() };
    game.set(Layer::Standard, 0x41, Some(key(0x15)));
    let game = r.per.save_profile("usb", game).unwrap();
    r.per.set_onboard("usb", true).unwrap();
    let stored = r.mouse("usb").binding(1, 0x41, 0);
    r.per.program_in_front(Some("GAME.EXE".into()));
    assert_eq!(r.per.state("usb").unwrap().applied, Some(game.id));
    assert_eq!(r.mouse("usb").binding(0, 0x41, 0).data[1], 0x15);
    assert_eq!(r.mouse("usb").binding(1, 0x41, 0), stored, "switching with a program never wears the memory");
    assert!(r.launches.lock().unwrap().is_empty());
    r.per.program_in_front(Some("explorer.exe".into()));
    assert_eq!(r.per.state("usb").unwrap().applied, Some(everyday));
}

#[test]
fn storing_in_the_mouse_can_be_taken_back() {
    let r = Rig::new();
    r.connect(&[W]);
    r.active("usb", &[(0x40, key(0x14))]);
    r.per.set_onboard("usb", true).unwrap();
    r.mouse("usb").power_cycle();
    assert_eq!(r.mouse("usb").binding(0, 0x40, 0).data[1], 0x14, "works without the app");
    r.per.set_onboard("usb", false).unwrap();
    r.mouse("usb").power_cycle();
    assert_eq!(r.mouse("usb").binding(0, 0x40, 0).data[1], 0x1E);
}

#[test]
fn a_wrong_link_is_undone_with_its_settings() {
    let r = Rig::new();
    r.connect(&[W]);
    r.active("usb", &[(0x40, key(0x14))]);
    r.connect(&[R]);
    link(&r);
    r.connect(&[R]);
    let undo = r.per.identity().history[0].id.clone();
    r.per.identity_change(|g| g.undo(&undo)).unwrap();
    let shown = r.connect(&[W, R]);
    assert_eq!(shown.len(), 2);
    assert_eq!((r.per.state("usb").unwrap().profiles.len(), r.per.state("air").unwrap().profiles.len()), (1, 0));
}

#[test]
fn own_settings_per_connection_and_unconfirmed_models_wait_for_permission() {
    let r = Rig::new();
    r.connect(&[W]);
    let mut w = Wanted { all: OnBoard { stages: Some(Stages { active: 0, dpi: vec![(800, 800)] }), polling: Some(1000), ..Default::default() }, ..Default::default() };
    w.only.insert("receiver".into(), OnBoard { polling: Some(500), ..Default::default() });
    r.per.save_settings("usb", w).unwrap();
    r.connect(&[R]);
    link(&r);
    r.connect(&[R]);
    let now = r.per.state("air").unwrap().settings_now.unwrap();
    assert_eq!((now.polling, now.stages.unwrap().dpi.len()), (Some(500), 1));

    let trinity = model("razer-naga-trinity").unwrap();
    r.mice.lock().unwrap().insert("tri".into(), SimMouse::new(trinity));
    let d = info("tri", "razer-naga-trinity", Connection::Wired);
    let ids = r.per.identify(&[&d]);
    *r.devices.lock().unwrap() = vec![DeviceInfo { physical: ids.physical.get("tri").cloned(), ..d }];
    r.per.look();
    assert!(r.per.read("tri").is_err() && r.mouse("tri").state().writes.is_empty());
    r.per.allow_experimental("razer-naga-trinity", true).unwrap();
    r.per.read("tri").unwrap();
    assert!(r.per.state("tri").unwrap().base_read);
}

#[test]
fn nothing_is_written_while_another_program_drives_the_mouse() {
    let r = Rig::new();
    r.connect(&[W]);
    let before: HashMap<_, Binding> = r.mouse("usb").state().table.clone().into_iter().collect();
    let p = r.per.save_profile("usb", ButtonProfile { name: "x".into(), layers: [(Layer::Standard, [(0x40, key(0x14))].into())].into(), ..Default::default() }).unwrap();
    r.devices.lock().unwrap()[0].conflicts = vec!["Razer Synapse".into()];
    assert!(r.per.activate("usb", Some(p.id)).is_err());
    assert_eq!(r.per.state("usb").unwrap().active, None);
    assert!(r.mouse("usb").state().table.iter().all(|(k, v)| before[k].same(*v)));
}
