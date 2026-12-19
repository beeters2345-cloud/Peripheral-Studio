use super::*;

/// Writes generated files when UPDATE_DOCS=1, otherwise checks they are current.
fn check_generated(rel: &str, content: &str) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
    if std::env::var_os("UPDATE_DOCS").is_some() {
        std::fs::write(&path, content).unwrap();
        return;
    }
    let on_disk = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(on_disk == content, "{rel} is out of date: run `UPDATE_DOCS=1 cargo test -p ps-devices`");
}

#[test]
fn every_built_in_definition_is_valid() {
    for (name, text) in FILES {
        if let Err(e) = parse(text) {
            panic!("{name}: {e}");
        }
    }
    assert_eq!(all().len(), FILES.len(), "a definition failed to parse");
}

#[test]
fn file_names_match_ids_and_ids_are_unique() {
    let mut ids = BTreeSet::new();
    for (name, text) in FILES {
        let d: Definition = serde_json::from_str(text).unwrap();
        assert_eq!(*name, format!("{}.json", d.id), "file name must be the id");
        assert!(ids.insert(d.id), "duplicate id");
    }
}

#[test]
fn shared_usb_ids_are_marked() {
    // Two products may only share ids when every definition says the id is generic; the UI then
    // asks which model it is instead of guessing.
    // (vid, pid) -> (definition id, generic, product string) of every definition using it.
    type Owners<'a> = HashMap<(u16, u16), Vec<(&'a str, bool, Option<String>)>>;
    let mut owners: Owners = HashMap::new();
    for d in all() {
        for u in &d.usb {
            owners.entry(u.ids().unwrap()).or_default().push((&d.id, u.generic, u.product.clone()));
        }
    }
    for (k, v) in owners {
        if v.len() > 1 {
            assert!(v.iter().all(|(_, g, _)| *g), "{:04X}:{:04X} is shared by {:?} without `generic`", k.0, k.1, v);
        }
        // Product strings, where given, must tell the models apart.
        let products: Vec<_> = v.iter().filter_map(|(_, _, p)| p.clone()).collect();
        let unique: std::collections::BTreeSet<_> = products.iter().map(|p| schema::squash(p)).collect();
        assert_eq!(unique.len(), products.len(), "{:04X}:{:04X}: two models need the same product string", k.0, k.1);
    }
}

#[test]
fn lookup_finds_by_ids_and_nothing_else() {
    for d in all() {
        for u in &d.usb {
            let (v, p) = u.ids().unwrap();
            assert!(lookup(v, p).iter().any(|x| x.id == d.id));
        }
    }
    assert!(lookup(0xFFFF, 0xFFFF).is_empty());
}

#[test]
fn every_device_draws() {
    for d in all() {
        // Devices with a dedicated adapter are drawn by that adapter's own layout; some
        // detection-only keyboards have no drawing yet.
        if d.art.is_none() && d.keyboards.is_empty() && (matches!(d.protocol, Protocol::Adapter { .. }) || !d.controllable()) {
            continue;
        }
        let l = layout(d).unwrap_or_else(|| panic!("{} has no drawing", d.id));
        assert!(l.width > 0.0 && l.height > 0.0, "{}", d.id);
        assert!(l.art.is_some(), "{}", d.id);
        for k in &l.keys {
            assert!(k.x >= -0.01 && k.y >= -0.01 && k.x + k.w <= l.width + 0.01 && k.y + k.h <= l.height + 0.01, "{}: {} outside", d.id, k.id);
            if let Some(led) = k.led {
                assert!(led < l.led_slots, "{}: {} LED {led} ≥ {}", d.id, k.id, l.led_slots);
            }
        }
    }
}

#[test]
fn detection_only_devices_are_never_controllable() {
    for d in all() {
        if matches!(d.status, Status::DetectionOnly | Status::Unsupported) {
            assert!(!d.controllable(), "{}", d.id);
        }
        if matches!(d.protocol, Protocol::None) {
            assert!(matches!(d.status, Status::DetectionOnly | Status::Unsupported), "{} has no protocol", d.id);
        }
    }
}

#[test]
fn razer_frames_cover_every_zone_once() {
    for d in all() {
        let Some(r) = d.razer() else { continue };
        if r.frame == RazerFrame::None {
            assert!(d.zones.is_empty() || d.feature("lighting") != Some(FeatureStatus::Unverified), "{}", d.id);
            continue;
        }
        let slots = u16::from(r.rows) * u16::from(r.cols);
        let mut used: Vec<u16> = d.zones.iter().map(|z| z.led).collect();
        used.sort();
        used.dedup();
        assert_eq!(used.len(), d.zones.len(), "{}: two zones share an LED", d.id);
        assert!(used.iter().all(|l| *l < slots), "{}", d.id);
    }
}

