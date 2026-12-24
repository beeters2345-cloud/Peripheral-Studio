//! ASUS TUF Gaming A14 (FA401) keyboard layout, in key units (1u = one key pitch, about 19 mm).
//!
//! Every key edge below was measured on a straight top-down photo of an FA401 (LaptopMedia's
//! review, image `2024/09/4-32.jpg`, 1920×1080; the photo is not stored in this repository) by
//! detecting the dark gaps between keys along each row and column. In that photo one key pitch
//! is 69.6 px, a key cap 55 px wide, the gap 14.5 px.
//!
//! The layout, from top to bottom:
//! - four hotkeys (volume down, volume up, microphone mute, Armoury Crate) and the round power
//!   button above F12;
//! - the function row: Esc, F1–F12 at the full key pitch but about 0.6 key high, Delete;
//! - number row with a narrow ` key and a 1.5u Backspace; Tab, Caps and Shift rows;
//! - a taller bottom row (Ctrl, Fn, Windows, Alt, Space, Alt, Copilot) with half-height arrows:
//!   Up above Down in the middle column, Left and Right level with Down.
//!
//! Each key is stored as its cell (cap plus half the gap on every side), so the canvas draws the
//! cap by insetting the cell by the gap: positions and proportions stay exact at any size.
//!
//! The backlight is one white zone and every key is backlit, hotkeys included (owner's check on
//! the FA401WV, 2026-12-12), so every key is LED slot 0. The power button is not backlit: it is
//! drawn (shape `round`) but has no LED slot and cannot be selected.

use ps_core::{KeyPos, Layout};

/// Photo pixels per key pitch.
const P: f32 = 69.6;
/// Half the gap between two caps, in photo pixels.
const HALF_GAP: f32 = 7.2;
/// Photo coordinates of the layout's origin (left edge of Ctrl/Shift/Caps, top of the power button).
const X0: f32 = 464.0 - HALF_GAP;
const Y0: f32 = 210.0 - HALF_GAP;

/// A key from its cap edges in photo pixels.
fn cap(id: &str, label: &str, x0: f32, x1: f32, y0: f32, y1: f32) -> KeyPos {
    KeyPos {
        id: id.into(),
        label: label.into(),
        x: (x0 - HALF_GAP - X0) / P,
        y: (y0 - HALF_GAP - Y0) / P,
        w: (x1 - x0 + 2.0 * HALF_GAP) / P,
        h: (y1 - y0 + 2.0 * HALF_GAP) / P,
        led: Some(0),
        shape: "key".into(),
    }
}

/// Keys at the row's measured pitch (first to last cap edge), caps 55 px wide, starting at `x0`.
fn run(out: &mut Vec<KeyPos>, ids: &[(&str, &str)], x0: f32, last: f32, (y0, y1): (f32, f32)) {
    let pitch = (last - x0) / (ids.len() - 1) as f32;
    for (i, (id, label)) in ids.iter().enumerate() {
        let a = x0 + i as f32 * pitch;
        out.push(cap(id, label, a, a + 55.0, y0, y1));
    }
}

