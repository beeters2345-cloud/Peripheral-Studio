// Names of assignments and the catalogue the editor offers.
import type { Action, Control, MouseKey } from "./api";

/** KeyboardEvent.code → [USB HID usage, name]. F13–F24 are kept for buttons that open programs. */
export const KEYS: Record<string, [number, string]> = {};
const add = (code: string, usage: number, name: string) => { KEYS[code] = [usage, name]; };
for (let i = 0; i < 26; i++) { const c = String.fromCharCode(65 + i); add(`Key${c}`, 4 + i, c); }
for (let i = 1; i <= 9; i++) add(`Digit${i}`, 29 + i, String(i));
add("Digit0", 39, "0");
for (let i = 1; i <= 12; i++) add(`F${i}`, 57 + i, `F${i}`);
([["Enter", 40, "Enter"], ["Escape", 41, "Esc"], ["Backspace", 42, "Backspace"], ["Tab", 43, "Tab"], ["Space", 44, "Space"], ["Minus", 45, "-"], ["Equal", 46, "="],
  ["BracketLeft", 47, "["], ["BracketRight", 48, "]"], ["Backslash", 49, "\\"], ["Semicolon", 51, ";"], ["Quote", 52, "'"], ["Backquote", 53, "`"], ["Comma", 54, ","],
  ["Period", 55, "."], ["Slash", 56, "/"], ["CapsLock", 57, "Caps Lock"], ["PrintScreen", 70, "Print Screen"], ["ScrollLock", 71, "Scroll Lock"], ["Pause", 72, "Pause"],
  ["Insert", 73, "Insert"], ["Home", 74, "Home"], ["PageUp", 75, "Page Up"], ["Delete", 76, "Delete"], ["End", 77, "End"], ["PageDown", 78, "Page Down"],
  ["ArrowRight", 79, "Right arrow"], ["ArrowLeft", 80, "Left arrow"], ["ArrowDown", 81, "Down arrow"], ["ArrowUp", 82, "Up arrow"], ["NumLock", 83, "Num Lock"],
  ["NumpadDivide", 84, "Num /"], ["NumpadMultiply", 85, "Num *"], ["NumpadSubtract", 86, "Num -"], ["NumpadAdd", 87, "Num +"], ["NumpadEnter", 88, "Num Enter"],
  ["NumpadDecimal", 99, "Num ."], ["IntlBackslash", 100, "ISO key"], ["ContextMenu", 101, "Menu key"]] as [string, number, string][]).forEach((k) => add(...k));
for (let i = 1; i <= 9; i++) add(`Numpad${i}`, 88 + i, `Num ${i}`);
add("Numpad0", 98, "Num 0");
const NAME = new Map(Object.values(KEYS).map(([u, n]) => [u, n]));

const MODS: [number, string][] = [[1, "Ctrl"], [2, "Shift"], [4, "Alt"], [8, "Win"], [16, "Right Ctrl"], [32, "Right Shift"], [64, "Right Alt"], [128, "Right Win"]];
export const MOD_CODES: Record<string, number> = { ControlLeft: 1, ShiftLeft: 2, AltLeft: 4, MetaLeft: 8, ControlRight: 16, ShiftRight: 32, AltRight: 64, MetaRight: 128 };

export const keyText = (mods: number, usage: number) =>
  [...MODS.filter(([b]) => mods & b).map(([, n]) => n), ...(usage ? [NAME.get(usage) ?? `Key ${usage}`] : [])].join(" + ");

const MOUSE: Record<MouseKey, string> = {
  left: "Left click", right: "Right click", middle: "Middle click", back: "Back (mouse 4)", forward: "Forward (mouse 5)",
  scroll_up: "Scroll up", scroll_down: "Scroll down", tilt_left: "Scroll left", tilt_right: "Scroll right", double_click: "Double click",
};
const MEDIA: Record<string, string> = { volume_up: "Volume up", volume_down: "Volume down", mute: "Mute", play_pause: "Play or pause", next: "Next track", previous: "Previous track", stop: "Stop" };
const DPI: Record<string, string> = { up: "Next sensitivity stage", down: "Previous sensitivity stage", cycle_up: "Cycle stages up", cycle_down: "Cycle stages down" };
const PROFILE: Record<string, string> = { next: "Next on-board profile", previous: "Previous on-board profile", cycle_up: "Cycle on-board profiles", cycle_down: "Cycle on-board profiles back" };

