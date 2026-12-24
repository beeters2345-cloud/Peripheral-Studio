//! Wireless receivers, simulated: no receiver has been asked by this project yet. One function,
//! because the release channel is a process-wide setting.

use std::sync::atomic::{AtomicUsize, Ordering};

use ps_core::{Collection, Connection, DeviceInfo, Identity, ProbeContext};
use ps_discovery::Discovery;
use ps_drivers::receivers::{Family, Paired};

static ASKED: AtomicUsize = AtomicUsize::new(0);

fn answer(f: Family, _: &[Collection]) -> ps_core::Result<Vec<Paired>> {
    ASKED.fetch_add(1, Ordering::Relaxed);
    Ok(match f {
        Family::LogitechUnifying => {
            let p = |slot, id, name: Option<&str>| Paired { slot, vid: 0x046D, id, name: name.map(Into::into) };
            vec![p(1, 0x407F, Some("G502 LS")), p(2, 0x9998, Some("PRO X 60")), p(3, 0x9999, None)]
        },
        _ => Vec::new(),
    })
}

fn col(vid: u16, pid: u16, iface: i32, page: u16, usage: u16, product: &str) -> Collection {
    Collection {
        path: format!("{vid:04X}{pid:04X}:{iface}:{page:04X}:{usage:04X}"), vid, pid, interface: iface, usage_page: page, usage, product: product.into(),
        physical_id: format!("USB\\VID_{vid:04X}&PID_{pid:04X}\\1"), ..Default::default()
    }
}

fn names(l: &[DeviceInfo]) -> Vec<&str> {
    l.iter().map(|d| d.name.as_str()).collect()
}

#[test]
fn a_receiver_is_asked_only_with_permission_and_then_shows_its_devices() {
    let receiver = vec![col(0x046D, 0xC539, 0, 1, 6, "USB Receiver"), col(0x046D, 0xC539, 2, 0xFF00, 1, "USB Receiver"), col(0x046D, 0xC539, 2, 0xFF00, 2, "USB Receiver")];
    let allowed = ProbeContext { allow_probe: true, permitted: vec!["receiver-logitech".into()], ..Default::default() };
    let mut d = Discovery::for_tests();
    d.ask_receiver = answer;

    ps_devices::set_experimental(false);
    let l = d.scan_collections(receiver.clone(), &allowed);
    assert_eq!(names(&l), ["Logitech USB Receiver"]);
    assert!(!l[0].capabilities.features.iter().any(|f| f.id == "receiver-logitech"), "not offered in Stable");

    ps_devices::set_experimental(true);
    let mut d = Discovery::for_tests();
    d.ask_receiver = answer;
    let l = d.scan_collections(receiver.clone(), &ProbeContext { allow_probe: true, ..Default::default() });
    assert!(l.len() == 1 && l[0].capabilities.features.iter().any(|f| f.id == "receiver-logitech"));
    let busy = ProbeContext { processes: vec!["lghub_agent.exe".into()], ..allowed.clone() };
    assert!(matches!(d.scan_collections(receiver.clone(), &busy)[0].identity, Identity::Deferred(_)));
    assert_eq!(ASKED.load(Ordering::Relaxed), 0, "no permission, or another program is using it");

    for _ in 0..5 {
        let l = d.scan_collections(receiver.clone(), &allowed);
        assert_eq!(names(&l), ["Logitech G502 Hero Wireless", "Logitech PRO X 60", "Logitech wireless device (9999)"]);
        assert_eq!(l[0].definition.as_deref(), Some("logitech-g502-wireless-gaming-mouse"));
        assert!(l.iter().all(|x| x.connection == Connection::Receiver && x.lighting.is_none() && !x.identity.allows_writes()));
    }
    assert_eq!(ASKED.load(Ordering::Relaxed), 1, "asked once, not on every scan");

    // The same mouse on its cable: one entry, and the cable wins.
    let def = ps_devices::get("logitech-g502-wireless-gaming-mouse").unwrap();
    let (v, p) = def.usb.iter().find(|u| u.connection == Connection::Wired).unwrap().ids().unwrap();
    let mut both = receiver.clone();
    both.extend([col(v, p, 0, 1, 2, ""), col(v, p, 2, 0xFF00, 2, "")]);
    let l = d.scan_collections(both, &allowed);
    let same: Vec<_> = l.iter().filter(|x| x.definition.as_deref() == Some("logitech-g502-wireless-gaming-mouse")).collect();
    assert_eq!((same.len(), same[0].connection), (1, Connection::Wired));

    // Permission withdrawn: the receiver itself again.
    assert_eq!(names(&d.scan_collections(receiver, &ProbeContext { allow_probe: true, ..Default::default() })), ["Logitech USB Receiver"]);
}
