//! Validates community package folders with the same checks the app runs before installing.
//!
//!     cargo run -q -p ps-extensions --example validate -- [--app-version 0.4.0] [--with <folder>]... <package folder>...
//!
//! Without `--app-version`, packages are checked against any app version (the version in the
//! source tree is stamped only when a release is built). `--with` loads the device definitions of
//! another package first, for layouts that draw a device a dependency adds.
//!
//! Prints one JSON report per package and exits with 1 if any package is invalid. The community
//! repository's pull-request check runs this, so a package that passes there installs in the app.
use std::path::{Path, PathBuf};

use ps_extensions::store::{FileIn, check_files};

fn files(dir: &Path) -> std::io::Result<Vec<FileIn>> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)? {
            let p = e?.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let rel = p.strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/");
                out.push(FileIn { path: rel, data: std::fs::read(&p)? });
            }
        }
    }
    Ok(out)
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut app = "999.0.0".to_string();
    if let Some(i) = args.iter().position(|a| a == "--app-version") {
        app = args.get(i + 1).cloned().unwrap_or(app);
        args.drain(i..(i + 2).min(args.len()));
    }
    let mut with = Vec::new();
    while let Some(i) = args.iter().position(|a| a == "--with") {
        if let Some(d) = args.get(i + 1) {
            with.push(PathBuf::from(d));
        }
        args.drain(i..(i + 2).min(args.len()));
    }
    // Dependencies' device definitions, as the app loads installed packages before checking.
    let mut defs = Vec::new();
    for d in &with {
        if let Ok(f) = files(d)
            && let Some(m) = f.iter().find(|x| x.path == "extension.json").and_then(|x| ps_extensions::Manifest::parse(&String::from_utf8_lossy(&x.data)).ok())
        {
            {
                for c in m.contents.iter().filter(|c| c.kind == ps_extensions::ContentKind::DeviceDefinition) {
                    if let Some(x) = f.iter().find(|x| x.path == c.path) {
                        match ps_devices::parse_external(&String::from_utf8_lossy(&x.data)) {
                            Ok(def) => defs.push(def),
                            Err(e) => eprintln!("{}: {}: {e}", d.display(), c.path),
                        }
                    }
                }
            }
        }
    }
    if !defs.is_empty() {
        ps_devices::set_overlay(defs);
    }
    let mut failed = false;
    for dir in args.iter().map(PathBuf::from) {
        let report = match files(&dir) {
            Err(e) => serde_json::json!({ "package": dir, "ok": false, "problems": [format!("cannot read: {e}")] }),
            Ok(f) => {
                // Platform-neutral: a package for one platform still validates on the checker.
                let platform = ["windows", "linux"]
                    .into_iter()
                    .find(|p| check_files(&f, None, &app, p).is_ok())
                    .unwrap_or("windows");
                match check_files(&f, None, &app, platform) {
                    Ok((m, s)) => serde_json::json!({ "package": dir, "ok": true, "id": m.id, "version": m.version, "summary": s }),
                    Err(e) => serde_json::json!({ "package": dir, "ok": false, "problems": match e {
                        ps_extensions::store::InstallError::Invalid { problems } => problems,
                        other => vec![other.to_string()],
                    } }),
                }
            }
        };
        failed |= report["ok"] != true;
        println!("{}", serde_json::to_string(&report).unwrap());
    }
    std::process::exit(if failed { 1 } else { 0 });
}
