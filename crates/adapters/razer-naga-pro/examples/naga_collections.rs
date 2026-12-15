//! Lists the Naga Pro's HID collections and their report descriptors. Sends nothing.
fn main() {
    for c in ps_hid::snapshot().expect("snapshot").into_iter().filter(|c| c.vid == 0x1532) {
        print!("pid={:04X} if={} up={:04X} u={:04X} ", c.pid, c.interface, c.usage_page, c.usage);
        match ps_hid::FeatureChannel::open(&c.path) {
            Ok(ch) => match ch.report_descriptor() {
                Ok(d) => println!("desc {} bytes: {}", d.len(), d.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")),
                Err(e) => println!("descriptor error: {e}"),
            },
            Err(e) => println!("open error: {e}"),
        }
    }
}
