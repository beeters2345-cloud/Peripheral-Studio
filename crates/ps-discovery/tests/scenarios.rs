//! Discovery scenarios, from HID collections to what the dashboard shows and which driver runs.
//!
//! Fixtures and their provenance (no reference data is invented):
//! * AULA F75 and Razer Naga Pro: the collections the owner's devices report, recorded on
//!   2026-12-18 with `cargo run -p ps-discovery --example enumerate` (paths shortened).
//! * AULA F75 Max: the product string Windows recorded for the owner's keyboard ("AULA F75Max",
//!   0C45:800A, four interfaces) and its vendor collection FF13:0001 (VitalyArt/Aula-F75-Max-Driver).
//! * Razer Cobra Pro, Firefly V2, BlackWidow V3, Bloody W95 Max: USB ids from the device database.
//! * Wooting 80HE, HERO 68 HE, A4Tech receiver, A4Tech 09DA:7966: product strings and ids Windows
//!   recorded for devices the owner connected; their collections are *constructed* (a boot
//!   keyboard or mouse interface plus a vendor interface), because those devices were not
//!   connected when the fixtures were made.
//! * "Unknown" keyboard and mouse: constructed.
//!
//! Everything here is simulated: no test opens a device. Physical verification is recorded
//! separately in docs/device-support.md.

use std::sync::Arc;

use ps_core::{Adapter, Collection, DeviceInfo, DeviceKind, Identity, ProbeContext};
use ps_discovery::Discovery;

fn col(dev: &str, vid: u16, pid: u16, iface: i32, page: u16, usage: u16, product: &str) -> Collection {
    Collection {
        path: format!("{dev}:{iface}:{page:04X}:{usage:04X}"),
        vid,
        pid,
        release: 0,
        interface: iface,
        usage_page: page,
        usage,
        product: product.into(),
        manufacturer: String::new(),
        serial: String::new(),
        physical_id: format!("USB\\VID_{vid:04X}&PID_{pid:04X}\\{dev}"),
    }
}

/// The owner's AULA F75 (recorded).
fn f75(dev: &str) -> Vec<Collection> {
    let p = "Gaming Keyboard";
    [(1, 1, 6), (1, 1, 0x80), (1, 0x0C, 1), (1, 0xFF00, 1), (1, 0xFF00, 1), (1, 0xFF00, 1), (1, 1, 2), (0, 1, 6)]
        .iter()
        .enumerate()
        .map(|(i, &(f, pg, u))| {
            let mut c = col(dev, 0x258A, 0x010C, f, pg, u, p);
            c.path = format!("{}#{i}", c.path);
            c.manufacturer = "BY Tech".into();
            c
        })
        .collect()
}

/// The owner's Razer Naga Pro, wired (recorded).
fn naga(dev: &str) -> Vec<Collection> {
    [(0, 0x0C, 1), (1, 0x0C, 1), (1, 1, 0x80), (2, 1, 6), (1, 1, 0), (1, 1, 0), (3, 0x59, 1), (1, 1, 6), (0, 1, 2)]
        .iter()
        .enumerate()
        .map(|(i, &(f, pg, u))| {
            let mut c = col(dev, 0x1532, 0x008F, f, pg, u, "Razer Naga Pro");
            c.path = format!("{}#{i}", c.path);
            c.manufacturer = "Razer Inc".into();
            c
        })
        .collect()
}

fn f75_max(dev: &str) -> Vec<Collection> {
    vec![col(dev, 0x0C45, 0x800A, 0, 1, 6, "AULA F75Max"), col(dev, 0x0C45, 0x800A, 3, 0xFF13, 1, "AULA F75Max")]
}

fn db_ids(id: &str, n: usize) -> (u16, u16) {
    ps_devices::get(id).unwrap().usb[n].ids().unwrap()
}

/// A device from the database, with the interfaces typical of its kind (constructed).
fn razer(dev: &str, id: &str) -> Vec<Collection> {
    let (v, p) = db_ids(id, 0);
    match ps_devices::get(id).unwrap().kind.core() {
        DeviceKind::Keyboard => vec![col(dev, v, p, 0, 1, 6, ""), col(dev, v, p, 1, 1, 6, ""), col(dev, v, p, 2, 1, 2, "")],
        DeviceKind::Mouse => vec![col(dev, v, p, 0, 1, 2, ""), col(dev, v, p, 1, 1, 6, ""), col(dev, v, p, 2, 1, 6, "")],
        _ => vec![col(dev, v, p, 0, 0xFF00, 1, "")],
    }
}

