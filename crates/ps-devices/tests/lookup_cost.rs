//! Looking up a connected device must not read the whole database (its own process, so no other
//! test has loaded anything).

use std::time::Instant;

#[test]
fn a_lookup_reads_one_definition_and_stays_fast() {
    assert_eq!(ps_devices::loaded(), 0);
    let t = Instant::now();
    assert!(ps_devices::lookup(0xFFFF, 1).is_empty());
    assert_eq!(ps_devices::loaded(), 0, "an unknown device reads nothing");
    assert_eq!(ps_devices::lookup(0x1532, 0x008F)[0].id, "razer-naga-pro");
    let first = t.elapsed();
    assert_eq!(ps_devices::loaded(), 1);
    assert!(ps_devices::get("aula-f75").is_some());
    assert_eq!(ps_devices::loaded(), 2);
    let n: u32 = 20_000;
    let t = Instant::now();
    let mut found = 0;
    for i in 0..n {
        found += ps_devices::lookup(0x1532, i as u16).len() + usize::from(ps_devices::catalog::lookup(0x046D, i as u16).is_some());
    }
    let each = t.elapsed() / n;
    println!("first lookup {first:?}, later lookups {each:?} each, {found} found, {} definitions read, {} catalogue names", ps_devices::loaded(), ps_devices::catalog::len());
    assert!(each.as_micros() < 50, "{each:?}");
}
