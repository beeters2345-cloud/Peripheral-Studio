//! Regional keyboard arrangements, worked out from the ANSI drawing.
//!
//! ANSI, ISO, ABNT2 and JIS boards of one model share the case and differ around Enter, both
//! Shifts, Backspace and the space bar. The differences are standard, so one drawing and the light
//! numbers of the extra keys are enough. An arrangement is offered only when the light numbers of
//! its keys are known; its drawing is marked `estimated`, because no such board was measured.

use std::collections::BTreeMap;
use std::sync::RwLock;

use ps_core::KeyPos;

use crate::{Definition, KeyboardLayout};

/// The owner's choice per model (definition id → arrangement).
static CHOSEN: RwLock<BTreeMap<String, String>> = RwLock::new(BTreeMap::new());

pub fn set_chosen(c: BTreeMap<String, String>) {
    if let Ok(mut m) = CHOSEN.write() {
        *m = c;
    }
}

/// `model=arrangement` for every choice, so callers notice a change.
pub fn chosen() -> Vec<String> {
    CHOSEN.read().map(|m| m.iter().map(|(k, v)| format!("{k}={v}")).collect()).unwrap_or_default()
}

/// The arrangement to draw: the owner's choice while the model still offers it.
pub(crate) fn chosen_for(d: &Definition) -> Option<String> {
    let c = CHOSEN.read().ok()?.get(&d.id)?.clone();
    options(d).contains(&c).then_some(c)
}

/// The arrangements a model can be drawn in; empty when there is no choice.
pub fn options(d: &Definition) -> Vec<String> {
    let mut v: Vec<String> = d.keyboards.iter().map(|k| k.variant.clone()).collect();
    if let Some(k) = d.keyboards.first().filter(|k| k.variant == "ANSI") {
        v.extend(["ISO", "ABNT2", "JIS"].into_iter().filter(|x| !d.keyboards.iter().any(|k| k.variant == *x) && derive(k, x).is_some()).map(String::from));
    }
    if v.len() < 2 { Vec::new() } else { v }
}

/// `k` (ANSI) as another arrangement, or `None` when its keys are not the standard ones or the
/// lights of the new keys are not known.
pub fn derive(k: &KeyboardLayout, variant: &str) -> Option<KeyboardLayout> {
    let light = |n: &str| k.regional.get(n).copied();
    let mut keys = k.keys.clone();
    let at = |keys: &[KeyPos], id: &str| keys.iter().position(|x| x.id == id);
    let near = |a: f32, b: f32| (a - b).abs() < 0.02;
    let new = |id: &str, label: &str, x: f32, y: f32, w: f32, led: Option<u16>| KeyPos { id: id.into(), label: label.into(), x, y, w, h: 1.0, led, shape: "key".into() };

    // Enter becomes two rows high; the key beside it takes the place of ANSI's Backslash.
    let (b, e) = (keys[at(&keys, "Backslash")?].clone(), keys[at(&keys, "Enter")?].clone());
    if !(near(b.w, 1.5) && near(e.w, 2.25) && near(b.x + b.w, e.x + e.w) && near(b.y + 1.0, e.y)) {
        return None;
    }
    keys.retain(|x| x.id != "Backslash");
    let i = at(&keys, "Enter")?;
    keys[i] = KeyPos { x: e.x + 1.0, y: b.y, w: 1.25, h: 2.0, ..e.clone() };
    keys.push(new("IntlHash", if variant == "JIS" { "]" } else { "#" }, e.x, e.y, 1.0, Some(light("iso2")?)));

    if matches!(variant, "ISO" | "ABNT2") {
        let i = at(&keys, "LShift")?;
        if !near(keys[i].w, 2.25) {
            return None;
        }
        keys[i].w = 1.25;
        let (x, y) = (keys[i].x + 1.25, keys[i].y);
        keys.push(new("IntlBackslash", if variant == "ISO" { "<" } else { "\\" }, x, y, 1.0, Some(light("iso1")?)));
    }
    if matches!(variant, "ABNT2" | "JIS") {
        let i = at(&keys, "RShift")?;
        if keys[i].w < 2.0 {
            return None;
        }
        let (x, y) = (keys[i].x, keys[i].y);
        keys[i].x += 1.0;
        keys[i].w -= 1.0;
        keys.push(new("IntlRo", if variant == "JIS" { "_" } else { "/" }, x, y, 1.0, Some(light("ro")?)));
    }
    if variant == "JIS" {
        let i = at(&keys, "Backspace")?;
        if !near(keys[i].w, 2.0) {
            return None;
        }
        let (x, y) = (keys[i].x, keys[i].y);
        keys[i].x += 1.0;
        keys[i].w = 1.0;
        keys.push(new("IntlYen", "¥", x, y, 1.0, Some(light("yen")?)));
        let i = at(&keys, "Space")?;
        if near(keys[i].w, 6.25) {
            let (x, y) = (keys[i].x, keys[i].y);
            keys[i].x += 1.0;
            keys[i].w = 3.25;
            for (n, id, label, dx) in [("muhenkan", "NonConvert", "無変換", 0.0), ("henkan", "Convert", "変換", 4.25), ("kana", "KanaMode", "かな", 5.25)] {
                keys.push(new(id, label, x + dx, y, 1.0, light(n)));
            }
        }
    }
    if !matches!(variant, "ISO" | "ABNT2" | "JIS") {
        return None;
    }
    // A new key must have a light of its own.
    let used = |l: u16| keys.iter().filter(|x| x.led == Some(l)).count();
    if keys.iter().filter(|x| !k.keys.iter().any(|o| o.id == x.id)).filter_map(|x| x.led).any(|l| used(l) > 1) {
        return None;
    }
    keys.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    Some(KeyboardLayout { variant: variant.into(), keys, regional: BTreeMap::new(), ..k.clone() })
}
