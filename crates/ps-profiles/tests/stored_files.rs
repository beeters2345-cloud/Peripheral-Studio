//! Files people already have on disk: profiles, calibration and adaptive calibration must load
//! with the same values and be saved back unchanged. The recordings were made with the code as it
//! was before the Phase 2 hardware work (0.4.0-alpha.3). `PS_BLESS=1` writes them again.

use std::path::{Path, PathBuf};

use ps_core::Rgb;
use ps_profiles::{CalibrationState, LightingProfile, ProfileStore};

fn recorded(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stored").join(name)
}

fn check(name: &str, now: &str) {
    if std::env::var_os("PS_BLESS").is_some() {
        std::fs::write(recorded(name), now).unwrap();
        return;
    }
    let want = std::fs::read_to_string(recorded(name)).unwrap_or_else(|e| panic!("{name}: {e}")).replace("\r\n", "\n");
    assert_eq!(want.trim_end(), now.trim_end(), "{name}");
}

fn store(name: &str) -> ProfileStore {
    let d = std::env::temp_dir().join(format!("ps-stored-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    ProfileStore::new(d)
}

const PROFILE: &str = r##"{
  "id": "evening", "name": "Evening", "adapter": "aula-f75", "modified": 1766400000,
  "lighting": {
    "source": "studio",
    "hardware": { "kind": "per_key", "colors": { "3": "#ff8800" } },
    "studio": { "brightness": 0.8, "layers": [
      { "id": "a", "name": "Wave", "visible": true, "opacity": 0.75, "effect": { "type": "wave", "colors": ["#ff0000", "#0000ff"], "speed": 0.7, "direction": "out", "width": 0.6 } },
      { "id": "b", "name": "Keys", "visible": false, "opacity": 1.0, "effect": { "type": "reactive", "color": "#ffffff", "duration": 0.8 }, "mask": [1, 2, 3] } ] },
    "lights_on": false,
    "switch_off": { "display_off": true, "idle": true, "idle_minutes": 9, "battery": true, "battery_brightness": 30, "battery_idle_minutes": 2 }
  }
}"##;

/// The oldest profiles have only the name and the lighting source.
const FIRST_PROFILE: &str = r#"{ "id": "old", "name": "Old", "adapter": "razer-naga-pro", "modified": 1, "lighting": { "source": "hardware" } }"#;

#[test]
fn profiles_keep_every_setting() {
    let s = store("profiles");
    for (name, text) in [("profile.json", PROFILE), ("first-profile.json", FIRST_PROFILE)] {
        let p: LightingProfile = serde_json::from_str(text).unwrap();
        let saved = s.save(p.clone()).unwrap();
        let mut back = s.get(&p.adapter, &saved.id).unwrap();
        assert_eq!(back.lighting, p.lighting, "{name}");
        back.modified = p.modified;
        check(name, &serde_json::to_string_pretty(&back).unwrap());
    }
}

#[test]
fn calibration_keeps_its_values_and_its_colours() {
    let s = store("calibration");
    let text = r##"{ "enabled": true, "active": "warm", "presets": [ { "id": "warm", "name": "Warm", "modified": 5, "calibration": {
        "white": { "red": 1.0, "green": 0.82, "blue": 0.61, "temperature": 0.2, "tint": -0.1 },
        "colors": { "red": { "hue": 4.0, "saturation": 0.9, "intensity": 1.0 }, "blue": { "hue": -8.0, "saturation": 1.1, "intensity": 0.8 } },
        "tone": [0.02, 0.2, 0.45, 0.7, 1.0] } } ] }"##;
    let state: CalibrationState = serde_json::from_str(text).unwrap();
    s.save_calibration("aula-f75", state).unwrap();
    let back = s.calibration("aula-f75").unwrap();
    check("calibration.json", &serde_json::to_string_pretty(&back).unwrap());
    let c = back.applied().unwrap().compile();
    let mut out = String::new();
    for i in 0..125u32 {
        let v = |n: u32| (n % 5 * 63) as u8;
        let rgb = Rgb::new(v(i), v(i / 5), v(i / 25));
        out += &format!("{} {}\n", rgb.hex(), c.apply_rgb(rgb).hex());
    }
    check("calibrated-colours.txt", &out);
    assert_eq!(s.calibration("razer-naga-pro").unwrap(), CalibrationState::default(), "one device's calibration never reaches another");
}
