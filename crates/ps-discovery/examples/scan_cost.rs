//! Cost of recognising a desk of devices, with pretend collections: opens nothing.
//! `cargo run --release -p ps-discovery --example scan_cost [all]` (`all` reads the whole
//! database first, to compare). With PS_HOLD=<seconds> it waits, so its memory can be read.

use ps_core::{Collection, ProbeContext};
use ps_discovery::Discovery;

fn main() {
    ps_devices::set_experimental(true);
    let t = std::time::Instant::now();
    if std::env::args().nth(1).as_deref() == Some("all") {
        println!("{} definitions read", ps_devices::all().len());
    }
    let ids = [(0x258A, 0x010C, "AULA F75"), (0x1532, 0x008F, "Razer Naga Pro"), (0x046D, 0xC33F, ""), (0x1B1C, 0x1B7C, ""), (0x1234, 0x5678, "USB Keyboard")];
    let cols: Vec<Collection> = ids
        .iter()
        .flat_map(|(v, p, n)| {
            [(0, 1u16, 6u16), (1, 1, 2), (1, 0xFF00, 1)].map(|(i, pg, u)| Collection {
                path: format!("{v:04X}{p:04X}{i}{pg}"), vid: *v, pid: *p, interface: i, usage_page: pg, usage: u, product: (*n).into(),
                physical_id: format!("USB\\VID_{v:04X}&PID_{p:04X}\\1"), ..Default::default()
            })
        })
        .collect();
    let ctx = ProbeContext::default();
    let mut d = Discovery::for_tests();
    let n = d.scan_collections(cols.clone(), &ctx).len();
    println!("first scan of {n} devices {:?}, {} definitions read", t.elapsed(), ps_devices::loaded());
    let t = std::time::Instant::now();
    for _ in 0..200 {
        d.scan_collections(cols.clone(), &ctx);
    }
    println!("later scans {:?} each", t.elapsed() / 200);
    if let Some(s) = std::env::var("PS_HOLD").ok().and_then(|s| s.parse().ok()) {
        std::thread::sleep(std::time::Duration::from_secs(s));
    }
}
