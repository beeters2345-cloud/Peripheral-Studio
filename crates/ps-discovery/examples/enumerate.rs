//! Runs one discovery pass over the connected devices with every probe switched off, and prints
//! what would be shown and why. Nothing is opened for reading or writing reports.
fn main() {
    let cols = ps_hid::snapshot().expect("HID enumeration");
    let mut d = ps_discovery::Discovery::for_tests();
    let ctx = ps_core::ProbeContext { allow_probe: false, ..Default::default() };
    let shown = d.scan_collections(cols, &ctx);
    println!("{} device(s) shown", shown.len());
    for dev in &shown {
        println!("  SHOWN {} [{}] {:04X}:{:04X} {:?} {:?}", dev.name, dev.adapter.as_deref().unwrap_or("no driver"), dev.vid, dev.pid, dev.kind, dev.connection);
    }
    for x in &d.decisions {
        println!("{:>13} {:04X}:{:04X} {:?} via {:?}: {}", x.outcome, x.vid, x.pid, x.product, x.adapter, x.reason.chars().take(110).collect::<String>());
    }
}
