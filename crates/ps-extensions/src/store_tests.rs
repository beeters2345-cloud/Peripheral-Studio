use super::*;

const APP: &str = "0.4.0";
const OS: &str = "windows";

fn root(name: &str) -> PathBuf {
    let r = std::env::temp_dir().join(format!("ps-store-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&r);
    r
}

fn manifest(id: &str, version: &str, perms: &[&str], deps: &[(&str, &str)], contents: &[(&str, &str)]) -> String {
    serde_json::json!({
        "apiVersion": 1,
        "id": id,
        "name": "Test package",
        "version": version,
        "author": { "name": "Tester" },
        "description": "A package for the tests.",
        "license": "MIT",
        "minAppVersion": "0.1.0",
        "permissions": perms,
        "dependencies": deps.iter().map(|(a, b)| (a.to_string(), serde_json::Value::String(b.to_string()))).collect::<serde_json::Map<_, _>>(),
        "contents": contents.iter().map(|(k, p)| serde_json::json!({ "kind": k, "path": p })).collect::<Vec<_>>(),
    })
    .to_string()
}

const EFFECT: &str = r##"{ "format": "psfx/1", "name": "Drift", "script": "drift.psfx",
  "params": [ { "id": "speed", "label": "Speed", "type": "number", "min": 0, "max": 2, "default": 0.5 },
              { "id": "tint", "label": "Tint", "type": "color", "default": "#ff8800" } ] }"##;

fn effect_pkg(id: &str, version: &str, script: &str, perms: &[&str]) -> Vec<FileIn> {
    vec![
        FileIn { path: "extension.json".into(), data: manifest(id, version, perms, &[], &[("lighting-effect", "effect.json")]).into_bytes() },
        FileIn { path: "effect.json".into(), data: EFFECT.as_bytes().to_vec() },
        FileIn { path: "drift.psfx".into(), data: script.as_bytes().to_vec() },
    ]
}

fn expected(files: &[FileIn]) -> Vec<Expected> {
    files.iter().map(|f| Expected { path: f.path.clone(), sha256: sha256_hex(&f.data), size: f.data.len() }).collect()
}

fn req(files: Vec<FileIn>) -> InstallRequest {
    let exp = expected(&files);
    InstallRequest { files, expected: Some(exp), id: None, version: None, approve: BTreeSet::new(), source: Source::Registry }
}

const ID: &str = "io.github.tester.drift";

#[test]
fn install_update_rollback_disable_and_uninstall() {
    let s = Store::new(root("cycle"));
    let v = s.install(req(effect_pkg(ID, "1.0.0", "color = tint * wave(x - t * speed);", &[])), APP, OS).unwrap();
    assert!(v.active, "{:?}", v.problem);
    let fx = s.effects(&s.list(APP, OS));
    assert_eq!((fx.len(), fx[0].name.as_str(), fx[0].params.len()), (1, "Drift", 2));

    // An update that starts reading key presses needs the user's approval first.
    let update = effect_pkg(ID, "1.1.0", "color = tint * (1 - clamp(press, 0, 1));", &["key-presses"]);
    match s.install(req(update.clone()), APP, OS) {
        Err(InstallError::NeedsPermissions { permissions }) => assert_eq!(permissions, [Permission::KeyPresses]),
        r => panic!("expected a permission request, got {r:?}"),
    }
    assert_eq!(s.state().packages[ID].active, "1.0.0", "the failed update left 1.0.0 active");
    let mut r = req(update);
    r.approve.insert(Permission::KeyPresses);
    assert_eq!(s.install(r, APP, OS).unwrap().state.active, "1.1.0");

    // Rollback, then forward again.
    s.activate(ID, "1.0.0").unwrap();
    assert!(s.effects(&s.list(APP, OS))[0].source.contains("wave"));
    s.activate(ID, "1.1.0").unwrap();
    assert!(s.activate(ID, "9.9.9").is_err());

    // Only the newest few versions are kept.
    for v in ["1.2.0", "1.3.0", "1.4.0"] {
        s.install(req(effect_pkg(ID, v, "color = tint;", &[])), APP, OS).unwrap();
    }
    assert_eq!(s.state().packages[ID].versions, ["1.2.0", "1.3.0", "1.4.0"]);
    assert!(!s.root().join(ID).join("1.0.0").exists());

    s.set_enabled(ID, false).unwrap();
    assert!(!s.list(APP, OS)[0].active && s.effects(&s.list(APP, OS)).is_empty());
    s.set_enabled(ID, true).unwrap();
    s.uninstall(ID).unwrap();
    assert!(s.list(APP, OS).is_empty() && !s.root().join(ID).exists());
    assert!(s.uninstall("../escape.attempt.x").is_err());
    let _ = std::fs::remove_dir_all(s.root());
}

#[test]
fn corrupted_altered_or_incomplete_downloads_are_refused() {
    let s = Store::new(root("corrupt"));
    let files = effect_pkg(ID, "1.0.0", "color = tint;", &[]);
    let exp = expected(&files);
    let mut bad = files.clone();
    bad[2].data = b"color = #ffffff;".to_vec();
    let r = InstallRequest { files: bad, expected: Some(exp.clone()), id: None, version: None, approve: BTreeSet::new(), source: Source::Registry };
    assert!(s.install(r, APP, OS).unwrap_err().to_string().contains("checksum"));
    let r = InstallRequest { files: files[..2].to_vec(), expected: Some(exp), id: None, version: None, approve: BTreeSet::new(), source: Source::Registry };
    assert!(s.install(r, APP, OS).unwrap_err().to_string().contains("missing from the download"));
    let mut r = req(files.clone());
    r.expected = None;
    assert!(s.install(r, APP, OS).is_err(), "registry installs need checksums");
    let mut r = req(files);
    r.version = Some("2.0.0".into());
    assert!(s.install(r, APP, OS).unwrap_err().to_string().contains("not what the registry listed"));
    assert!(s.state().packages.is_empty(), "nothing was installed");
    let _ = std::fs::remove_dir_all(s.root());
}

#[test]
fn unsafe_files_and_invalid_packages_are_refused() {
    let base = effect_pkg(ID, "1.0.0", "color = tint;", &[]);
    let check = |files: Vec<FileIn>| check_files(&files, None, APP, OS).unwrap_err().to_string();
    let mut f = base.clone();
    f.push(FileIn { path: "tool.exe".into(), data: b"MZ\x90\x00".to_vec() });
    assert!(check(f).contains(".exe files are not allowed"));
    let mut f = base.clone();
    f.push(FileIn { path: "image.png".into(), data: b"MZ\x90\x00".to_vec() });
    assert!(check(f).contains("looks like an executable"));
    let mut f = base.clone();
    f.push(FileIn { path: "../outside.json".into(), data: b"{}".to_vec() });
    assert!(check(f).contains("no .."));
    let mut f = base.clone();
    f.push(FileIn { path: "big.json".into(), data: vec![b' '; MAX_FILE_BYTES + 1] });
    assert!(check(f).contains("larger than"));
    // Bad script, undeclared permission, incompatible app, missing content.
    assert!(check(effect_pkg(ID, "1.0.0", "color = nope;", &[])).contains("unknown name"));
    assert!(check(effect_pkg(ID, "1.0.0", "color = gray(level);", &[])).contains("audio level permission"));
    let mut f = base.clone();
    f[0].data = String::from_utf8(f[0].data.clone()).unwrap().replace("0.1.0", "9.0.0").into_bytes();
    assert!(check(f).contains("needs Peripheral Studio 9.0.0"));
    let mut f = base.clone();
    f.remove(2);
    assert!(check(f).contains("script file drift.psfx is missing"));
    let mut f = base.clone();
    f[0].data = b"{ not json".to_vec();
    assert!(check(f).contains("not a valid manifest"));
    // Unsupported and executable kinds.
    let mut f = base;
    f[0].data = manifest(ID, "1.0.0", &[], &[], &[("device-driver", "driver.json")]).into_bytes();
    assert!(check(f).contains("runs code"));
}

#[test]
fn dependencies_must_be_installed_and_enabled() {
    let s = Store::new(root("deps"));
    let dep_id = "io.github.tester.palette-base";
    let mut files = effect_pkg(ID, "1.0.0", "color = tint;", &[]);
    files[0].data = manifest(ID, "1.0.0", &[], &[(dep_id, "^1.0")], &[("lighting-effect", "effect.json")]).into_bytes();
    match s.install(req(files.clone()), APP, OS) {
        Err(InstallError::MissingDependencies { dependencies }) => assert_eq!(dependencies[dep_id], "^1.0"),
        r => panic!("{r:?}"),
    }
    s.install(req(effect_pkg(dep_id, "1.2.0", "color = tint;", &[])), APP, OS).unwrap();
    s.install(req(files), APP, OS).unwrap();
    assert!(s.list(APP, OS).iter().all(|p| p.active));
    // Disabling the dependency stops the dependant from loading.
    s.set_enabled(dep_id, false).unwrap();
    let l = s.list(APP, OS);
    let dependant = l.iter().find(|p| p.id == ID).unwrap();
    assert!(!dependant.active && dependant.problem.as_deref().unwrap().contains(dep_id));
    let _ = std::fs::remove_dir_all(s.root());
}

#[test]
fn revoked_packages_stop_loading_until_the_registry_lifts_it() {
    let s = Store::new(root("revoke"));
    s.install(req(effect_pkg(ID, "1.0.0", "color = tint;", &[])), APP, OS).unwrap();
    let mut r = BTreeMap::new();
    r.insert(ID.to_string(), "reported as misleading".to_string());
    assert!(s.set_revoked(&r).unwrap());
    let v = &s.list(APP, OS)[0];
    assert!(!v.active && v.problem.as_deref().unwrap().contains("revoked"));
    assert!(s.set_revoked(&BTreeMap::new()).unwrap());
    assert!(s.list(APP, OS)[0].active);
    let _ = std::fs::remove_dir_all(s.root());
}

#[test]
fn device_packages_join_the_database_and_conflicts_are_reported() {
    let s = Store::new(root("devices"));
    let def = |id: &str, pid: &str| {
        format!(
            r#"{{ "id": "{id}", "vendor": "Example", "model": "{id}", "family": "Example", "kind": "mousepad",
              "usb": [{{ "vid": "F0F1", "pid": "{pid}", "connection": "wired" }}], "protocol": {{ "family": "none" }},
              "status": "detection_only", "size": [300, 250], "sources": ["test"],
              "art": {{ "kind": "mousepad", "outline": "M0 0 H300 V250 H0 Z", "parts": [], "accuracy": "approximate" }},
              "zones": [{{ "id": "edge", "label": "Edge", "led": 0, "x": 0, "y": 0, "w": 300, "h": 10 }}] }}"#
        )
    };
    let pkg = |id: &str, dev: &str, pid: &str| {
        let m = serde_json::json!({ "apiVersion": 1, "id": id, "name": "Pad", "version": "1.0.0", "author": { "name": "T" },
            "description": "A pad.", "license": "MIT", "minAppVersion": "0.1.0", "devices": [{ "vid": "F0F1", "pid": pid }],
            "contents": [{ "kind": "device-definition", "path": "device.json" }] });
        vec![FileIn { path: "extension.json".into(), data: m.to_string().into_bytes() }, FileIn { path: "device.json".into(), data: def(dev, pid).into_bytes() }]
    };
    s.install(req(pkg("io.github.a.pad", "test-pad-a", "0001")), APP, OS).unwrap();
    s.install(req(pkg("io.github.b.pad", "test-pad-a", "0002")), APP, OS).unwrap();
    let (defs, problems) = s.device_overlay(&s.list(APP, OS));
    assert_eq!(defs.len(), 1);
    assert!(problems[0].contains("already provided by io.github.a.pad"), "{problems:?}");
    // The manifest must list the definition's USB ids.
    let mut bad = pkg("io.github.c.pad", "test-pad-c", "0003");
    bad[0].data = String::from_utf8(bad[0].data.clone()).unwrap().replace("0003", "0004").into_bytes();
    assert!(check_files(&bad, None, APP, OS).unwrap_err().to_string().contains("list every USB id"));
    let _ = std::fs::remove_dir_all(s.root());
}

