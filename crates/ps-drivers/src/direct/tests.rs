//! Every direct driver against pretend devices. These tests show that the reports match the
//! published protocol facts and that nothing dangerous can leave; they do not show that a real
//! device behaves the same way.

use std::collections::HashMap;

use ps_core::{Collection, Connection};
use ps_devices::{Definition, DirectDriver as D, Protocol};
use ps_hid::mock::{Mock, Sent};

use super::*;

fn defs() -> Vec<&'static Definition> {
    ps_devices::all().into_iter().filter(|d| d.direct().is_some()).collect()
}

fn def(id: &str) -> &'static Definition {
    ps_devices::get(id).unwrap_or_else(|| panic!("{id} is missing"))
}

/// Answers like the device the definition describes.
fn device(d: &Definition) -> Mock {
    match d.direct().unwrap().driver {
        // By number: the device lists zones 0 to the last one drawn. By location: the drawn ones.
        D::LogitechZones if d.direct().unwrap().opt("by_index", 0) != 0 => Mock::replying(hidpp((0..slots(d)).collect(), true)),
        D::LogitechZones => Mock::replying(hidpp(used_leds(d), true)),
        D::LogitechPerKey | D::LogitechPerKeyV2 => Mock::replying(hidpp(vec![1, 2], true)),
        D::CorsairBragi => {
            let pid = d.usb[0].ids().unwrap().1.to_le_bytes();
            Mock::replying(move |r| Some(vec![0, r[2], 0, pid[0], pid[1], 0]))
        }
        _ => Mock::new(),
    }
}

/// A HID++ 2.0 device with zones at these locations. Features: 8071 at 5 (when `v2`), 8070 at 6,
/// 8080 at 7, 8081 at 8.
fn hidpp(zones: Vec<u16>, v2: bool) -> impl FnMut(&[u8]) -> Option<Vec<u8>> + Send {
    move |r| {
        if r[0] == 0x12 || (r[2] == 7 && r[3] >> 4 == 3) {
            return None;
        }
        let (feature, f, a) = (r[2], r[3] >> 4, &r[4..]);
        let mut p = [0u8; 16];
        match (feature, f) {
            (0, 0) => {
                p[0] = match u16::from_be_bytes([a[0], a[1]]) {
                    0x8071 if v2 => 5,
                    0x8070 => 6,
                    0x8080 => 7,
                    0x8081 => 8,
                    _ => 0,
                }
            }
            (5, 0) if a[0] == 0xFF => p[2] = zones.len() as u8,
            (5, 0) if a[1] == 0xFF => p[2..5].copy_from_slice(&[0, zones[a[0] as usize] as u8, 2]),
            (6, 0) => p[0] = zones.len() as u8,
            (6, 1) => p[1..4].copy_from_slice(&[0, zones[a[0] as usize] as u8, 2]),
            // Effect 0 is off, effect 1 one fixed colour.
            (5, 0) | (6, 2) => p[3] = a[1],
            _ => {}
        }
        let mut out = vec![0x11, r[1], r[2], r[3]];
        out.extend(p);
        Some(out)
    }
}

/// A started driver, its device, and what starting sent.
fn start(d: &Definition, m: &Mock, c: Connection) -> (Direct, Vec<Sent>) {
    let mut x = Direct::new(d, c, Box::new(m.clone())).unwrap_or_else(|e| panic!("{}: {e}", d.id));
    x.with(|w, io| w.begin(io)).unwrap_or_else(|e| panic!("{}: {e}", d.id));
    x.started = true;
    (x, m.take())
}

/// The reports of one frame.
fn show(x: &mut Direct, m: &Mock, c: &[Px]) -> Vec<Sent> {
    let mut c = c.to_vec();
    c.resize(x.slots, [0; 3]);
    x.with(|w, io| w.frame(io, &c)).unwrap();
    m.take()
}

