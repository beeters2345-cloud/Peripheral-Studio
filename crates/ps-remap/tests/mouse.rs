//! The whole path against the simulated mouse: profile → plan → verified writes → recovery.
//! Passing here is "simulation tested", never "works on hardware".

use std::time::Duration;

use ps_core::Error;
use ps_remap::action::{Binding, Layer, MediaKey, MouseButton, mods};
use ps_remap::protocol::Stages;
use ps_remap::registry::{Setting, models};
use ps_remap::session::OnBoard;
use ps_remap::sim::SimMouse;
use ps_remap::store::{ButtonStore, Wanted};
use ps_remap::{Action, ButtonProfile, Buttons, Model, Panel, Remapper, model};

fn naga() -> &'static Model {
    model("razer-naga-pro").unwrap()
}

fn open(m: &SimMouse, model: &'static Model) -> Remapper<SimMouse> {
    Remapper::new(m.clone(), model, 0x1F, Duration::ZERO)
}

fn profile(set: &[(Layer, u8, Action)]) -> ButtonProfile {
    let mut p = ButtonProfile { name: "Test".into(), ..Default::default() };
    for (l, b, a) in set {
        p.set(*l, *b, Some(a.clone()));
    }
    p
}

fn key(usage: u8) -> Action {
    Action::Key { mods: 0, usage }
}

fn apply(b: &mut Buttons, p: Option<&ButtonProfile>, r: &mut Remapper<SimMouse>, slots: &[u8]) -> usize {
    let plan = b.plan(p, naga(), 20_000).unwrap();
    let n = r.apply(slots, &plan.entries).map_err(|f| f.error).unwrap().written;
    b.touched.extend(plan.entries.iter().map(|e| (e.button, e.layer)));
    n
}

#[test]
fn every_offered_model_can_be_read_and_assigned() {
    for m in models().iter().filter(|m| !m.controls.is_empty()) {
        let sim = SimMouse::new(m);
        let mut r = open(&sim, m);
        assert_eq!(r.buttons().unwrap().len(), m.controls.len(), "{}", m.id);
        let mut b = Buttons::default();
        let p = b.save(profile(&[(Layer::Standard, 0x03, key(0x04))]), m, 20_000).unwrap();
        b.guard(&p, m).unwrap();
        let plan = b.plan(Some(&p), m, 20_000).unwrap();
        assert_eq!(r.apply(&[0], &plan.entries).unwrap().written, 1, "{}", m.id);
        assert_eq!(sim.binding(0, 0x03, 0), Binding::new(2, [0, 4, 0, 0, 0]));
    }
}

#[test]
fn leaving_a_profile_puts_back_what_the_mouse_had() {
    let sim = SimMouse::new(naga());
    // The owner's own assignment, made in other software.
    sim.state().table.insert((0, 0x35, 0), Binding::new(2, [0, 0x14, 0, 0, 0]));
    let mut r = open(&sim, naga());
    let mut b = Buttons { original: Some(ps_remap::session::Original { format: 1, model: "razer-naga-pro".into(), slot: 0, taken: 0, entries: r.read_all(0).unwrap() }), ..Default::default() };
    let one = profile(&[(Layer::Standard, 0x35, key(0x05)), (Layer::Standard, 0x40, Action::Disabled)]);
    let two = profile(&[(Layer::Standard, 0x41, Action::Media { key: MediaKey::Mute })]);
    assert_eq!(apply(&mut b, Some(&one), &mut r, &[0]), 2);
    assert_eq!(apply(&mut b, Some(&two), &mut r, &[0]), 3, "two put back, one new");
    assert_eq!(sim.binding(0, 0x35, 0).data[1], 0x14);
    assert_eq!(apply(&mut b, Some(&two), &mut r, &[0]), 0, "nothing is written twice");
    apply(&mut b, None, &mut r, &[0]);
    assert!(sim.binding(0, 0x41, 0).same(naga().factory(0x41).unwrap()));
}

#[test]
fn plates_keep_their_assignments_when_swapped() {
    let sim = SimMouse::new(naga());
    let mut r = open(&sim, naga());
    let mut b = Buttons::default();
    let p = profile(&[(Layer::Standard, 0x05, key(0x10)), (Layer::Standard, 0x50, key(0x11)), (Layer::Standard, 0x40, key(0x12))]);
    apply(&mut b, Some(&p), &mut r, &[0]);
    for (plate, button, usage) in [(Panel::Two, 0x05, 0x10), (Panel::Six, 0x50, 0x11), (Panel::Twelve, 0x40, 0x12)] {
        sim.fit(Some(plate));
        assert_eq!(r.panel().unwrap(), Some(plate));
        assert_eq!(sim.binding(0, button, 0).data[1], usage);
    }
    sim.fit(None);
    assert_eq!(r.panel().unwrap(), None);
    sim.state().plate = 9;
    assert_eq!(r.panel().unwrap(), None, "an unknown value falls back to the owner's choice");
}

