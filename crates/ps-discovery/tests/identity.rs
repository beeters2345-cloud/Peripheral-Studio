//! One card per physical device, as the identity registry answers. Simulated only.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use ps_core::{Collection, Connection, DeviceInfo, ProbeContext};
use ps_discovery::{Discovery, Identified, Identify};

fn naga(dev: &str, over: Connection) -> Vec<Collection> {
    let d = ps_devices::get("razer-naga-pro").unwrap();
    let hex = |s: &str| u16::from_str_radix(s.trim_start_matches("0x"), 16).unwrap();
    let u = d.usb.iter().find(|u| u.connection == over).unwrap();
    [(0, 1, 2), (0, 1, 6)]
        .map(|(interface, usage_page, usage)| Collection {
            path: format!("{dev}:{interface}:{usage_page}:{usage}"),
            vid: hex(&u.vid),
            pid: hex(&u.pid),
            release: 0,
            interface,
            usage_page,
            usage,
            product: "Razer Naga Pro".into(),
            manufacturer: String::new(),
            serial: String::new(),
            physical_id: format!("USB\\VID_{:04X}&PID_{:04X}\\{dev}", hex(&u.vid), hex(&u.pid)),
        })
        .to_vec()
}

#[test]
fn the_registry_decides_what_is_one_card() {
    use Connection::*;
    // Port (part of the connection id) → physical device; None: waiting for the owner.
    type Says = BTreeMap<&'static str, Option<&'static str>>;
    let says: Arc<Mutex<Says>> = Arc::default();
    let answer = says.clone();
    let registry: Identify = Arc::new(move |list: &[&DeviceInfo]| {
        let says = answer.lock().unwrap();
        let mut out = Identified::default();
        for d in list {
            let Some((_, who)) = says.iter().find(|(port, _)| d.id.contains(**port)) else { continue };
            match who {
                Some(u) => {
                    out.physical.insert(d.id.clone(), u.to_string());
                    if *u == "mine" {
                        out.names.insert(d.id.clone(), "Desk mouse".into());
                    }
                }
                None => {
                    out.waiting.insert(d.id.clone(), String::new());
                }
            }
        }
        out
    });
    let none = ProbeContext { allow_probe: false, ..Default::default() };
    let mut d = Discovery::for_tests().identified_by(registry);
    let mut scan = |known: Says, sets: &[Vec<Collection>]| {
        *says.lock().unwrap() = known;
        d.scan_collections(sets.concat(), &none)
    };
    let (cable, air) = (naga("CABLE", Wired), naga("AIR", Receiver));

    // Linked: one card on the cable, which names the other connection and carries the owner's name.
    let linked: Says = [("CABLE", Some("mine")), ("AIR", Some("mine"))].into();
    let l = scan(linked.clone(), &[air.clone(), cable.clone()]);
    assert_eq!(l.len(), 1);
    assert_eq!((l[0].connection, l[0].standby.as_slice()), (Wired, [Receiver].as_slice()));
    assert_eq!((l[0].name.as_str(), l[0].physical.as_deref()), ("Desk mouse", Some("mine")));
    // Cable out, cable in: the same device each time.
    for sets in [vec![air.clone()], vec![cable.clone(), air.clone()], vec![cable.clone()]] {
        let l = scan(linked.clone(), &sets);
        assert_eq!((l.len(), l[0].physical.as_deref()), (1, Some("mine")));
    }
    // Kept separate: two cards, each with its own identity.
    let l = scan([("CABLE", Some("mine")), ("AIR", Some("other"))].into(), &[air.clone(), cable.clone()]);
    let mut who: Vec<_> = l.iter().map(|x| x.physical.clone().unwrap()).collect();
    who.sort();
    assert_eq!(who, ["mine", "other"]);
    assert!(l.iter().all(|x| x.standby.is_empty()));
    // Not answered yet: no second card and nothing that could be written to twice.
    let l = scan([("CABLE", Some("mine")), ("AIR", None)].into(), &[air, cable]);
    assert_eq!((l.len(), l[0].connection), (1, Wired));
}
