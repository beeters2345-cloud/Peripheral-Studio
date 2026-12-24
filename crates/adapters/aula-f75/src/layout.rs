//! AULA F75 physical layout and LED slots.
//!
//! LED slot = firmware matrix index (column-major, `column * 6 + row`), recorded from the official
//! app's key definitions in research/aula-f75.md. Geometry is our own 75 % ANSI drawing, with gaps
//! and widths matched to the official app's keyboard view (key positions only, no artwork).

use ps_core::{KeyPos, Layout};

/// Slots in the per-key and live-frame tables (21 columns × 6 rows).
pub const LED_SLOTS: u16 = 126;

/// (id, label, width, led, gap before)
type Row = &'static [(&'static str, &'static str, f32, u16, f32)];

const ROWS: [Row; 6] = [
    &[
        ("Esc", "Esc", 1.0, 0, 0.0), ("F1", "F1", 1.0, 12, 0.9), ("F2", "F2", 1.0, 18, 0.0), ("F3", "F3", 1.0, 24, 0.0),
        ("F4", "F4", 1.0, 30, 0.0), ("F5", "F5", 1.0, 36, 0.35), ("F6", "F6", 1.0, 42, 0.0), ("F7", "F7", 1.0, 48, 0.0),
        ("F8", "F8", 1.0, 54, 0.0), ("F9", "F9", 1.0, 60, 0.35), ("F10", "F10", 1.0, 66, 0.0), ("F11", "F11", 1.0, 72, 0.0),
        ("F12", "F12", 1.0, 78, 0.0),
    ],
    &[
        ("Grave", "`", 1.0, 1, 0.0), ("1", "1", 1.0, 7, 0.0), ("2", "2", 1.0, 13, 0.0), ("3", "3", 1.0, 19, 0.0),
        ("4", "4", 1.0, 25, 0.0), ("5", "5", 1.0, 31, 0.0), ("6", "6", 1.0, 37, 0.0), ("7", "7", 1.0, 43, 0.0),
        ("8", "8", 1.0, 49, 0.0), ("9", "9", 1.0, 55, 0.0), ("0", "0", 1.0, 61, 0.0), ("Minus", "-", 1.0, 67, 0.0),
        ("Equal", "=", 1.0, 73, 0.0), ("Backspace", "Backspace", 2.0, 79, 0.0), ("Delete", "Del", 1.0, 85, 0.0),
    ],
    &[
        ("Tab", "Tab", 1.5, 2, 0.0), ("Q", "Q", 1.0, 8, 0.0), ("W", "W", 1.0, 14, 0.0), ("E", "E", 1.0, 20, 0.0),
        ("R", "R", 1.0, 26, 0.0), ("T", "T", 1.0, 32, 0.0), ("Y", "Y", 1.0, 38, 0.0), ("U", "U", 1.0, 44, 0.0),
        ("I", "I", 1.0, 50, 0.0), ("O", "O", 1.0, 56, 0.0), ("P", "P", 1.0, 62, 0.0), ("LBracket", "[", 1.0, 68, 0.0),
        ("RBracket", "]", 1.0, 74, 0.0), ("Backslash", "\\", 1.5, 80, 0.0), ("PgUp", "PgUp", 1.0, 86, 0.0),
    ],
    &[
        ("CapsLock", "Caps", 1.75, 3, 0.0), ("A", "A", 1.0, 9, 0.0), ("S", "S", 1.0, 15, 0.0), ("D", "D", 1.0, 21, 0.0),
        ("F", "F", 1.0, 27, 0.0), ("G", "G", 1.0, 33, 0.0), ("H", "H", 1.0, 39, 0.0), ("J", "J", 1.0, 45, 0.0),
        ("K", "K", 1.0, 51, 0.0), ("L", "L", 1.0, 57, 0.0), ("Semicolon", ";", 1.0, 63, 0.0), ("Quote", "'", 1.0, 69, 0.0),
        ("Enter", "Enter", 2.25, 81, 0.0), ("PgDn", "PgDn", 1.0, 87, 0.0),
    ],
    &[
        ("LShift", "Shift", 2.25, 4, 0.0), ("Z", "Z", 1.0, 10, 0.0), ("X", "X", 1.0, 16, 0.0), ("C", "C", 1.0, 22, 0.0),
        ("V", "V", 1.0, 28, 0.0), ("B", "B", 1.0, 34, 0.0), ("N", "N", 1.0, 40, 0.0), ("M", "M", 1.0, 46, 0.0),
        ("Comma", ",", 1.0, 52, 0.0), ("Period", ".", 1.0, 58, 0.0), ("Slash", "/", 1.0, 64, 0.0),
        ("RShift", "Shift", 1.75, 70, 0.0), ("Up", "↑", 1.0, 82, 0.0), ("End", "End", 1.0, 88, 0.0),
    ],
    &[
        ("LCtrl", "Ctrl", 1.25, 5, 0.0), ("LWin", "Win", 1.25, 11, 0.0), ("LAlt", "Alt", 1.25, 17, 0.0),
        ("Space", "", 6.25, 35, 0.0), ("Fn", "Fn", 1.0, 53, 0.25), ("RCtrl", "Ctrl", 1.25, 59, 0.0),
        ("Left", "←", 1.0, 77, 0.5), ("Down", "↓", 1.0, 83, 0.0), ("Right", "→", 1.0, 89, 0.0),
    ],
];

pub fn layout() -> Layout {
    let mut keys = Vec::with_capacity(81);
    for (r, row) in ROWS.iter().enumerate() {
        let y = if r == 0 { 0.0 } else { r as f32 + 0.25 };
        let mut x = 0.0;
        for &(id, label, w, led, gap) in row.iter() {
            x += gap;
            keys.push(KeyPos { id: id.into(), label: label.into(), x, y, w, h: 1.0, led: Some(led), shape: "key".into() });
            x += w;
        }
    }
    // The knob is a control without an LED of its own (matrix index 84 carries its key code).
    keys.push(KeyPos { id: "Knob".into(), label: "".into(), x: 15.0, y: 0.0, w: 1.0, h: 1.0, led: None, shape: "knob".into() });
    Layout { width: 16.0, height: 6.25, led_slots: LED_SLOTS, keys, art: None, variants: Vec::new(), variant: String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eighty_lit_keys_with_unique_slots_inside_the_table() {
        let l = layout();
        let mut slots: Vec<u16> = l.leds().map(|(_, s)| s).collect();
        assert_eq!(slots.len(), 80);
        slots.sort();
        slots.dedup();
        assert_eq!(slots.len(), 80, "duplicate LED slot");
        assert!(slots.iter().all(|&s| s < LED_SLOTS));
    }

    #[test]
    fn slots_follow_column_major_rule() {
        // Every key in drawing row r (0..5) sits in matrix row r: slot % 6 == r.
        let l = layout();
        for (k, s) in l.leds() {
            let row = if k.y == 0.0 { 0 } else { (k.y - 0.25) as u16 };
            assert_eq!(s % 6, row, "{} slot {s} is not in matrix row {row}", k.id);
        }
    }

    #[test]
    fn rows_end_at_board_width() {
        let l = layout();
        for r in 1..6 {
            let y = r as f32 + 0.25;
            let end = l.keys.iter().filter(|k| k.y == y).map(|k| k.x + k.w).fold(0.0, f32::max);
            assert!((end - 16.0).abs() < 1e-4, "row {r} ends at {end}");
        }
    }
}