#[test]
fn a_failed_write_puts_everything_back() {
    let sim = SimMouse::new(naga());
    let before = sim.state().table.clone();
    let mut r = open(&sim, naga());
    let plan = Buttons::default().plan(Some(&profile(&[(Layer::Standard, 0x40, key(4)), (Layer::Standard, 0x41, key(5)), (Layer::Standard, 0x42, key(6))])), naga(), 20_000).unwrap();
    sim.state().fail_write = Some(2);
    let f = r.apply(&[0], &plan.entries).unwrap_err();
    assert!(f.restored);
    let after = sim.state().table.clone();
    assert!(before.iter().all(|(k, v)| after[k].same(*v)));
    // A mouse that accepts a write and forgets it is noticed.
    sim.state().forgetful = true;
    assert!(r.apply(&[0], &plan.entries).is_err());
}

#[test]
fn the_left_click_is_never_missing_even_halfway() {
    let left = Action::Mouse { button: MouseButton::Left };
    let sim = SimMouse::new(naga());
    let mut r = open(&sim, naga());
    let b = Buttons::default();
    let swap = profile(&[(Layer::Standard, 0x01, Action::Mouse { button: MouseButton::Right }), (Layer::Standard, 0x02, left.clone())]);
    b.guard(&swap, naga()).unwrap();
    assert_eq!(b.cautions(&swap, naga())[0].code, "left_click");
    r.apply(&[0], &b.plan(Some(&swap), naga(), 20_000).unwrap().entries).unwrap();
    let order: Vec<u8> = sim.state().writes.iter().map(|w| w[9]).collect();
    assert_eq!(order, [0x02, 0x01], "the new left click comes first");
    // No left click at all, or only on a plate that comes off, is refused.
    assert!(b.guard(&profile(&[(Layer::Standard, 0x01, Action::Disabled)]), naga()).is_err());
    assert!(b.guard(&profile(&[(Layer::Standard, 0x01, Action::Disabled), (Layer::Standard, 0x40, left)]), naga()).is_err());
}

#[test]
fn the_working_copy_is_lost_at_power_off_and_memory_is_not() {
    let sim = SimMouse::new(naga());
    let mut r = open(&sim, naga());
    let plan = Buttons::default().plan(Some(&profile(&[(Layer::Standard, 0x40, key(0x20))])), naga(), 20_000).unwrap();
    r.apply(&[0], &plan.entries).unwrap();
    sim.power_cycle();
    assert_eq!(sim.binding(0, 0x40, 0).data[1], 0x1E, "back to the stored assignment");
    r.apply(&[1, 0], &plan.entries).unwrap();
    sim.power_cycle();
    assert_eq!(sim.binding(0, 0x40, 0).data[1], 0x20);
    assert_eq!(sim.binding(2, 0x40, 0).data[1], 0x1E, "other on-board profiles are not touched");
}

#[test]
fn the_layer_button_works_on_both_layers_and_unreachable_layers_are_pointed_out() {
    let b = Buttons::default();
    let p = profile(&[(Layer::Standard, 0x53, Action::SecondaryLayer), (Layer::Secondary, 0x50, key(4))]);
    let e = b.plan(Some(&p), naga(), 20_000).unwrap().entries;
    assert_eq!(e.iter().filter(|e| e.button == 0x53).count(), 2);
    assert!(b.cautions(&p, naga()).is_empty());
    assert_eq!(b.cautions(&profile(&[(Layer::Secondary, 0x50, key(4))]), naga())[0].code, "layer");
}

#[test]
fn programs_get_a_trigger_key_each() {
    let go = |n: u8| Action::Launch { path: format!("C:/app{n}.exe"), args: String::new() };
    let b = Buttons::default();
    let set: Vec<_> = (0..12).map(|i| (Layer::Standard, 0x40 + i, go(i))).collect();
    let plan = b.plan(Some(&profile(&set)), naga(), 20_000).unwrap();
    let mut keys: Vec<u8> = plan.triggers.iter().map(|t| t.usage).collect();
    keys.dedup();
    assert_eq!((keys.len(), keys[0], keys[11]), (12, 0x68, 0x73));
    let mut more = set.clone();
    more.push((Layer::Standard, 0x50, go(12)));
    assert!(b.plan(Some(&profile(&more)), naga(), 20_000).is_err());
}

#[test]
fn a_mouse_without_the_command_is_left_alone() {
    let sim = SimMouse::new(naga());
    sim.state().blank = true;
    let mut r = open(&sim, naga());
    assert!(matches!(r.read_all(0), Err(Error::Unsupported(_))));
    sim.state().ids = vec![0, 0];
    assert!(matches!(open(&sim, naga()).buttons(), Err(Error::Unsupported(_))));
    sim.state().asleep = true;
    assert!(matches!(open(&sim, naga()).buttons(), Err(Error::NotResponding(_))));
    assert!(sim.state().writes.is_empty());
}

