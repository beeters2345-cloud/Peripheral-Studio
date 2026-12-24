//! Experimental devices in both release channels, and one device seen over several connections.
//! Simulated only: no test opens a device. The release channel is a process-wide setting, so the
//! tests that change it share one test function.

use ps_core::{Collection, Connection, Identity, ProbeContext};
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

/// Boot interfaces plus the control interface the definition names.
fn device(dev: &str, d: &ps_devices::Definition, n: usize) -> Vec<Collection> {
    let (v, p) = d.usb[n].ids().unwrap();
    let product = d.usb[n].product.clone().unwrap_or_default();
    let mut c = vec![col(dev, v, p, 0, 1, 6, &product), col(dev, v, p, 1, 1, 2, &product)];
    let controls: Vec<(u16, u16, u16)> = match (d.razer(), d.direct()) {
        (Some(r), _) => vec![(r.control[0].into(), r.control[1], r.control[2])],
        (_, Some(p)) => p.controls().take(1).map(|x| (x[0].into(), x[1], x[2])).collect(),
        _ => Vec::new(),
    };
    for (i, pg, u) in controls {
        if pg == 0 {
            // The sources name only the interface: it has a single collection.
            c.retain(|x| x.interface != i32::from(i));
            c.push(col(dev, v, p, i32::from(i), 0xFF00, 1, &product));
            continue;
        }
        if !c.iter().any(|x| (x.interface, x.usage_page, x.usage) == (i32::from(i), pg, u)) {
            c.push(col(dev, v, p, i32::from(i), pg, u, &product));
        }
    }
    c
}

fn scan(sets: &[Vec<Collection>], ctx: &ProbeContext) -> Vec<ps_core::DeviceInfo> {
    Discovery::for_tests().scan_collections(sets.concat(), ctx)
}

fn untested() -> Vec<&'static ps_devices::Definition> {
    ps_devices::all().into_iter().filter(|d| (d.experimental || d.direct().is_some()) && d.controllable()).collect()
}

#[test]
fn experimental_devices_are_detection_only_in_stable_and_opt_in_in_latest() {
    let none = ProbeContext { allow_probe: false, ..Default::default() };
    let defs = untested();
    assert!(defs.len() > 200, "{}", defs.len());

    ps_devices::set_experimental(false);
    for d in &defs {
        let l = scan(&[device("a", d, 0)], &none);
        assert_eq!(l.len(), 1, "{} is one device", d.id);
        let i = &l[0];
        assert_eq!(i.definition.as_deref(), Some(d.id.as_str()));
        assert!(i.lighting.is_none(), "{}: Stable offers no control", d.id);
        assert_eq!(i.support, ps_core::SupportLevel::Untested);
        assert!(!i.identity.allows_writes());
        assert!(!i.capabilities.pages.iter().any(|p| p.id == "lighting"), "{}", d.id);
    }

    ps_devices::set_experimental(true);
    for d in &defs {
        let over = d.usb[0].connection;
        let l = scan(&[device("a", d, 0)], &none);
        assert_eq!(l.len(), 1);
        let i = &l[0];
        // Offered, labelled, and still nothing may be sent before the owner turns Sync on.
        assert!(!i.identity.allows_writes(), "{}: off until the owner turns it on", d.id);
        assert!(matches!(i.identity, Identity::IdsOnly(_) | Identity::Deferred(_)), "{}: {:?}", d.id, i.identity);
        if over == Connection::Wired {
            assert!(i.lighting.is_some(), "{}: Latest Release offers it", d.id);
            assert!(i.notices.iter().any(|n| n.starts_with("Experimental")), "{} is labelled", d.id);
            assert!(i.layout.is_some());
        }
    }
    ps_devices::set_experimental(false);
}

#[test]
fn one_mouse_on_cable_and_receiver_is_one_entry() {
    let none = ProbeContext { allow_probe: false, ..Default::default() };
    let naga = ps_devices::get("razer-naga-pro").unwrap();
    let at = |c: Connection| naga.usb.iter().position(|u| u.connection == c).unwrap();
    let (cable, air) = (device("cable", naga, at(Connection::Wired)), device("air", naga, at(Connection::Receiver)));

    // Switching between the two in any order: always one entry, on the best connection, and the
    // same adapter id, so its profile, calibration and permission stay with it.
    let mut d = Discovery::for_tests();
    let mut seen = Vec::new();
    for sets in [vec![air.clone()], vec![air.clone(), cable.clone()], vec![cable.clone()], vec![air.clone()], vec![], vec![cable.clone(), air.clone()]] {
        let l = d.scan_collections(sets.concat(), &none);
        assert_eq!(l.len(), usize::from(!sets.is_empty()));
        if let Some(i) = l.first() {
            seen.push((i.connection, i.adapter.clone()));
        }
    }
    use Connection::*;
    assert_eq!(seen.iter().map(|s| s.0).collect::<Vec<_>>(), [Receiver, Wired, Wired, Receiver, Wired]);
    assert!(seen.iter().all(|s| s.1.as_deref() == Some("razer-naga-pro")));
    let hidden = d.decisions.iter().find(|x| x.outcome == "duplicate").expect("Diagnostics explains the hidden receiver");
    assert!(hidden.reason.contains("receiver") && hidden.shown_as.is_none());

    assert!(d.scan_collections(cable.clone(), &none)[0].support == ps_core::SupportLevel::Verified);

    // Two mice of one model on two cables are two devices.
    assert_eq!(scan(&[device("one", naga, at(Wired)), device("two", naga, at(Wired))], &none).len(), 2);
}