fn hex(s: &[Sent], bytes: usize) -> Vec<String> {
    s.iter().map(|r| r.bytes()[..bytes.min(r.bytes().len())].iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")).collect()
}

fn lit(n: usize, slot: usize, px: Px) -> Vec<Px> {
    let mut c = vec![[0; 3]; n];
    c[slot] = px;
    c
}

#[test]
fn every_definition_starts_streams_and_stops() {
    let all = defs();
    assert!(all.len() >= 160, "{}", all.len());
    for d in all {
        let m = device(d);
        let mut x = Direct::new(d, Connection::Wired, Box::new(m.clone())).unwrap_or_else(|e| panic!("{}: {e}", d.id));
        assert!(m.take().is_empty(), "{}: opening alone must send nothing", d.id);
        let c = vec![[10, 20, 30]; usize::from(slots(d))];
        assert_eq!(x.frame(&c).unwrap_or_else(|e| panic!("{}: {e}", d.id)), FrameResult::Sent, "{}", d.id);
        assert_eq!(x.frame(&c).unwrap(), FrameResult::TooSoon, "{}", d.id);
        assert!(!m.take().is_empty());
        x.release().unwrap();
        m.take();
        drop(x);
        assert!(m.take().is_empty(), "{}: control is given back once", d.id);
    }
}

/// Lighting one light must differ from dark and from every other light: no two drawn keys share
/// a place in the frame, and no drawn key is left out of it.
#[test]
fn every_drawn_light_has_its_own_place_in_the_frame() {
    for d in defs() {
        let m = device(d);
        let (mut x, _) = start(d, &m, Connection::Wired);
        let n = usize::from(slots(d));
        let mut seen: HashMap<Vec<Vec<u8>>, u16> = HashMap::new();
        let bytes = |s: Vec<Sent>| s.iter().map(|r| r.bytes().to_vec()).collect::<Vec<_>>();
        // Twice: drivers that skip unchanged zones then send every zone.
        let mut frame = |c: &[Px]| {
            show(&mut x, &m, c);
            bytes(show(&mut x, &m, c))
        };
        seen.insert(frame(&vec![[0; 3]; n]), u16::MAX);
        for l in used_leds(d) {
            if let Some(o) = seen.insert(frame(&lit(n, usize::from(l), [1, 2, 3])), l) {
                panic!("{}: lights {l} and {o} send the same frame", d.id);
            }
        }
    }
}

#[test]
fn the_guard_stops_everything_a_driver_did_not_declare() {
    let m = Mock::new();
    for d in defs() {
        let p = d.direct().unwrap();
        let w = wire(d, p, Connection::Wired).unwrap();
        let mut io: Box<dyn HidIo> = Box::new(m.clone());
        let mut g = Guard { io: io.as_mut(), driver: p.driver, rules: w.rules() };
        // Unknown command, and a known command with the wrong length.
        assert!(g.write(65, &[0, 0xF7, 0x01]).is_err() && g.feature(65, &[0, 0xF7, 0x01]).is_err(), "{}", d.id);
        assert!(g.write(32, &[0, 0x07, 0x22]).is_err());
    }
    let banned: &[(D, &[u8])] = &[
        (D::AsusKeys, &[0, 0x50, 0x55]),
        (D::AsusMouse, &[0, 0x50, 0x03]),
        (D::CoolerMasterMm711, &[0, 0x50, 0x55]),
        (D::CorsairLegacyMouse, &[0, 0x07, 0x13]),
        (D::CorsairLegacyKeyboard, &[0, 0x0C, 0x00]),
        (D::CorsairBragi, &[0, 0x08, 0x01, 0x02]),
        (D::SteelseriesAerox, &[0, 0x2D]),
        (D::SteelseriesAerox, &[0, 0x11]),
        (D::SteelseriesRival3, &[0, 0x09]),
        (D::SteelseriesRival5, &[0, 0x59]),
    ];
    for (d, r) in banned {
        assert!(forbidden_report(*d, r), "{d:?} {r:02X?}");
    }
    assert!(m.take().is_empty());
}

#[test]
fn no_definition_names_a_forbidden_interface() {
    for d in defs() {
        assert!(d.direct().unwrap().controls().all(|c| c[1] != 0xFF68), "{}", d.id);
        assert!(!d.id.starts_with("aula"));
    }
}

#[test]
fn the_control_interface_must_be_unambiguous() {
    let d = def("corsair-harpoon-rgb");
    let p = d.direct().unwrap();
    let c = |interface, usage_page, usage| Collection { interface, usage_page, usage, ..Default::default() };
    assert!(control_collection(p, &[c(1, 0xFFC2, 4), c(0, 1, 2)]).is_ok());
    assert!(control_collection(p, &[c(0, 0xFFC2, 4)]).is_err(), "wrong interface");
    assert!(control_collection(p, &[c(1, 0xFFC2, 4), c(1, 0xFFC2, 4)]).is_err(), "two candidates");
    assert!(control_collection(p, &[]).is_err());
}

#[test]
fn unplugging_is_an_error_and_never_a_panic() {
    for d in defs() {
        let m = device(d);
        let (mut x, _) = start(d, &m, Connection::Wired);
        m.unplug();
        assert!(x.frame(&[[1; 3]]).is_err(), "{}", d.id);
    }
}

#[test]
fn unchanged_frames_are_not_resent() {
    let d = def("steelseries-rival-5");
    let m = Mock::new();
    let mut x = Direct::new(d, Connection::Wired, Box::new(m.clone())).unwrap();
    x.interval = Duration::ZERO;
    let c = [[1, 2, 3]; 10];
    assert_eq!(x.frame(&c).unwrap(), FrameResult::Sent);
    assert_eq!(x.frame(&c).unwrap(), FrameResult::Unchanged);
    assert_eq!(x.frame(&[[9; 3]; 10]).unwrap(), FrameResult::Sent);
    assert_eq!(m.take().len(), 2);
}

#[test]
fn wireless_needs_a_definition_that_allows_it() {
    assert!(Direct::new(def("corsair-harpoon-rgb"), Connection::Receiver, Box::new(Mock::new())).is_err());
    for d in defs() {
        assert!(Direct::new(d, Connection::Bluetooth, Box::new(Mock::new())).is_err(), "{}", d.id);
    }
}

// ---- the published packets, by family ------------------------------------------------------------

#[test]
fn corsair_legacy() {
    let m = Mock::new();
    let (mut x, begin) = start(def("corsair-harpoon-rgb"), &m, Connection::Wired);
    assert_eq!(hex(&begin, 7), ["00 07 05 02 00 01 00"]);
    assert_eq!(hex(&show(&mut x, &m, &lit(4, 3, [0xFF, 0x80, 0x01])), 10), ["00 07 22 01 00 03 FF 80 01 00"]);
    drop(x);
    assert_eq!(hex(&m.take(), 6), ["00 07 05 01 00 01"]);

    let (mut x, begin) = start(def("corsair-k70-rgb"), &m, Connection::Wired);
    assert_eq!(hex(&begin, 6), ["00 07 05 02 00 03"], "older boards need no typing map");
    // Escape is key 0; the red plane comes first.
    let f = show(&mut x, &m, &[[0x11, 0x22, 0x33]]);
    assert_eq!(f.len(), 12);
    assert_eq!(hex(&f[..4], 6), ["00 7F 01 3C 00 11", "00 7F 02 3C 00 00", "00 7F 03 18 00 00", "00 07 28 01 03 01"]);
    assert_eq!(hex(&f[11..], 6), ["00 07 28 03 03 02"]);
    drop(x);
    m.take();

    let (_x, begin) = start(def("corsair-k95-rgb-platinum"), &m, Connection::Wired);
    let b = hex(&begin, 9);
    assert_eq!(b[..4], ["00 07 04 02 00 00 00 00 00", "00 07 05 02 00 03 00 00 00", "00 0E 01 00 00 00 00 00 00", "00 07 05 08 00 01 00 00 00"]);
    assert_eq!(b[4], "00 07 40 1E 00 00 C0 01 C0");
    assert_eq!(b.len(), 8, "120 keys in four packets keep typing");
}

#[test]
fn corsair_bragi() {
    // K100: one 1025-byte report with 12 00 and RGB triplets, endpoint 22.
    let d = def("corsair-k100-mx-red");
    let m = device(d);
    let (mut x, begin) = start(d, &m, Connection::Wired);
    assert_eq!(hex(&begin, 6), ["00 08 02 12 00 00", "00 08 01 03 00 02", "00 08 05 01 00 00", "00 08 0D 00 22 00"]);
    let f = show(&mut x, &m, &[[0; 3], [1, 2, 3]]);
    assert_eq!(f.len(), 1);
    // 189 lights × 3 + 2 = 569 = 0x0239.
    assert_eq!(hex(&f, 16), ["00 08 06 00 39 02 00 00 12 00 00 00 00 01 02 03"]);
    drop(x);
    assert_eq!(hex(&m.take(), 6), ["00 08 05 01 00 00", "00 08 01 03 00 01"]);

    // K60: 65-byte reports, planes of 123 lights: 369 = 0x0171 bytes, 57 in the first report.
    let d = def("corsair-k60-rgb-pro");
    let m = device(d);
    let (mut x, _) = start(d, &m, Connection::Wired);
    let f = show(&mut x, &m, &[[7, 8, 9]]);
    assert_eq!(hex(&f[..1], 9), ["00 08 06 00 71 01 00 00 07"]);
    assert_eq!(f.len(), 1 + (369usize - 57).div_ceil(61));
    let data: Vec<u8> = f.iter().enumerate().flat_map(|(i, r)| r.bytes()[if i == 0 { 8 } else { 4 }..].to_vec()).collect();
    assert_eq!((data[0], data[123], data[246]), (7, 8, 9));

    // Behind a receiver every command goes to the paired device (09).
    let d = def("corsair-dark-core-rgb-pro-se");
    let m = device(d);
    let (_x, begin) = start(d, &m, Connection::Receiver);
    assert!(begin.iter().all(|r| r.bytes()[1] == 9));

    // A device that calls itself something else gets nothing but the question.
    let m = Mock::replying(|_| Some(vec![0, 2, 0, 0xAA, 0xBB]));
    let mut x = Direct::new(def("corsair-mm700"), Connection::Wired, Box::new(m.clone())).unwrap();
    assert!(x.frame(&[[1; 3]]).is_err());
    assert_eq!(m.take().iter().filter(|r| r.bytes()[2] == 6).count(), 0);
}

#[test]
fn corsair_void() {
    let m = Mock::new();
    let (mut x, _) = start(def("corsair-void-pro-usb"), &m, Connection::Wired);
    let f = show(&mut x, &m, &[[1, 2, 3], [4, 5, 6]]);
    assert_eq!(hex(&f, 13), ["C8 01 00", "CB 06 1C 01 16 02 17 03 1D 04 18 05 19"]);
    assert_eq!(f[1].bytes()[13], 6);
    assert_eq!(show(&mut x, &m, &[[1; 3]; 2]).len(), 1, "control is renewed once a second, not every frame");
}

#[test]
fn logitech_zones() {
    let d = def("logitech-g502-hero-gaming-mouse");
    // 8070: function 3, volatile flag 0 at the end.
    let m = Mock::replying(hidpp(vec![1, 2], false));
    let (mut x, begin) = start(d, &m, Connection::Wired);
    assert_eq!(hex(&begin[..2], 6), ["11 FF 00 0A 80 71", "11 FF 00 0A 80 70"]);
    assert_eq!(hex(&begin[begin.len() - 1..], 6), ["11 FF 06 8A 01 01"]);
    let f = show(&mut x, &m, &lit(3, 2, [1, 2, 3]));
    assert_eq!(hex(&f, 17), ["11 FF 06 3A 00 01 00 00 00 00 00 00 00 00 00 00 00", "11 FF 06 3A 01 01 01 02 03 00 00 00 00 00 00 00 00"]);
    drop(x);
    assert_eq!(hex(&m.take(), 6), ["11 FF 06 8A 00 00"]);
    // 8071: function 1, and 1 means volatile.
    let m = Mock::replying(hidpp(vec![1, 2], true));
    let (mut x, begin) = start(d, &m, Connection::Wired);
    assert_eq!(hex(&begin[begin.len() - 1..], 7), ["11 FF 05 5A 01 03 05"]);
    let f = show(&mut x, &m, &lit(3, 1, [1, 2, 3]));
    assert_eq!(hex(&f[..1], 17), ["11 FF 05 1A 00 01 01 02 03 00 00 00 00 00 00 00 01"]);
}

#[test]
fn logitech_keys() {
    let d = def("logitech-g513");
    let m = device(d);
    let (mut x, begin) = start(d, &m, Connection::Wired);
    assert_eq!(hex(&begin, 6), ["11 FF 00 0A 80 80"]);
    // A is key code 04, the first record.
    let f = show(&mut x, &m, &lit(5, 4, [1, 2, 3]));
    assert_eq!(hex(&f[..1], 12), ["12 FF 07 3A 00 01 00 0E 04 01 02 03"]);
    assert_eq!(f[0].bytes().len(), 64);
    assert_eq!(hex(&f[f.len() - 1..], 4), ["11 FF 07 5A"]);

    let d = def("logitech-g815-rgb-mechanical-gaming-keyboard");
    let m = device(d);
    let (mut x, _) = start(d, &m, Connection::Wired);
    let f = show(&mut x, &m, &lit(2, 1, [1, 2, 3]));
    // 114 dark lights in packets of 13 (one short one), A on its own, commit.
    assert_eq!(hex(&f[..1], 7), ["11 FF 08 6A 00 00 00"]);
    let single = f.iter().find(|r| r.bytes()[3] == 0x1A).unwrap();
    assert!(single.bytes()[4..].chunks(4).any(|c| c == [1, 1, 2, 3]), "A is light 1");
    assert_eq!(hex(&f[f.len() - 1..], 4), ["11 FF 08 7A"]);
}

#[test]
fn asus() {
    let m = Mock::new();
    // Escape is key 0.
    let (mut x, begin) = start(def("asus-rog-strix-scope"), &m, Connection::Wired);
    assert!(begin.is_empty());
    let f = show(&mut x, &m, &[[1, 2, 3]]);
    assert_eq!(hex(&f[..1], 9), ["00 C0 81 0E 00 00 01 02 03"]);
    assert_eq!(f.len(), 104usize.div_ceil(14));
    drop(x);
    assert!(m.take().is_empty());

    let (mut x, _) = start(def("asus-rog-keris"), &m, Connection::Wired);
    let f = show(&mut x, &m, &[[1, 2, 3], [4, 5, 6]]);
    assert_eq!(hex(&f, 10), ["00 51 28 00 00 00 04 01 02 03", "00 51 28 01 00 00 04 04 05 06"]);
    assert_eq!(show(&mut x, &m, &[[1, 2, 3], [7, 5, 6]]).len(), 1, "only the zone that changed");

    let (mut x, _) = start(def("asus-rog-chakram-x"), &m, Connection::Wired);
    let f = show(&mut x, &m, &[[1, 2, 3]; 9]);
    assert_eq!(hex(&f, 9), ["00 51 29 05 00 00 01 02 03", "00 51 29 04 00 05 01 02 03"]);

    let (mut x, _) = start(def("asus-rog-throne"), &m, Connection::Wired);
    assert_eq!(hex(&show(&mut x, &m, &[[1, 2, 3]; 18]), 9), ["00 C0 81 00 00 00 01 02 03", "00 C0 81 01 00 00 01 02 03"]);
    let (mut x, _) = start(def("asus-rog-balteus"), &m, Connection::Wired);
    assert_eq!(hex(&show(&mut x, &m, &[[1, 2, 3]; 15]), 9), ["EE C0 81 00 00 00 01 02 03"]);
}

#[test]
fn hyperx() {
    let m = Mock::new();
    let (mut x, _) = start(def("hyperx-alloy-origins"), &m, Connection::Wired);
    let f = show(&mut x, &m, &[[1, 2, 3]]);
    assert_eq!(f.len(), 10);
    assert_eq!(hex(&f[..2], 10), ["00 04 F2 00 00 00 00 00 00 09", "00 81 01 02 03 81 00 00 00 81"]);
    let (mut x, _) = start(def("hyperx-pulsefire-surge"), &m, Connection::Wired);
    let f = show(&mut x, &m, &lit(33, 32, [1, 2, 3]));
    assert_eq!((f[0].bytes().len(), &f[0].bytes()[..4], &f[0].bytes()[0x6C..0x6F]), (264, &[7, 0x14, 0, 0xA0][..], &[1, 2, 3][..]));
    let (mut x, _) = start(def("hyperx-pulsefire-raid"), &m, Connection::Wired);
    assert_eq!(hex(&show(&mut x, &m, &[[1, 2, 3], [4, 5, 6]]), 9), ["07 0A 01 02 03 04 05 06 A0"]);
    let (mut x, _) = start(def("hyperx-pulsefire-haste"), &m, Connection::Wired);
    assert_eq!(hex(&show(&mut x, &m, &[[1, 2, 3]]), 10), ["00 04 F2 00 00 00 00 00 02 00", "00 81 01 02 03 00 00 00 02 00"]);
    let (mut x, _) = start(def("hyperx-alloy-fps-rgb"), &m, Connection::Wired);
    assert_eq!(hex(&show(&mut x, &m, &[[1, 2, 3]; 2]), 6), ["07 16 01 A0 01 01", "07 16 02 A0 02 02", "07 16 03 A0 03 03"]);
}

#[test]
fn steelseries() {
    let m = Mock::new();
    let one = |id: &str, c: &[Px], n: usize| {
        let (mut x, _) = start(def(id), &m, Connection::Wired);
        hex(&show(&mut x, &m, c), n)
    };
    assert_eq!(one("steelseries-aerox-3-wired", &[[1, 2, 3], [4, 5, 6], [7, 8, 9]], 12), ["00 21 01 01 02 03 00 00 00 00 00 00", "00 21 02 00 00 00 04 05 06 00 00 00", "00 21 04 00 00 00 00 00 00 07 08 09"]);
    assert_eq!(one("steelseries-rival-5", &[[1, 2, 3]], 7), ["00 21 FF 03 01 02 03"]);
    assert_eq!(one("steelseries-rival-3", &[[1, 2, 3]], 8)[0], "00 05 00 01 01 02 03 64");
    assert_eq!(one("steelseries-rival-100", &[[1, 2, 3]], 7), ["00 05 00 01 02 03 00"]);
    assert_eq!(one("steelseries-rival-300", &[[1, 2, 3], [4, 5, 6]], 6), ["00 08 01 01 02 03", "00 08 02 04 05 06"]);
    assert_eq!(one("steelseries-apex-3-tkl", &[[1, 2, 3]], 6), ["00 21 FF 01 02 03"]);
    assert_eq!(one("steelseries-apex-m750", &[[1, 2, 3]], 12), ["00 00 00 01 8E 01 03 06 16 01 02 03"]);
}

#[test]
fn roccat_cooler_master_and_evga() {
    let m = Mock::new();
    let (mut x, begin) = start(def("roccat-kone-aimo"), &m, Connection::Wired);
    assert_eq!(hex(&begin, 6), ["0E 06 01 01 00 FF"]);
    assert_eq!(hex(&show(&mut x, &m, &[[1, 2, 3], [4, 5, 6]]), 10), ["0D 2E 01 02 03 00 04 05 06 00"]);
    drop(x);
    assert_eq!(hex(&m.take(), 6), ["0E 06 01 00 00 FF"]);
    let (mut x, _) = start(def("roccat-kone-xp"), &m, Connection::Wired);
    let f = show(&mut x, &m, &[[1, 2, 3]]);
    assert_eq!((hex(&f, 8), f[0].bytes().len()), (vec!["0D 7A 01 02 03 FF FF FF".to_string()], 122));
    drop(x);
    let (mut x, _) = start(def("cooler-master-mm711"), &m, Connection::Wired);
    assert_eq!(hex(&show(&mut x, &m, &[[1, 2, 3], [4, 5, 6]]), 11), ["00 51 A8 00 00 01 02 03 04 05 06"]);
    let (mut x, _) = start(def("evga-z15-keyboard"), &m, Connection::Wired);
    let f = show(&mut x, &m, &[[1, 2, 3]]);
    let b = f[0].bytes();
    assert_eq!((b.len(), &b[..4], &b[8..12]), (792, &[6, 0xEA, 2, 1][..], &[0xFF, 1, 2, 3][..]));
    assert_eq!(b[7..].iter().fold(0u8, |s, x| s.wrapping_add(*x)), 0, "the checksum balances the colours");
}

#[test]
fn every_driver_has_a_device_or_is_known_to_be_spare() {
    let used: std::collections::HashSet<_> = defs().iter().map(|d| d.direct().unwrap().driver).collect();
    assert!(!used.contains(&D::CorsairK55), "the three-area K55 has no graded definition yet");
    assert_eq!(used.len(), 32);
    assert!(defs().iter().all(|d| matches!(&d.protocol, Protocol::Direct(_)) && d.status != ps_devices::Status::Verified));
}
