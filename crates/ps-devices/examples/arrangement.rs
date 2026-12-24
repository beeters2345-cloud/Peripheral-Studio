//! Prints one keyboard's drawing as JSON: `cargo run -p ps-devices --example arrangement -- <id> <ANSI|ISO|ABNT2|JIS>`.
fn main() {
    let mut a = std::env::args().skip(1);
    let (id, v) = (a.next().expect("definition id"), a.next().expect("arrangement"));
    let d = ps_devices::get(&id).expect("unknown id");
    println!("{}", serde_json::to_string(&ps_devices::keyboard_layout(d, Some(&v)).expect("not offered")).unwrap());
}
