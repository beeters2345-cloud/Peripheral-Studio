fn main() {
    // The payload (the files to install) is embedded on Windows, where the installer must be a
    // single .exe. PS_INSTALLER_PAYLOAD names it; without it the installer is built empty and
    // reads `--payload <file>` (Linux .run, macOS DMG, development).
    println!("cargo:rerun-if-env-changed=PS_INSTALLER_PAYLOAD");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let embedded = out.join("payload.bin");
    match std::env::var("PS_INSTALLER_PAYLOAD").ok().filter(|p| !p.is_empty()) {
        Some(p) => {
            println!("cargo:rerun-if-changed={p}");
            std::fs::copy(&p, &embedded).expect("PS_INSTALLER_PAYLOAD could not be read");
        }
        None => {
            std::fs::write(&embedded, b"").unwrap();
        }
    }
    tauri_build::build();
}