#[test]
fn profiles_must_work_on_every_device() {
    let scene = |effect: &str, mask: &str| format!(r#"{{ "format": 1, "name": "P", "scene": {{ "layers": [{{ "id": "a", "name": "A", "effect": {effect}, "mask": {mask} }}], "brightness": 1 }} }}"#);
    assert!(content::check_profile(&scene(r#"{ "type": "spectrum", "speed": 0.5 }"#, "null")).is_ok());
    assert!(content::check_profile(&scene(r#"{ "type": "spectrum", "speed": 0.5 }"#, "[1, 2]")).unwrap_err()[0].contains("masks"));
    assert!(content::check_profile(&scene(r#"{ "type": "paint", "colors": {} }"#, "null")).unwrap_err()[0].contains("one device model"));
    let (_, perms) = content::check_profile(&scene(r##"{ "type": "reactive", "color": "#ffffff", "duration": 1 }"##, "null")).unwrap();
    assert!(perms.contains(&Permission::KeyPresses));
}

/// The kit's example packages (community-kit/examples/packages), installed the way the app does:
/// registry checksums, permission approval, a dependency installed first, the device database
/// overlay reloaded after the device package, then the layout that draws that device.
#[test]
fn the_kit_examples_install_and_load() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../community-kit/examples/packages");
    let read = |cat: &str, id: &str| {
        let dir = base.join(cat).join(id);
        let mut out = Vec::new();
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            out.push(FileIn { path: p.file_name().unwrap().to_string_lossy().into(), data: std::fs::read(&p).unwrap() });
        }
        out
    };
    let s = Store::new(root("examples"));
    let install = |cat: &str, id: &str, approve: &[Permission]| {
        let mut r = req(read(cat, id));
        r.approve = approve.iter().copied().collect();
        s.install(r, APP, OS)
    };
    // The layout needs the device its dependency defines.
    let lay = "io.github.peripheral-studio.wooting-60he-iso";
    assert!(install("layouts", lay, &[]).is_err());
    install("devices", "io.github.peripheral-studio.wooting-60he", &[]).unwrap();
    let (defs, problems) = s.device_overlay(&s.list(APP, OS));
    assert!(problems.is_empty(), "{problems:?}");
    ps_devices::set_overlay(defs);
    assert!(ps_devices::lookup(0x31E3, 0x1300).iter().any(|d| d.id == "community-wooting-60he"), "the community definition is found by USB id");
    install("layouts", lay, &[]).unwrap();

    install("effects", "io.github.peripheral-studio.aurora-drift", &[]).unwrap();
    // Ripple Rain reads key presses: refused until approved.
    match install("effects", "io.github.peripheral-studio.ripple-rain", &[]) {
        Err(InstallError::NeedsPermissions { permissions }) => assert_eq!(permissions, vec![Permission::KeyPresses]),
        other => panic!("{other:?}"),
    }
    install("effects", "io.github.peripheral-studio.ripple-rain", &[Permission::KeyPresses]).unwrap();
    install("profiles", "io.github.peripheral-studio.night-focus", &[Permission::KeyPresses]).unwrap();
    install("profiles", "io.github.peripheral-studio.desk-rainbow", &[]).unwrap();

    let views = s.list(APP, OS);
    assert_eq!(views.len(), 6);
    assert!(views.iter().all(|v| v.active), "{:?}", views.iter().map(|v| (&v.id, &v.problem)).collect::<Vec<_>>());
    let fx = s.effects(&views);
    assert_eq!(fx.len(), 2);
    // Every effect compiles with its defaults in the engine and renders within range.
    for e in &fx {
        let file = content::EffectFile { format: "psfx/1".into(), name: e.name.clone(), description: String::new(), script: None, source: Some(e.source.clone()), params: e.params.clone() };
        let prog = file.script_params(e.source.clone(), Some(e.package.clone())).compile().unwrap();
        let mut inp = ps_fx::Inputs::default();
        inp.t = 1.5;
        let (c, a) = prog.run(&inp);
        assert!(c.iter().all(|v| (0.0..=1.0).contains(v)) && (0.0..=1.0).contains(&a));
    }
    let (profiles, desks) = s.profiles(&views);
    assert_eq!((profiles.len(), desks.len()), (1, 1));
    ps_devices::set_overlay(Vec::new());
    let _ = std::fs::remove_dir_all(s.root());
}