export function actionText(a: Action | null | undefined): string {
  if (!a) return "Not read";
  switch (a.type) {
    case "default": return "Factory assignment";
    case "disabled": return "Disabled";
    case "secondary_layer": return "Second layer (hold)";
    case "scroll_mode": return "Switch scroll mode";
    case "mouse": return MOUSE[a.button];
    case "key": return keyText(a.mods, a.usage);
    case "media": return MEDIA[a.key] ?? a.key;
    case "dpi": return a.op === "stage" ? `Sensitivity stage ${a.stage}` : a.op === "clutch" ? `${a.dpi} DPI while held` : DPI[a.op] ?? a.op;
    case "profile": return a.op === "select" ? `On-board profile ${a.profile}` : PROFILE[a.op] ?? a.op;
    case "system": return a.key === "sleep" ? "Computer: sleep" : "Computer: wake";
    case "launch": return `Open ${a.path.split(/[\\/]/).pop() || "a program"}`;
    case "raw": return "Set by other software";
  }
}

export const sameAction = (a?: Action | null, b?: Action | null) => JSON.stringify(sorted(a)) === JSON.stringify(sorted(b));
const sorted = (a?: Action | null) => (a ? Object.entries(a).sort(([x], [y]) => (x < y ? -1 : 1)) : null);

export interface Option { label: string; action: Action; words?: string }
export interface Category { id: string; label: string; options: Option[] }

export function catalogue(controls: Control[]): Category[] {
  const of = (a: Action, words = ""): Option => ({ label: actionText(a), action: a, words });
  return [
    { id: "mouse", label: "Mouse", options: [
      ...(Object.keys(MOUSE) as MouseKey[]).map((button) => of({ type: "mouse", button }, "mouse button wheel tilt")),
      ...(controls.some((c) => c.key === "scroll_mode") ? [of({ type: "scroll_mode" }, "free spin tactile wheel")] : []),
    ] },
    { id: "keyboard", label: "Keyboard", options: Object.values(KEYS).map(([usage]) => of({ type: "key", mods: 0, usage }, "key keyboard")) },
    { id: "media", label: "Media", options: Object.keys(MEDIA).map((key) => of({ type: "media", key }, "media sound volume music")) },
    { id: "dpi", label: "Sensitivity", options: [
      ...Object.keys(DPI).map((op) => of({ type: "dpi", op }, "dpi")),
      ...[1, 2, 3, 4, 5].map((stage) => of({ type: "dpi", op: "stage", stage }, "dpi")),
    ] },
    { id: "profile", label: "On-board profiles", options: [
      ...Object.keys(PROFILE).map((op) => of({ type: "profile", op }, "profile switch")),
      ...[1, 2, 3, 4, 5].map((profile) => of({ type: "profile", op: "select", profile }, "profile switch")),
    ] },
    { id: "layer", label: "Second layer", options: [of({ type: "secondary_layer" }, "hypershift shift layer")] },
    { id: "program", label: "Programs", options: [] },
    { id: "system", label: "System", options: [of({ type: "system", key: "sleep" }, "power"), of({ type: "system", key: "wake" }, "power")] },
    { id: "off", label: "Disabled", options: [of({ type: "disabled" }, "off none nothing")] },
  ];
}

export const categoryOf = (a?: Action | null) =>
  !a ? "mouse" : ({ mouse: "mouse", scroll_mode: "mouse", key: "keyboard", media: "media", dpi: "dpi", profile: "profile", secondary_layer: "layer", launch: "program", system: "system", disabled: "off" } as Record<string, string>)[a.type] ?? "mouse";