#[test]
fn an_unplugged_or_busy_mouse_is_reported() {
    let sim = SimMouse::new(naga());
    sim.state().busy = 3;
    let mut r = open(&sim, naga());
    assert!(r.buttons().is_ok());
    sim.state().unplugged = true;
    let plan = Buttons::default().plan(Some(&profile(&[(Layer::Standard, 0x40, key(4))])), naga(), 20_000).unwrap();
    assert!(r.apply(&[0], &plan.entries).is_err());
    sim.power_cycle();
    assert_eq!(r.apply(&[0], &plan.entries).unwrap().written, 1);
}

#[test]
fn settings_are_written_only_when_they_differ() {
    let sim = SimMouse::new(naga());
    let mut r = open(&sim, naga());
    let now = r.settings().unwrap();
    assert_eq!((now.polling, now.sleep, now.low_battery), (Some(1000), Some(300), Some(5)));
    assert_eq!(now.stages.as_ref().unwrap().dpi[1], (800, 800));
    assert!(r.apply_settings(&now, 20_000).unwrap().is_empty());
    let want = OnBoard { stages: Some(Stages { active: 1, dpi: vec![(400, 400), (1200, 1000)] }), polling: Some(500), sleep: Some(600), low_battery: Some(20) };
    assert_eq!(r.apply_settings(&want, 20_000).unwrap(), [Setting::DpiStages, Setting::Polling, Setting::Sleep, Setting::LowBattery]);
    assert_eq!(r.settings().unwrap(), want);
    let too_much = OnBoard { stages: Some(Stages { active: 0, dpi: vec![(30_000, 30_000)] }), ..Default::default() };
    assert!(r.apply_settings(&too_much, 20_000).is_err());
}

#[test]
fn a_connection_can_have_its_own_settings() {
    let mut w = Wanted { all: OnBoard { polling: Some(1000), sleep: Some(300), ..Default::default() }, ..Default::default() };
    w.only.insert("receiver".into(), OnBoard { polling: Some(500), ..Default::default() });
    assert_eq!(w.on("wired").polling, Some(1000));
    assert_eq!((w.on("receiver").polling, w.on("receiver").sleep), (Some(500), Some(300)));
    let json = serde_json::to_string(&w).unwrap();
    assert_eq!(serde_json::from_str::<Wanted>(&json).unwrap(), w);
}

#[test]
fn profiles_survive_a_restart_and_travel_as_files() {
    let root = std::env::temp_dir().join(format!("ps-remap-{}", std::process::id()));
    let st = ButtonStore::new(root.join("devices"));
    let mut b = st.load("unit-1", "razer-naga-pro").unwrap();
    let p = b.save(profile(&[(Layer::Standard, 0x40, Action::Key { mods: mods::LCTRL, usage: 6 }), (Layer::Secondary, 0x40, key(5)), (Layer::Standard, 0x41, Action::Launch { path: "C:/x.exe".into(), args: String::new() })]), naga(), 20_000).unwrap();
    b.active = Some(p.id.clone());
    st.save("unit-1", &b).unwrap();
    assert_eq!(st.load("unit-1", "").unwrap(), b);
    let copy = b.duplicate(&p.id).unwrap();
    assert_ne!(copy.id, p.id);
    b.delete(&p.id);
    assert_eq!((b.active.clone(), b.profiles.len()), (None, 1));
    let file = root.join("out.json");
    st.export(&b, &copy.id, &file).unwrap();
    let mut other = Buttons::default();
    let (got, dropped) = st.import(&mut other, naga(), 20_000, &file).unwrap();
    assert_eq!((got.layers[&Layer::Standard].len(), dropped), (1, 1), "a program from a file is not taken over");
    let viper = model("razer-viper-mini").unwrap();
    assert_eq!(st.import(&mut other, viper, 8500, &file).unwrap().1, 3, "no such buttons on this mouse");
    std::fs::write(&file, "{}").unwrap();
    assert!(st.import(&mut other, naga(), 20_000, &file).is_err());
    assert!(st.load("../up", "x").is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn programs_choose_their_profile() {
    let mut b = Buttons::default();
    let everyday = b.save(profile(&[]), naga(), 20_000).unwrap();
    let game = b.save(ButtonProfile { apps: vec!["Game.exe".into()], ..profile(&[]) }, naga(), 20_000).unwrap();
    b.active = Some(everyday.id.clone());
    assert_eq!(b.profile_for(Some("game.EXE")).unwrap().id, game.id);
    assert_eq!(b.profile_for(Some("notepad.exe")).unwrap().id, everyday.id);
    assert!(b.save(ButtonProfile { apps: vec!["GAME.exe".into()], ..profile(&[]) }, naga(), 20_000).is_err(), "one profile per program");
}