pub fn layout() -> Layout {
    let mut k = Vec::with_capacity(90);
    // Hotkeys (y 221–245) and the power button (round, about 46 px across, above F12).
    let hot = (221.0, 245.0);
    for (i, (id, label)) in [("VolDown", "vol−"), ("VolUp", "vol+"), ("MicMute", "mic"), ("Armoury", "AC")].iter().enumerate() {
        let a = 597.0 + i as f32 * P;
        k.push(cap(id, label, a, a + 55.0, hot.0, hot.1));
    }
    let mut power = cap("Power", "", 1336.0, 1382.0, 210.0, 250.0);
    power.led = None;
    power.shape = "round".into();
    k.push(power);
    // Function row (y 266–298): Esc, a wider gap, F1–F12, Delete.
    let fr = (266.0, 298.0);
    k.push(cap("Esc", "Esc", 466.0, 521.0, fr.0, fr.1));
    let f: Vec<(String, String)> = (1..=12).map(|i| (format!("F{i}"), format!("F{i}"))).collect();
    let f: Vec<(&str, &str)> = f.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    run(&mut k, &f, 562.5, 1332.0, fr);
    k.push(cap("Delete", "Del", 1402.0, 1457.0, fr.0, fr.1));
    // Number row (y 313–364).
    let r = (313.0, 364.0);
    k.push(cap("Grave", "`", 465.0, 505.0, r.0, r.1));
    run(&mut k, &[("1", "1"), ("2", "2"), ("3", "3"), ("4", "4"), ("5", "5"), ("6", "6"), ("7", "7"), ("8", "8"), ("9", "9"), ("0", "0"), ("Minus", "-"), ("Equal", "=")], 519.0, 1282.0, r);
    k.push(cap("Backspace", "Backspace", 1351.0, 1458.0, r.0, r.1));
    // Tab row (y 379–430).
    let r = (379.0, 430.0);
    k.push(cap("Tab", "Tab", 465.0, 539.0, r.0, r.1));
    run(&mut k, &[("Q", "Q"), ("W", "W"), ("E", "E"), ("R", "R"), ("T", "T"), ("Y", "Y"), ("U", "U"), ("I", "I"), ("O", "O"), ("P", "P"), ("LBracket", "["), ("RBracket", "]")], 554.0, 1317.0, r);
    k.push(cap("Backslash", "\\", 1387.0, 1458.0, r.0, r.1));
    // Caps row (y 444–496).
    let r = (444.0, 496.0);
    k.push(cap("CapsLock", "Caps", 464.0, 556.0, r.0, r.1));
    run(&mut k, &[("A", "A"), ("S", "S"), ("D", "D"), ("F", "F"), ("G", "G"), ("H", "H"), ("J", "J"), ("K", "K"), ("L", "L"), ("Semicolon", ";"), ("Quote", "'")], 571.0, 1266.0, r);
    k.push(cap("Enter", "Enter", 1335.0, 1459.0, r.0, r.1));
    // Shift row (y 511–562).
    let r = (511.0, 562.0);
    k.push(cap("LShift", "Shift", 464.0, 591.0, r.0, r.1));
    run(&mut k, &[("Z", "Z"), ("X", "X"), ("C", "C"), ("V", "V"), ("B", "B"), ("N", "N"), ("M", "M"), ("Comma", ","), ("Period", "."), ("Slash", "/")], 605.0, 1231.0, r);
    k.push(cap("RShift", "Shift", 1301.0, 1459.0, r.0, r.1));
    // Bottom row (y 577–640, taller than the others) with half-height arrows.
    let r = (577.0, 640.0);
    for (id, label, a, b) in [
        ("LCtrl", "Ctrl", 464.0, 521.0),
        ("Fn", "Fn", 535.0, 590.0),
        ("LWin", "Win", 605.0, 660.0),
        ("LAlt", "Alt", 674.0, 729.0),
        ("Space", "", 744.0, 1078.0),
        ("RAlt", "Alt", 1093.0, 1148.0),
        ("Copilot", "Copilot", 1162.0, 1235.0),
    ] {
        k.push(cap(id, label, a, b, r.0, r.1));
    }
    // Up and Down are only 6 px apart: their cells meet in the middle of that gap.
    let mut up = cap("Up", "↑", 1325.0, 1386.0, 577.0, 605.0);
    up.h -= (HALF_GAP - 3.0) / P;
    k.push(up);
    for (id, label, a, b) in [("Left", "←", 1250.0, 1310.0), ("Down", "↓", 1325.0, 1386.0), ("Right", "→", 1400.0, 1461.0)] {
        let mut c = cap(id, label, a, b, 611.0, 640.0);
        c.y += (HALF_GAP - 3.0) / P;
        c.h -= (HALF_GAP - 3.0) / P;
        k.push(c);
    }
    let width = k.iter().map(|x| x.x + x.w).fold(0.0, f32::max);
    let height = k.iter().map(|x| x.y + x.h).fold(0.0, f32::max);
    Layout { width, height, led_slots: 1, keys: k, art: None, variants: Vec::new(), variant: String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fa401_layout_is_tenkeyless_with_copilot_and_one_zone() {
        let l = layout();
        let ids: Vec<&str> = l.keys.iter().map(|k| k.id.as_str()).collect();
        for must in ["Esc", "F12", "Delete", "Backspace", "Enter", "Copilot", "Fn", "Up", "Down", "Left", "Right", "Space"] {
            assert!(ids.contains(&must), "{must}");
        }
        assert!(!ids.iter().any(|i| i.starts_with("Num")), "no number pad");
        assert_eq!(l.led_slots, 1);
        assert!(l.leds().all(|(_, s)| s == 0), "single zone");
        // Alphanumeric rows hold the usual counts (row of Q: Tab, 12 keys, backslash).
        let row = |id: &str| { let y = l.keys.iter().find(|k| k.id == id).unwrap().y; l.keys.iter().filter(|k| (k.y - y).abs() < 1e-3).count() };
        assert_eq!(row("Q"), 14);
        assert_eq!(row("A"), 13);
        assert_eq!(row("Z"), 12);
        assert_eq!(row("1"), 14);
        // 14.5 key pitches wide (photo: 997 px of caps), cells never overlap.
        assert!((14.2..14.8).contains(&l.width), "{}", l.width);
        for a in &l.keys {
            for b in &l.keys {
                if a.id < b.id {
                    let e = 0.01; // photo measurement noise: under one photo pixel
                    let apart = a.x + a.w <= b.x + e || b.x + b.w <= a.x + e || a.y + a.h <= b.y + e || b.y + b.h <= a.y + e;
                    assert!(apart, "{} overlaps {}", a.id, b.id);
                }
            }
        }
        // Every backlit key, hotkeys included, is the single zone; the power button is drawn only.
        assert!(l.keys.iter().filter(|k| k.id != "Power").all(|k| k.led == Some(0)));
        assert!(l.keys.iter().any(|k| k.id == "Power" && k.led.is_none() && k.shape == "round"));
        // Regular keys are square cells of one pitch; the right edges of the alphanumeric block line up.
        let q = l.keys.iter().find(|k| k.id == "Q").unwrap();
        assert!((q.w - 1.0).abs() < 0.01, "{}", q.w);
        let right = |id: &str| { let k = l.keys.iter().find(|k| k.id == id).unwrap(); k.x + k.w };
        for id in ["Backspace", "Backslash", "Enter", "RShift", "Delete"] {
            assert!((right(id) - right("Enter")).abs() < 0.03, "{id}");
        }
    }
}