fn keyboard(dev: &str, vid: u16, pid: u16, product: &str) -> Vec<Collection> {
    vec![col(dev, vid, pid, 0, 1, 6, product), col(dev, vid, pid, 1, 1, 2, product), col(dev, vid, pid, 2, 0xFF00, 1, product)]
}

fn mouse(dev: &str, vid: u16, pid: u16, product: &str) -> Vec<Collection> {
    vec![col(dev, vid, pid, 0, 1, 2, product), col(dev, vid, pid, 1, 1, 6, product), col(dev, vid, pid, 2, 0xFF00, 1, product)]
}

fn ctx() -> ProbeContext {
    // No probes: every test is pure enumeration.
    ProbeContext { allow_probe: false, ..Default::default() }
}

fn scan(d: &mut Discovery, sets: &[Vec<Collection>]) -> Vec<DeviceInfo> {
    d.scan_collections(sets.concat(), &ctx())
}

fn find<'a>(list: &'a [DeviceInfo], vid: u16, pid: u16) -> &'a DeviceInfo {
    list.iter().find(|d| d.vid == vid && d.pid == pid).unwrap_or_else(|| panic!("{vid:04X}:{pid:04X} is missing from {:?}", list.iter().map(|d| &d.name).collect::<Vec<_>>()))
}

fn outcome(d: &Discovery, vid: u16, pid: u16) -> String {
    d.decisions.iter().find(|x| x.vid == vid && x.pid == pid).map(|x| x.outcome.clone()).unwrap_or_default()
}

#[test]
fn s01_aula_f75_gets_its_driver() {
    let mut d = Discovery::for_tests();
    let l = scan(&mut d, &[f75("a")]);
    assert_eq!(l.len(), 1, "eight collections, one device");
    assert_eq!(l[0].adapter.as_deref(), Some("aula-f75"));
    assert_eq!(l[0].interfaces, 8);
    assert_eq!(outcome(&d, 0x258A, 0x010C), "driver");
}

#[test]
fn s02_aula_f75_max_gets_the_sonix_driver_and_its_drawing() {
    let mut d = Discovery::for_tests();
    let l = scan(&mut d, &[f75_max("a")]);
    let k = find(&l, 0x0C45, 0x800A);
    assert_eq!(k.adapter.as_deref(), Some("aula-f75-max"));
    assert_eq!(k.lighting, Some(ps_core::LightingModel::PerKeyRgb));
    assert!(k.layout.as_ref().is_some_and(|l| l.keys.len() == 80 && l.keys.iter().all(|k| k.led.is_some())));
    assert_eq!(outcome(&d, 0x0C45, 0x800A), "driver");
}

#[test]
fn s03_another_keyboard_without_a_driver_stays_visible() {
    // A SONiX keyboard that is not an F75 Max (generic product string) and an unknown brand.
    let mut d = Discovery::for_tests();
    let l = scan(&mut d, &[keyboard("a", 0x0C45, 0x800A, "USB Keyboard"), keyboard("b", 0x36B0, 0x3002, "TH80")]);
    assert_eq!(l.len(), 2);
    for k in &l {
        assert_eq!(k.kind, DeviceKind::Keyboard);
        assert!(k.adapter.is_none() && k.lighting.is_none() && !k.identity.allows_writes());
        assert!(k.identity_text().contains("no driver"));
    }
    assert_eq!(outcome(&d, 0x36B0, 0x3002), "unsupported");
}

#[test]
fn s04_s05_s06_razer_cobra_pro_firefly_v2_and_a_keyboard_get_the_razer_driver() {
    let mut d = Discovery::for_tests();
    let l = scan(&mut d, &[razer("a", "razer-cobra-pro"), razer("b", "razer-firefly-v2"), razer("c", "razer-blackwidow-v3")]);
    assert_eq!(l.len(), 3);
    for id in ["razer-cobra-pro", "razer-firefly-v2", "razer-blackwidow-v3"] {
        let (v, p) = db_ids(id, 0);
        let x = find(&l, v, p);
        assert_eq!(x.definition.as_deref(), Some(id));
        assert!(x.lighting.is_some(), "{id} has a lighting model");
        assert!(!x.identity.allows_writes(), "{id}: nothing is sent before the owner permits it");
        assert_eq!(outcome(&d, v, p), "driver");
    }
    let (v, p) = db_ids("razer-firefly-v2", 0);
    assert_eq!(find(&l, v, p).kind, DeviceKind::Mousepad);
}

