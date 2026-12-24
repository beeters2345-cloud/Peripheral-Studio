//! Standard lighting interfaces (HID LampArray), simulated: none has been tested on a device.

use ps_core::{Collection, DeviceKind, Identity, LightingModel, ProbeContext};
use ps_discovery::Discovery;
use ps_drivers::lamparray::{Description, Lamp, adapter_id};

fn read(_: &[Collection]) -> ps_core::Result<Description> {
    let lamps = (0..60u16).map(|i| Lamp { id: i, x: 10_000 + u32::from(i % 15) * 19_050, y: 10_000 + u32::from(i / 15) * 19_050, purposes: 1, programmable: true, key: if i < 26 { 4 + i as u8 } else { 0 } });
    Ok(Description { kind: 1, width: 300_000, height: 90_000, interval_us: 10_000, lamps: lamps.collect() })
}

fn cols(physical: &str) -> Vec<Collection> {
    let c = |iface, page, usage| Collection { path: format!("{physical}:{iface}:{page:X}"), vid: 0x05AF, pid: 0x666A, interface: iface, usage_page: page, usage, physical_id: physical.into(), ..Default::default() };
    vec![c(0, 0x59, 1), c(1, 0xFF00, 1)]
}

/// The experimental switch is global; tests that change it take turns.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn a_standard_lighting_device_is_offered_and_draws_itself_once_allowed() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let id = adapter_id(0x05AF, 0x666A);
    let allowed = ProbeContext { allow_probe: true, permitted: vec![id.clone()], ..Default::default() };
    let laptop = asus_tuf_a14::SystemModel { product: "Predator PH16-72".into(), ..Default::default() };
    let start = || {
        let mut d = Discovery::for_tests().on_computer(laptop.clone());
        d.read_lamps = read;
        d
    };

    ps_devices::set_experimental(false);
    assert!(start().scan_collections(cols("HID\\built-in"), &allowed).is_empty(), "Stable leaves it alone");

    ps_devices::set_experimental(true);
    let mut d = start();
    let l = d.scan_collections(cols("HID\\built-in"), &ProbeContext { allow_probe: true, ..Default::default() });
    assert_eq!((l.len(), l[0].name.as_str(), l[0].adapter.as_deref()), (1, "Predator PH16-72 lighting", Some(id.as_str())));
    assert!(l[0].lighting.is_none() && l[0].layout.is_none() && !l[0].identity.allows_writes());

    let l = d.scan_collections(cols("HID\\built-in"), &allowed);
    assert!(matches!(l[0].identity, Identity::Confirmed(_)));
    assert_eq!((l[0].kind, l[0].lighting.clone()), (DeviceKind::Keyboard, Some(LightingModel::PerKeyRgb)));
    assert_eq!(l[0].layout.as_ref().unwrap().keys.len(), 60);
    assert!(l[0].capabilities.pages.iter().any(|p| p.id == "studio"), "the same editor as every other device");
    assert_eq!(l[0].support, ps_core::SupportLevel::Untested);
}

#[test]
fn a_laptop_controller_is_offered_and_asked_only_once_allowed() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let c = |iface, page, usage| Collection { path: format!("leg:{iface}:{page:X}"), vid: 0x048D, pid: 0xC197, interface: iface, usage_page: page, usage, physical_id: "USB\\VID_048D&PID_C197\\1".into(), ..Default::default() };
    let cols = || vec![c(0, 0xFF89, 7), c(0, 0xFF89, 0xCC)];
    let laptop = asus_tuf_a14::SystemModel { product: "Legion Pro 7 16IAX10H".into(), ..Default::default() };
    let start = || {
        let mut d = Discovery::for_tests().on_computer(laptop.clone());
        d.read_laptop = |_| Err(ps_core::Error::Unsupported("this laptop's lighting controller is of another kind".into()));
        d
    };
    ps_devices::set_experimental(true);
    let l = start().scan_collections(cols(), &ProbeContext { allow_probe: true, ..Default::default() });
    assert_eq!((l.len(), l[0].name.as_str(), l[0].vendor.as_str(), l[0].adapter.as_deref()), (1, "Legion Pro 7 16IAX10H lighting", "Lenovo", Some("laptop-lenovo-048d-c197")));
    assert!(l[0].lighting.is_none() && !l[0].identity.allows_writes());
    let allowed = ProbeContext { allow_probe: true, permitted: vec!["laptop-lenovo-048d-c197".into()], ..Default::default() };
    let l = start().scan_collections(cols(), &allowed);
    assert!(matches!(&l[0].identity, Identity::Mismatch(m) if m.contains("another kind")), "{:?}", l[0].identity);
    assert!(l[0].lighting.is_none());
    let busy = ProbeContext { processes: vec!["lenovovantage.exe".into()], ..allowed };
    let l = start().scan_collections(cols(), &busy);
    assert_eq!(l[0].conflicts, ["Lenovo Vantage"], "nothing is asked while the maker's program runs");
}
