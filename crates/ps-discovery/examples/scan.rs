//! One discovery pass, printed. Sends only the adapters' read-only identity probes.
//! Adapters needing permission are probed only when named in PS_PERMIT (comma-separated).
fn main() {
    if let Ok(p) = std::env::var("PS_PERMIT") {
        ps_discovery::set_permitted(p.split(',').map(String::from).collect());
    }
    let mut d = ps_discovery::Discovery::default();
    let t = std::time::Instant::now();
    let list = d.scan();
    println!("{} supported device(s) in {:?}", list.len(), t.elapsed());
    for dev in &list {
        println!(
            "- {} [{}] {:04X}:{:04X} {:?} fw={:?} interfaces={} conflicts={:?}\n  identity: {:?}",
            dev.name, dev.adapter.as_deref().unwrap_or("-"), dev.vid, dev.pid, dev.connection,
            dev.firmware, dev.interfaces, dev.conflicts, dev.identity
        );
    }
    let t = std::time::Instant::now();
    let again = d.scan();
    println!("second pass (cached): {} device(s) in {:?}", again.len(), t.elapsed());
}