#[test]
fn s07_s08_bloody_models_without_a_public_protocol_stay_visible() {
    // 09DA:7966 and 09DA:704E are A4Tech devices the owner connected (one is likely the J90S or
    // the W60 Max); no driver knows them, so they must still appear.
    let mut d = Discovery::for_tests();
    let l = scan(&mut d, &[mouse("a", 0x09DA, 0x7966, "USB Device"), mouse("b", 0x09DA, 0x704E, "USB DEVICE")]);
    assert_eq!(l.len(), 2);
    for x in &l {
        assert_eq!(x.vendor, "A4Tech");
        assert!(x.adapter.is_none());
    }
    // A documented Bloody model gets the Bloody driver.
    let (v, p) = db_ids("bloody-w95-max", 0);
    let mut d = Discovery::for_tests();
    let l = scan(&mut d, &[vec![col("w", v, p, 0, 1, 2, "Bloody W95 Max"), col("w", v, p, 2, 0xFF33, 0x0578, "Bloody W95 Max")]]);
    assert_eq!(find(&l, v, p).adapter.as_deref(), Some("bloody-w95-max"));
}

#[test]
fn s09_s10_unknown_gaming_keyboard_and_mouse_are_shown() {
    let mut d = Discovery::for_tests();
    let l = scan(&mut d, &[keyboard("a", 0x31E3, 0x1400, "Wooting 80HE"), mouse("b", 0x248A, 0x1234, "Gaming Mouse")]);
    assert_eq!(find(&l, 0x31E3, 0x1400).name, "Wooting 80HE");
    assert_eq!(find(&l, 0x31E3, 0x1400).kind, DeviceKind::Keyboard);
    assert_eq!(find(&l, 0x248A, 0x1234).kind, DeviceKind::Mouse);
}

#[test]
fn s11_two_identical_devices_are_two_entries() {
    let mut d = Discovery::for_tests();
    let l = scan(&mut d, &[keyboard("one", 0x31E3, 0x1400, "Wooting 80HE"), keyboard("two", 0x31E3, 0x1400, "Wooting 80HE"), f75("x"), f75("y")]);
    assert_eq!(l.len(), 4);
    assert_eq!(l.iter().filter(|x| x.adapter.as_deref() == Some("aula-f75")).count(), 2);
}

#[test]
fn s12_s13_many_manufacturers_at_once_behind_a_hub() {
    // A hub changes nothing: each device keeps its own USB instance id.
    let mut d = Discovery::for_tests();
    let mut hub = keyboard("hub-port-3", 0x372E, 0x103E, "HERO 68 HE");
    for c in &mut hub {
        c.physical_id = "USB\\VID_372E&PID_103E\\6&HUB&0&3".into();
    }
    let l = scan(&mut d, &[f75("a"), naga("b"), f75_max("c"), razer("d", "razer-cobra-pro"), hub, mouse("e", 0x09DA, 0x7966, "USB Device")]);
    assert_eq!(l.len(), 6, "{:?}", l.iter().map(|x| &x.name).collect::<Vec<_>>());
    let mut names: Vec<&str> = l.iter().map(|x| x.name.as_str()).collect();
    let sorted = { let mut s = names.clone(); s.sort(); s };
    assert_eq!(names, sorted, "sorted by name");
    names.dedup();
    assert_eq!(names.len(), 6);
}

#[test]
fn s14_wireless_receivers_are_shown_as_receivers() {
    let mut d = Discovery::for_tests();
    let rx = vec![col("r", 0x09DA, 0x0025, 0, 1, 6, "A4tech 2.4G Wireless Device"), col("r", 0x09DA, 0x0025, 1, 1, 2, "A4tech 2.4G Wireless Device")];
    let l = scan(&mut d, &[rx]);
    assert_eq!(l[0].kind, DeviceKind::Receiver);
    assert_eq!(l[0].connection, ps_core::Connection::Receiver);
}

