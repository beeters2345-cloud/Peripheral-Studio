//! Prints the FA401 key layout as JSON (no device access). The UI's demo mode uses this output
//! (`app/src/dev/asus-layout.json`) so it draws exactly what the app draws.
fn main() {
    println!("{}", serde_json::to_string_pretty(&asus_tuf_a14::layout::layout()).expect("layout json"));
}
