//! Packs an installer payload (used by the release workflow and scripts/build-installers).
//!
//! ps-pack <out> --version V --platform P --arch A [--arch A2]
//!         [--size method=BYTES ...] [--file name=path ...] [--dir prefix=folder ...]

use std::path::PathBuf;

fn main() {
    if let Err(e) = run() {
        eprintln!("ps-pack: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().ok_or("usage: ps-pack <out> --version V --platform P --arch A ...")?);
    let mut m = ps_payload::Manifest::default();
    let mut files = Vec::new();
    while let Some(flag) = args.next() {
        let val = args.next().ok_or(format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--version" => m.version = val,
            "--platform" => m.platform = val,
            "--arch" => m.archs.push(val),
            "--size" => {
                let (k, v) = val.split_once('=').ok_or("--size method=BYTES")?;
                m.installed_size.insert(k.into(), v.parse().map_err(|_| "bad size")?);
            }
            "--file" => {
                let (name, path) = val.split_once('=').ok_or("--file name=path")?;
                files.push(ps_payload::Source { name: name.into(), path: path.into(), mode: if name.ends_with(".AppImage") || name.contains("/MacOS/") { 0o755 } else { 0o644 } });
            }
            "--dir" => {
                let (prefix, path) = val.split_once('=').ok_or("--dir prefix=folder")?;
                files.extend(ps_payload::collect_dir(std::path::Path::new(path), prefix).map_err(|e| e.to_string())?);
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    if m.version.is_empty() || m.platform.is_empty() || m.archs.is_empty() {
        return Err("--version, --platform and --arch are required".into());
    }
    m.packed_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut f = std::io::BufWriter::new(std::fs::File::create(&out).map_err(|e| e.to_string())?);
    let (n, total) = ps_payload::pack(&m, &files, &mut f).map_err(|e| e.to_string())?;
    std::io::Write::flush(&mut f).map_err(|e| e.to_string())?;
    let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
    println!("{}: {n} files, {:.1} MB → {:.1} MB", out.display(), total as f64 / 1e6, size as f64 / 1e6);
    Ok(())
}