#[test]
fn s15_s16_unplug_replug_and_restart() {
    let mut d = Discovery::for_tests();
    assert_eq!(scan(&mut d, &[f75("a"), keyboard("b", 0x31E3, 0x1400, "Wooting 80HE")]).len(), 2);
    assert_eq!(scan(&mut d, &[f75("a")]).len(), 1, "unplugged device leaves");
    assert_eq!(scan(&mut d, &[f75("a"), keyboard("b", 0x31E3, 0x1400, "Wooting 80HE")]).len(), 2, "and comes back");
    // A fresh start finds the same devices.
    let mut fresh = Discovery::for_tests();
    let a: Vec<String> = scan(&mut d, &[f75("a"), naga("n")]).into_iter().map(|x| x.name).collect();
    let b: Vec<String> = scan(&mut fresh, &[f75("a"), naga("n")]).into_iter().map(|x| x.name).collect();
    assert_eq!(a, b);
}

/// A driver that crashes while identifying its device.
struct Broken;
impl Adapter for Broken {
    fn id(&self) -> &'static str {
        "broken"
    }
    fn claims(&self, vid: u16, _pid: u16) -> bool {
        vid == 0x31E3
    }
    fn describe(&self, _: &str, _: &[Collection], _: &ProbeContext) -> DeviceInfo {
        panic!("simulated driver failure")
    }
}

#[test]
fn s17_a_failing_driver_never_hides_its_device_or_the_others() {
    let mut adapters: Vec<Arc<dyn Adapter>> = vec![Arc::new(Broken)];
    adapters.extend(ps_discovery::adapters());
    let mut d = Discovery::for_tests_with(adapters);
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let l = scan(&mut d, &[keyboard("w", 0x31E3, 0x1400, "Wooting 80HE"), f75("a")]);
    std::panic::set_hook(prev);
    assert_eq!(l.len(), 2);
    let w = find(&l, 0x31E3, 0x1400);
    assert!(matches!(&w.identity, Identity::Deferred(t) if t.contains("simulated driver failure")));
    assert!(w.lighting.is_none() && !w.identity.allows_writes());
    assert_eq!(outcome(&d, 0x31E3, 0x1400), "driver_failed");
    assert_eq!(find(&l, 0x258A, 0x010C).adapter.as_deref(), Some("aula-f75"), "the other device is unaffected");
}

#[test]
fn s18_a_model_without_a_usable_protocol_is_recognised_not_hidden() {
    let mut d = Discovery::for_tests();
    let l = scan(&mut d, &[vec![col("p", 0x0C45, 0x800A, 0, 1, 6, "AULA-F108Pro")]]);
    assert_eq!(l[0].definition.as_deref(), Some("aula-f108-pro"));
    assert!(l[0].lighting.is_none());
    assert_eq!(outcome(&d, 0x0C45, 0x800A), "database");
}

#[test]
fn s19_a_device_whose_check_cannot_run_yet_is_still_shown() {
    // The F75 Max's identity check needs its report descriptor; with probes off it waits.
    let mut d = Discovery::for_tests();
    let l = scan(&mut d, &[f75_max("a")]);
    assert!(!l[0].identity.allows_writes());
    assert_eq!(l.len(), 1);
}

#[test]
fn system_devices_and_audio_gear_never_reach_the_dashboard() {
    let mut d = Discovery::for_tests();
    let mut touchpad = col("t", 0x2808, 0x0218, -1, 1, 2, "HIDI2C Device");
    touchpad.physical_id = "ACPI\\ASUF1208\\1".into();
    let mic = col("m", 0x0C76, 0x1716, 3, 0x0C, 1, "USB Condenser Microphone");
    let l = scan(&mut d, &[vec![touchpad, mic], f75("a")]);
    assert_eq!(l.len(), 1);
    assert_eq!(d.decisions.iter().filter(|x| x.outcome == "ignored").count(), 2);
}

trait IdentityText {
    fn identity_text(&self) -> String;
}
impl IdentityText for DeviceInfo {
    fn identity_text(&self) -> String {
        match &self.identity {
            Identity::Confirmed(t) | Identity::IdsOnly(t) | Identity::Deferred(t) | Identity::Mismatch(t) => t.clone(),
        }
    }
}