/// Two units of one model, in every combination the USB data can and cannot tell apart.
#[test]
fn two_units_of_one_model_are_two_devices() {
    use Connection::*;
    let ctx = |separate: &[&str]| ProbeContext { allow_probe: false, separate: separate.iter().map(|s| s.to_string()).collect(), ..Default::default() };
    let naga = ps_devices::get("razer-naga-pro").unwrap();
    let at = |c: Connection| naga.usb.iter().position(|u| u.connection == c).unwrap();
    let unit = |dev: &str, c: Connection, serial: &str| {
        let mut d = device(dev, naga, at(c));
        d.iter_mut().for_each(|x| x.serial = serial.into());
        d
    };
    let show = |sets: &[Vec<Collection>], c: &ProbeContext| {
        let l = scan(sets, c);
        let mut v: Vec<(Connection, Option<bool>)> = l.iter().map(|d| (d.connection, d.twin.as_ref().map(|t| t.separate))).collect();
        v.sort_by_key(|x| x.0 as u8);
        assert!(l.iter().map(|d| &d.id).collect::<std::collections::BTreeSet<_>>().len() == l.len());
        v
    };
    let (none, two) = (ctx(&[]), ctx(&["razer-naga-pro"]));
    // Nothing tells one mouse from two: one entry that says so, until the owner answers.
    assert_eq!(show(&[unit("a", Wired, ""), unit("b", Receiver, "")], &none), [(Wired, Some(false))]);
    assert_eq!(show(&[unit("a", Wired, ""), unit("b", Receiver, "")], &two), [(Wired, Some(true)), (Receiver, None)]);
    // The answer for one model changes no other model.
    assert_eq!(show(&[unit("a", Wired, ""), unit("b", Receiver, "")], &ctx(&["aula-f75"])), [(Wired, Some(false))]);
    // One serial number on both: certainly one mouse, whatever the owner said, and no question.
    assert_eq!(show(&[unit("a", Wired, "PM2142H09"), unit("b", Receiver, "PM2142H09")], &two), [(Wired, None)]);
    // Different or meaningless serial numbers prove nothing (a receiver reports its own).
    assert_eq!(show(&[unit("a", Wired, "PM2142H09"), unit("b", Receiver, "RC7781K20")], &none), [(Wired, Some(false))]);
    assert_eq!(show(&[unit("a", Wired, "000000000000"), unit("b", Receiver, "000000000000")], &two), [(Wired, Some(true)), (Receiver, None)]);
    // More receivers than cables: at least one more mouse, and no way to say which.
    assert_eq!(show(&[unit("a", Wired, ""), unit("b", Receiver, ""), unit("c", Receiver, "")], &none).len(), 3);
    // Each cable accounts for one receiver.
    assert_eq!(show(&[unit("a", Wired, ""), unit("b", Wired, ""), unit("c", Receiver, "")], &none).len(), 2);
    assert_eq!(show(&[unit("a", Wired, ""), unit("b", Wired, ""), unit("c", Receiver, "")], &two).len(), 3);
    // Two units sharing one constant serial number stay two, on any connection.
    assert_eq!(show(&[unit("a", Wired, "SAME12345X"), unit("b", Wired, "SAME12345X"), unit("c", Receiver, "SAME12345X"), unit("d", Receiver, "SAME12345X")], &two).len(), 4);
    // Two receivers, no cable.
    assert_eq!(show(&[unit("a", Receiver, ""), unit("b", Receiver, "")], &none), [(Receiver, None), (Receiver, None)]);
}

/// Several identical units keep their ids (sessions) while one of them comes and goes.
#[test]
fn identical_units_keep_their_identity_when_one_leaves() {
    let none = ProbeContext { allow_probe: false, ..Default::default() };
    for d in ["razer-naga-pro", "aula-f75", "razer-huntsman-elite"] {
        let def = ps_devices::get(d).unwrap();
        let mut s = Discovery::for_tests();
        let (a, b) = (device("one", def, 0), device("two", def, 0));
        let both = s.scan_collections([a.clone(), b.clone()].concat(), &none);
        assert_eq!(both.len(), 2, "{d}");
        let left = s.scan_collections(b.clone(), &none);
        assert_eq!((left.len(), &left[0].id), (1, &b[0].physical_id), "{d}");
        assert_eq!(s.scan_collections([b, a].concat(), &none).iter().map(|x| &x.id).collect::<Vec<_>>(), both.iter().map(|x| &x.id).collect::<Vec<_>>());
    }
}

#[test]
fn unknown_devices_are_never_merged_and_get_catalogue_names() {
    let none = ProbeContext { allow_probe: false, ..Default::default() };
    let kb = |dev: &str, vid, pid, product: &str| vec![col(dev, vid, pid, 0, 1, 6, product), col(dev, vid, pid, 1, 0xFF00, 1, product)];
    let l = scan(&[kb("a", 0x36B0, 0x3002, "TH80"), kb("b", 0x36B0, 0x3002, "TH80 2.4G Wireless")], &none);
    assert_eq!(l.len(), 2, "two unknown devices stay two");
    assert!(l.iter().all(|d| d.support == ps_core::SupportLevel::Unknown));
    // 046A:00D3 gives no useful name itself; the catalogue knows it. A name the device gives wins.
    let l = scan(&[kb("a", 0x046A, 0x00D3, "Gaming Keyboard"), kb("b", 0x046A, 0x00D3, "My Own Board")], &none);
    let names: Vec<_> = l.iter().map(|d| d.name.as_str()).collect();
    assert!(names.contains(&"Cherry MX 1.0 FL RGB Keyboard"), "{names:?}");
    assert!(names.iter().any(|n| n.ends_with("My Own Board")), "{names:?}");
    assert!(l.iter().all(|d| d.support == ps_core::SupportLevel::Known));
    assert!(l.iter().all(|d| d.lighting.is_none() && !d.identity.allows_writes()));
}
