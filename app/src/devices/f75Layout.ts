// AULA F75 physical layout in key units (1u = one alphanumeric key).
// `led` is the firmware matrix / LED index (column-major, led = column*6 + row) recorded in
// research/aula-f75.md. Geometry is our own 75% ANSI drawing; gaps and widths were matched to the
// keyboard view of the official app (key positions only, no artwork) on 2026-12-11.

export interface Key {
  id: string;
  label: string;
  x: number;
  y: number;
  w: number;
  led: number;
}

type Row = [id: string, label: string, w: number, led: number, gapBefore?: number][];

const rows: Row[] = [
  [
    ["Esc", "Esc", 1, 0], ["F1", "F1", 1, 12, 0.9], ["F2", "F2", 1, 18], ["F3", "F3", 1, 24], ["F4", "F4", 1, 30],
    ["F5", "F5", 1, 36, 0.35], ["F6", "F6", 1, 42], ["F7", "F7", 1, 48], ["F8", "F8", 1, 54],
    ["F9", "F9", 1, 60, 0.35], ["F10", "F10", 1, 66], ["F11", "F11", 1, 72], ["F12", "F12", 1, 78],
  ],
  [
    ["`", "`", 1, 1], ["1", "1", 1, 7], ["2", "2", 1, 13], ["3", "3", 1, 19], ["4", "4", 1, 25], ["5", "5", 1, 31],
    ["6", "6", 1, 37], ["7", "7", 1, 43], ["8", "8", 1, 49], ["9", "9", 1, 55], ["0", "0", 1, 61], ["-", "-", 1, 67],
    ["=", "=", 1, 73], ["Backspace", "Backspace", 2, 79], ["Delete", "Del", 1, 85],
  ],
  [
    ["Tab", "Tab", 1.5, 2], ["Q", "Q", 1, 8], ["W", "W", 1, 14], ["E", "E", 1, 20], ["R", "R", 1, 26], ["T", "T", 1, 32],
    ["Y", "Y", 1, 38], ["U", "U", 1, 44], ["I", "I", 1, 50], ["O", "O", 1, 56], ["P", "P", 1, 62], ["[", "[", 1, 68],
    ["]", "]", 1, 74], ["\\", "\\", 1.5, 80], ["PgUp", "PgUp", 1, 86],
  ],
  [
    ["CapsLock", "Caps", 1.75, 3], ["A", "A", 1, 9], ["S", "S", 1, 15], ["D", "D", 1, 21], ["F", "F", 1, 27], ["G", "G", 1, 33],
    ["H", "H", 1, 39], ["J", "J", 1, 45], ["K", "K", 1, 51], ["L", "L", 1, 57], [";", ";", 1, 63], ["'", "'", 1, 69],
    ["Enter", "Enter", 2.25, 81], ["PgDn", "PgDn", 1, 87],
  ],
  [
    ["LShift", "Shift", 2.25, 4], ["Z", "Z", 1, 10], ["X", "X", 1, 16], ["C", "C", 1, 22], ["V", "V", 1, 28], ["B", "B", 1, 34],
    ["N", "N", 1, 40], ["M", "M", 1, 46], [",", ",", 1, 52], [".", ".", 1, 58], ["/", "/", 1, 64],
    ["RShift", "Shift", 1.75, 70], ["Up", "↑", 1, 82], ["End", "End", 1, 88],
  ],
  [
    ["LCtrl", "Ctrl", 1.25, 5], ["LWin", "Win", 1.25, 11], ["LAlt", "Alt", 1.25, 17], ["Space", "", 6.25, 35],
    ["FN", "Fn", 1, 53, 0.25], ["RCtrl", "Ctrl", 1.25, 59], ["Left", "←", 1, 77, 0.5], ["Down", "↓", 1, 83], ["Right", "→", 1, 89],
  ],
];

export const F75_KEYS: Key[] = rows.flatMap((row, y) => {
  let x = 0;
  return row.map(([id, label, w, led, gap]) => {
    x += gap ?? 0;
    const k = { id, label, x, y: y === 0 ? 0 : y + 0.25, w, led };
    x += w;
    return k;
  });
});

/** The rotary knob sits right of F12, above the Delete column. */
export const F75_KNOB = { x: 15, y: 0, d: 1, led: 84 };
export const F75_WIDTH = 16;
export const F75_HEIGHT = 6.25;
