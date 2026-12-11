// Interactive keyboard drawn from the device layout the backend provides (one source of truth for
// key positions and LED slots). Shows LED colours, supports click / Ctrl-click / Shift-click and
// rectangle selection, and "press" mode for testing reactive effects in the preview.
import { useRef, useState } from "react";
import type { KeyPos, Layout } from "../types";

export type SelectMode = "replace" | "add" | "toggle";

const U = 40;
const PAD = 0.45;
const GAP = 3;

function luminance(hex: string) {
  const v = parseInt(hex.slice(1), 16);
  return (0.2126 * ((v >> 16) & 255) + 0.7152 * ((v >> 8) & 255) + 0.0722 * (v & 255)) / 255;
}

export function KeyboardCanvas({ layout, colors, selected, onSelect, onPress, mode = "none", width = 760, labels = true }: {
  layout: Layout;
  /** colors[slot] as "#rrggbb"; black or missing = unlit. */
  colors?: (string | undefined)[];
  selected?: Set<number>;
  onSelect?: (slots: number[], mode: SelectMode) => void;
  onPress?: (slot: number) => void;
  mode?: "select" | "press" | "none";
  width?: number;
  labels?: boolean;
}) {
  const svg = useRef<SVGSVGElement>(null);
  const [rect, setRect] = useState<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  const W = (layout.width + PAD * 2) * U;
  const H = (layout.height + PAD * 2) * U;

  const toUnits = (e: { clientX: number; clientY: number }) => {
    const r = svg.current!.getBoundingClientRect();
    return { x: ((e.clientX - r.left) / r.width) * W / U - PAD, y: ((e.clientY - r.top) / r.height) * H / U - PAD };
  };

  const inRect = (k: KeyPos, r: { x0: number; y0: number; x1: number; y1: number }) => {
    const [ax, bx] = [Math.min(r.x0, r.x1), Math.max(r.x0, r.x1)];
    const [ay, by] = [Math.min(r.y0, r.y1), Math.max(r.y0, r.y1)];
    return k.x < bx && k.x + k.w > ax && k.y < by && k.y + k.h > ay;
  };

  const onDown = (e: React.PointerEvent, key?: KeyPos) => {
    if (mode === "press") {
      if (key?.led != null) onPress?.(key.led);
      return;
    }
    if (mode !== "select" || !onSelect) return;
    e.preventDefault();
    const start = toUnits(e);
    const how: SelectMode = e.ctrlKey || e.metaKey ? "toggle" : e.shiftKey ? "add" : "replace";
    let moved = false;
    let cur = { x0: start.x, y0: start.y, x1: start.x, y1: start.y };
    const move = (ev: PointerEvent) => {
      const p = toUnits(ev);
      if (Math.abs(p.x - start.x) + Math.abs(p.y - start.y) > 0.15) moved = true;
      cur = { ...cur, x1: p.x, y1: p.y };
      if (moved) setRect(cur);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      setRect(null);
      if (moved) {
        const slots = layout.keys.filter((k) => k.led != null && inRect(k, cur)).map((k) => k.led!);
        onSelect(slots, how === "toggle" ? "add" : how);
      } else if (key?.led != null) {
        onSelect([key.led], how);
      } else if (how === "replace") {
        onSelect([], "replace");
      }
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const preview = rect;
  return (
    <svg
      ref={svg}
      width={width}
      viewBox={`0 0 ${W} ${H}`}
      role="img"
      aria-label="Keyboard"
      className={`kbcanvas ${mode}`}
      onPointerDown={(e) => onDown(e)}
    >
      <rect x={1} y={1} width={W - 2} height={H - 2} rx={10} fill="#0d0d0d" stroke="#3a3a3a" strokeWidth={2} />
      <rect x={10} y={10} width={W - 20} height={H - 20} rx={6} fill="#151515" />
      {layout.keys.map((k) => {
        const x = (k.x + PAD) * U + GAP;
        const y = (k.y + PAD) * U + GAP;
        const w = k.w * U - GAP * 2;
        const h = k.h * U - GAP * 2;
        if (k.shape === "knob") {
          const cx = x + w / 2, cy = y + h / 2;
          return (
            <g key={k.id} pointerEvents="none">
              <circle cx={cx} cy={cy} r={U * 0.44} fill="#1c1c1c" stroke="#4a4a4a" strokeWidth={2} />
              {Array.from({ length: 18 }, (_, i) => {
                const a = (i / 18) * Math.PI * 2;
                return <line key={i} x1={cx + Math.cos(a) * U * 0.34} y1={cy + Math.sin(a) * U * 0.34} x2={cx + Math.cos(a) * U * 0.42} y2={cy + Math.sin(a) * U * 0.42} stroke="#3a3a3a" strokeWidth={2} />;
              })}
            </g>
          );
        }
        const c = k.led != null ? colors?.[k.led] : undefined;
        const lit = !!c && c !== "#000000";
        const sel = k.led != null && selected?.has(k.led);
        const hover = preview && k.led != null && inRect(k, preview);
        const text = lit && luminance(c!) > 0.55 ? "#111" : "#d0d0d0";
        return (
          <g key={k.id} onPointerDown={(e) => { e.stopPropagation(); onDown(e, k); }} className="kbkey">
            <rect x={x} y={y} width={w} height={h} rx={3} fill={lit ? c : "#232323"} stroke={sel || hover ? "#ffffff" : lit ? c : "#353535"} strokeWidth={sel ? 2.5 : hover ? 2 : 1} strokeDasharray={hover && !sel ? "4 3" : undefined} />
            {!lit && <rect x={x + 3} y={y + 2} width={w - 6} height={h - 8} rx={2} fill="#2b2b2b" pointerEvents="none" />}
            {lit && <rect x={x + 3} y={y + 2} width={w - 6} height={h - 8} rx={2} fill="#ffffff" opacity={0.12} pointerEvents="none" />}
            {labels && k.label && (
              <text x={x + 7} y={y + 15} fill={text} fontSize={k.label.length > 3 ? 9 : 11} fontFamily="Segoe UI, sans-serif" pointerEvents="none">
                {k.label}
              </text>
            )}
          </g>
        );
      })}
      {preview && (
        <rect
          x={(Math.min(preview.x0, preview.x1) + PAD) * U}
          y={(Math.min(preview.y0, preview.y1) + PAD) * U}
          width={Math.abs(preview.x1 - preview.x0) * U}
          height={Math.abs(preview.y1 - preview.y0) * U}
          fill="rgba(255,255,255,0.08)"
          stroke="#ffffff"
          strokeDasharray="5 4"
          pointerEvents="none"
        />
      )}
    </svg>
  );
}

/** Named key groups for quick selection (ids from the layout). */
export const KEY_GROUPS: { id: string; label: string; keys: string[] }[] = [
  { id: "wasd", label: "WASD", keys: ["W", "A", "S", "D"] },
  { id: "arrows", label: "Arrows", keys: ["Up", "Down", "Left", "Right"] },
  { id: "frow", label: "F-row", keys: ["Esc", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"] },
  { id: "numbers", label: "Numbers", keys: ["Grave", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "Minus", "Equal"] },
  { id: "letters", label: "Letters", keys: "QWERTYUIOPASDFGHJKLZXCVBNM".split("") },
  { id: "mods", label: "Modifiers", keys: ["Tab", "CapsLock", "LShift", "RShift", "LCtrl", "RCtrl", "LWin", "LAlt", "Fn", "Space", "Enter", "Backspace"] },
  { id: "nav", label: "Navigation", keys: ["Delete", "PgUp", "PgDn", "End"] },
];

export function groupSlots(layout: Layout, keys: string[]) {
  return layout.keys.filter((k) => k.led != null && keys.includes(k.id)).map((k) => k.led!);
}

export function allSlots(layout: Layout) {
  return layout.keys.filter((k) => k.led != null).map((k) => k.led!);
}

export function applySelection(cur: Set<number>, slots: number[], mode: SelectMode): Set<number> {
  if (mode === "replace") return new Set(slots);
  const n = new Set(cur);
  for (const s of slots) {
    if (mode === "toggle" && n.has(s)) n.delete(s);
    else n.add(s);
  }
  return n;
}
