fn main() {
    println!("cargo:rerun-if-changed=../src-tauri/icons/icon.ico");
    println!("cargo:rerun-if-changed=launcher.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = tauri_winres::WindowsResource::new();
        res.set_icon("../src-tauri/icons/icon.ico");
        res.set_manifest_file("launcher.manifest");
        res.set("ProductName", "Peripheral Studio");
        res.set("FileDescription", "Peripheral Studio");
        res.compile().expect("embed launcher icon and manifest");
    }
}
