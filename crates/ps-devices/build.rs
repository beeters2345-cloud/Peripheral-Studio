// Embeds every device definition in devices/*.json and the name catalogue, with sorted indexes, so
// a new device is a new file, not new code, and nothing has to be parsed at start-up.
use std::{env, fmt::Write, fs, path::Path};

fn main() {
    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
    let dir = Path::new(&root).join("devices");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut defs: Vec<(String, serde_json::Value)> = fs::read_dir(&dir)
        .expect("devices folder")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| {
            println!("cargo:rerun-if-changed={}", p.display());
            let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&p).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            (v["id"].as_str().unwrap_or_else(|| panic!("{} has no id", p.display())).to_string(), v)
        })
        .collect();
    defs.sort_by(|a, b| a.0.cmp(&b.0));
    let hex = |v: &serde_json::Value| v.as_str().and_then(|s| u32::from_str_radix(s, 16).ok()).unwrap_or(0);
    let mut out = String::from("static ENTRIES: &[Entry] = &[\n");
    let mut by_id = Vec::new();
    for (i, (id, v)) in defs.iter().enumerate() {
        let ids: Vec<u32> = v["usb"].as_array().into_iter().flatten().map(|u| hex(&u["vid"]) << 16 | hex(&u["pid"])).collect();
        by_id.extend(ids.iter().map(|k| (*k, i)));
        let models: Vec<&str> = v["model_ids"].as_array().into_iter().flatten().filter_map(|m| m.as_str()).collect();
        writeln!(out, "    Entry {{ id: {id:?}, model_ids: &{models:?}, text: {:?} }},", v.to_string()).unwrap();
    }
    by_id.sort();
    by_id.dedup();
    writeln!(out, "];\nstatic BY_ID: &[(u32, u16)] = &{by_id:?};").unwrap();

    let catalog = Path::new(&root).join("catalog.tsv");
    println!("cargo:rerun-if-changed={}", catalog.display());
    let mut names: Vec<(u32, String)> = fs::read_to_string(&catalog)
        .expect("catalog.tsv")
        .lines()
        .map(|l| {
            let mut f = l.splitn(3, '\t');
            let mut id = || u32::from_str_radix(f.next().unwrap(), 16).unwrap();
            (id() << 16 | id(), f.next().unwrap().to_string())
        })
        .collect();
    names.sort();
    writeln!(out, "static CATALOG: &[(u32, &str)] = &{names:?};").unwrap();
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("files.rs"), out).unwrap();
}