#[test]
fn validation_rejects_bad_definitions() {
    let base = r#"{"id":"x-test","vendor":"X","model":"T","family":"T","kind":"mouse","usb":[{"vid":"1532","pid":"0001","connection":"wired"}],
        "protocol":{"family":"razer","transaction_id":"0x1F","frame":"extended","rows":1,"cols":2},"status":"implemented_unverified",
        "size":[60,120],"art":{"kind":"mouse","outline":"M0 0h60v120h-60z","accuracy":"approximate"},
        "zones":[{"id":"a","label":"A","led":0,"x":1,"y":1,"w":5,"h":5},{"id":"b","label":"B","led":1,"x":1,"y":10,"w":5,"h":5}],
        "sources":["test"]}"#;
    assert!(parse(base).is_ok(), "{:?}", parse(base).err());
    let bad_led = base.replace(r#""led":1"#, r#""led":5"#);
    assert!(parse(&bad_led).unwrap_err().contains("outside"));
    let dup_led = base.replace(r#""led":1"#, r#""led":0"#);
    assert!(parse(&dup_led).unwrap_err().contains("two zones"));
    let outside = base.replace(r#""y":10"#, r#""y":200"#);
    assert!(parse(&outside).unwrap_err().contains("outside the"));
    let no_src = base.replace(r#""sources":["test"]"#, r#""sources":[]"#);
    assert!(parse(&no_src).is_err());
    let det = base.replace(r#""status":"implemented_unverified""#, r#""status":"detection_only","features":{"lighting":{"status":"unverified"}}"#);
    assert!(parse(&det).unwrap_err().contains("detection-only"));
    let bad_id = base.replace("1532", "15g2");
    assert!(parse(&bad_id).is_err());
}

#[test]
fn keyboard_rows_expand_with_widths_and_gaps() {
    let k = KeyboardLayout {
        variant: "ANSI".into(),
        rows: vec![
            Row { y: 0.0, x: 0.0, keys: vec!["Esc".into(), ":0.25".into(), "F1".into()], h: 1.0 },
            Row { y: 1.0, x: 0.0, keys: vec!["Tab:1.5".into(), "Q".into()], h: 1.0 },
        ],
        keys: vec![],
        extras: vec![],
        margin: 0.4,
        radius: 0.3,
    };
    let keys = keyboard_keys(&k).unwrap();
    assert_eq!(keys.len(), 4);
    assert_eq!((keys[1].x, keys[2].w, keys[3].x), (1.25, 1.5, 1.5));
    assert_eq!(keys.iter().map(|k| k.led.unwrap()).collect::<Vec<_>>(), vec![0, 1, 2, 3]);
    let overlap = KeyboardLayout { rows: vec![Row { y: 0.0, x: 0.0, keys: vec!["A:2".into()], h: 1.0 }, Row { y: 0.5, x: 1.0, keys: vec!["B".into()], h: 1.0 }], ..k };
    assert!(keyboard_keys(&overlap).unwrap_err().contains("overlap"));
}

#[test]
fn product_strings_tell_shared_ids_apart() {
    let max = lookup_product(0x0C45, 0x800A, "AULA F75Max");
    assert_eq!(max.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), vec!["aula-f75-max"]);
    let pro = lookup_product(0x0C45, 0x800A, "AULA-F108Pro");
    assert_eq!(pro.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), vec!["aula-f108-pro"]);
    assert!(lookup_product(0x0C45, 0x800A, "Some other SONiX keyboard").is_empty(), "unknown product strings match nothing");
}

#[test]
fn aula_model_ids_identify_siblings() {
    assert_eq!(by_model_id(0x00A4).map(|d| d.id.as_str()), Some("aula-f99"));
    assert_eq!(by_model_id(0x010B).map(|d| d.id.as_str()), Some("aula-f87-pro"));
    assert!(by_model_id(0x00CD).is_none_or(|d| d.id == "aula-f75"));
}

#[test]
fn f75_and_f75_max_have_their_own_layouts() {
    let max = get("aula-f75-max").unwrap();
    let l = keyboard_layout(max, Some("ANSI")).unwrap();
    assert_eq!(l.keys.len(), 80, "80 keys, as on the F75");
    let art = l.art.unwrap();
    assert!(art.parts.iter().any(|p| p.kind == "screen"), "the Max has a screen");
    assert!(art.parts.iter().any(|p| p.kind == "knob"));
    let f12 = l.keys.iter().find(|k| k.id == "F12").unwrap();
    assert!((f12.x + f12.w - 13.53).abs() < 0.05, "F12 ends near 13.6u (manual drawing), got {}", f12.x + f12.w);
    let space = l.keys.iter().find(|k| k.id == "Space").unwrap();
    assert_eq!((space.x, space.w), (3.75, 6.25));
    let right = l.keys.iter().find(|k| k.id == "Right").unwrap();
    assert_eq!(right.x + right.w, 16.0, "the key block is 16u wide");
}

#[test]
fn database_loads_quickly() {
    // Parsing happens once; this guards the cost of growing the database.
    let t = std::time::Instant::now();
    let n = all().len();
    let first = t.elapsed();
    let t = std::time::Instant::now();
    for d in all() {
        let _ = layout(d);
    }
    let layouts = t.elapsed();
    eprintln!("database: {n} definitions, first load {first:?}, all layouts {layouts:?}");
    assert!(first.as_millis() < 500, "loading took {first:?}");
}

#[test]
fn generated_files_are_current() {
    check_generated("docs/hardware-compatibility.md", &docs::compatibility_markdown());
    check_generated("app/src/dev/devices.generated.json", &docs::gallery_json());
    check_generated("docs/hardware-research.md", &docs::research_markdown());
    check_generated("packaging/linux/70-peripheral-studio.rules", &docs::udev_rules());
}

#[test]
fn community_definitions_are_checked_strictly() {
    let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/devices/razer-cobra-pro.json")).unwrap()).unwrap();
    // A copy of a built-in model is refused (same id and ids).
    let e = crate::parse_external(&v.to_string()).unwrap_err();
    assert!(e.contains("built-in"), "{e}");
    // A new model on its own ids passes.
    v["id"] = "community-mouse".into();
    v["usb"] = serde_json::json!([{ "vid": "1532", "pid": "FFF0", "connection": "wired" }]);
    v["status"] = "implemented_unverified".into();
    v["generated"] = serde_json::Value::Null;
    crate::parse_external(&v.to_string()).expect("a new community model is accepted");
    // It may not claim verified support.
    let mut w = v.clone();
    w["status"] = "verified".into();
    assert!(crate::parse_external(&w.to_string()).is_err());
    // Nor attach itself to a dedicated adapter.
    let mut a = v.clone();
    a["protocol"] = serde_json::json!({ "family": "adapter", "adapter": "aula-f75" });
    assert!(crate::parse_external(&a.to_string()).unwrap_err().contains("adapter"));
}

#[test]
fn f87_pro_leds_match_the_map_calibrated_on_a_real_keyboard() {
    // research/devices/aula-light-indexes.json holds two independent maps for the F87 Pro: the
    // official app's (used for the definition) and one calibrated key by key on hardware.
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../research/devices/aula-light-indexes.json");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let cal = v["models"]["aula-f87-pro"]["calibrated"]["index_to_key"].as_object().unwrap();
    let l = keyboard_layout(get("aula-f87-pro").unwrap(), Some("ANSI")).unwrap();
    let ours: BTreeSet<u16> = l.keys.iter().filter_map(|k| k.led).collect();
    let theirs: BTreeSet<u16> = cal.keys().map(|k| k.parse().unwrap()).collect();
    assert_eq!(ours, theirs, "same 87 LEDs");
    for (label, led) in [("Esc", 0), ("F1", 12), ("Space", 35), ("Fn", 59), ("Enter", 81), ("Pause", 96)] {
        let k = l.keys.iter().find(|k| k.label == label).unwrap_or_else(|| panic!("{label}"));
        assert_eq!(k.led, Some(led), "{label}");
        assert!(cal[&led.to_string()].as_str().unwrap().eq_ignore_ascii_case(label), "{label} on the calibrated map");
    }
}

#[test]
fn live_aula_keyboards_fit_the_live_frame_and_drive_only_by_cable() {
    for id in ["aula-f87", "aula-f87-pro", "aula-f99", "aula-f99-pro", "aula-f108", "aula-h108"] {
        let d = get(id).unwrap();
        assert!(matches!(d.protocol, Protocol::AulaLive), "{id}");
        assert!(d.soft_lighting(), "{id} has working lighting");
        assert!(!d.model_ids.is_empty(), "{id} is identified by its model id");
        let l = keyboard_layout(d, Some("ANSI")).unwrap();
        assert!(l.keys.iter().all(|k| k.led.is_some_and(|s| s < 126)), "{id}: every key has a slot in the 126-slot frame");
        assert!(d.limitations.iter().any(|t| t.contains("cable only")), "{id} states the cable-only limit");
    }
    assert!(!get("aula-f75-max").unwrap().keyboards.is_empty() && get("aula-f75-max").unwrap().soft_lighting());
    for id in ["aula-f108-pro", "aula-s75-pro", "aula-f98-pro"] {
        assert!(!get(id).unwrap().controllable(), "{id} stays detection only");
    }
}

mod community {
    use crate::*;

    fn wooting_like() -> String {
        r#"{
          "id": "example-community-pad", "vendor": "Example", "model": "Community Pad", "family": "Example",
          "kind": "mousepad", "usb": [{ "vid": "F0F0", "pid": "0001", "connection": "wired" }],
          "protocol": { "family": "none" }, "status": "detection_only",
          "art": { "kind": "mousepad", "outline": "M0 0 H300 V250 H0 Z", "parts": [], "accuracy": "approximate" },
          "size": [300, 250], "sources": ["Example for tests"],
          "zones": [{ "id": "edge", "label": "Edge", "led": 0, "x": 0, "y": 0, "w": 300, "h": 10 }]
        }"#
        .to_string()
    }

    #[test]
    fn community_definitions_join_lookups_until_removed() {
        let d = parse_external(&wooting_like()).unwrap();
        assert!(lookup(0xF0F0, 1).is_empty());
        set_overlay(vec![d]);
        assert_eq!(lookup(0xF0F0, 1).iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["example-community-pad"]);
        assert!(get("example-community-pad").is_some() && is_community("example-community-pad"));
        assert!(all_with_overlay().iter().any(|d| d.id == "example-community-pad"));
        // Re-validating an installed definition does not clash with itself.
        assert!(parse_external(&wooting_like()).is_ok());
        set_overlay(Vec::new());
        assert!(lookup(0xF0F0, 1).is_empty() && get("example-community-pad").is_none());
    }

    #[test]
    fn community_definitions_cannot_take_built_in_ids_or_claim_verification() {
        let built_in = &all()[0];
        let text = wooting_like().replace("example-community-pad", &built_in.id);
        assert!(parse_external(&text).unwrap_err().contains("built-in"));
        let text = wooting_like().replace("detection_only", "verified");
        assert!(parse_external(&text).unwrap_err().contains("verified"));
        let (v, p) = built_in.usb.iter().find(|u| !u.generic).and_then(|u| u.ids()).unwrap_or((0x1532, 0x008F));
        let text = wooting_like().replace("\"F0F0\"", &format!("\"{v:04X}\"")).replace("\"0001\"", &format!("\"{p:04X}\""));
        assert!(parse_external(&text).unwrap_err().contains("belong to the built-in"));
    }

    #[test]
    fn layouts_add_keyboard_variants_and_redraw_zones_without_touching_the_protocol() {
        let kb = all().iter().find(|d| d.kind == Kind::Keyboard && !d.keyboards.is_empty()).unwrap();
        let mut iso = kb.keyboards[0].clone();
        iso.variant = "Community ISO".into();
        let pkg = LayoutPackage { format: 1, device: kb.id.clone(), keyboards: vec![iso], zones: None, art: None, size: None };
        let d = apply_layout(kb, &pkg).unwrap();
        assert_eq!(d.keyboards[0].variant, "Community ISO");
        assert_eq!(d.keyboards.len(), kb.keyboards.len() + 1);
        assert_eq!((&d.protocol, d.status, &d.usb), (&kb.protocol, kb.status, &kb.usb));
        // Wrong device, wrong kind, duplicate variants.
        assert!(apply_layout(&all()[1], &pkg).is_err() || all()[1].id == kb.id);
        let mut twice = pkg.clone();
        twice.keyboards.push(twice.keyboards[0].clone());
        assert!(apply_layout(kb, &twice).unwrap_err().contains("twice"));

        let mouse = all().iter().find(|d| d.kind == Kind::Mouse && !d.zones.is_empty() && d.size.is_some()).unwrap();
        let mut zones = mouse.zones.clone();
        zones[0].x += 1.0;
        let d = apply_layout(mouse, &LayoutPackage { format: 1, device: mouse.id.clone(), keyboards: vec![], zones: Some(zones.clone()), art: None, size: None }).unwrap();
        assert_eq!(d.zones, zones);
        let mut extra = zones;
        let mut z = extra[0].clone();
        z.id = "invented".into();
        z.led = 200;
        extra.push(z);
        assert!(apply_layout(mouse, &LayoutPackage { format: 1, device: mouse.id.clone(), keyboards: vec![], zones: Some(extra), art: None, size: None }).is_err());
        assert!(apply_layout(mouse, &LayoutPackage { format: 1, device: mouse.id.clone(), keyboards: vec![kb.keyboards[0].clone()], zones: None, art: None, size: None }).is_err());
    }
}
