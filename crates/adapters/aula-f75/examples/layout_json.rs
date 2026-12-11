//! Prints the F75 key layout as JSON (no device access). Used for UI tests and tooling.
fn main() {
    println!("{}", serde_json::to_string_pretty(&aula_f75::layout::layout()).expect("layout json"));
}
