// The F75 drawn from the device layout the backend provides (one source of truth for key
// positions and LED slots): case, plate, keycaps with legends, the volume knob and per-key light
// (tinted cap, lit legend, underglow). Interaction modes cover the Lighting page and Chroma
// Studio: rectangle / click selection, brush strokes, key presses for reactive effects.
import { useRef, useState } from "react";
import type { KeyPos, Layout } from "../types";

export type SelectMode = "replace" | "add" | "toggle";
export type CanvasMode = "none" | "select" | "brush" | "press";

const U = 40;
const PAD = 0.55;
const GAP = 2.5;
const TOP = 0.35; // extra case above the keys (cable side)

function luminance(hex: string) {
  const v = parseInt(hex.slice(1), 16);
  return (0.2126 * ((v >> 16) & 255) + 0.7152 * ((v >> 8) & 255) + 0.0722 * (v & 255)) / 255;
}

/** Legend colour: lit keys show their colour brightened, as backlit legends do. */
function legend(hex: string) {
  const v = parseInt(hex.slice(1), 16);
  const ch = [(v >> 16) & 255, (v >> 8) & 255, v & 255];
  const max = Math.max(...ch, 1);
  const k = Math.min(255 / max, 4);
  return `rgb(${ch.map((c) => Math.round(Math.min(255, c * k * 0.85 + 40))).join(",")})`;
}

const LABEL: Record<string, string> = { Backspace: "back", CapsLock: "caps", LShift: "shift", RShift: "shift", Enter: "enter", Tab: "tab", Esc: "esc", LCtrl: "ctrl", RCtrl: "ctrl", LAlt: "alt", LWin: "win", Fn: "fn", Delete: "del", RAlt: "alt", Copilot: "copilot", PgUp: "pg up", PgDn: "pg dn", End: "end" };

export function KeyboardCanvas({
  layout, colors, outlined, onSelect, onStroke, onStrokeEnd, onPress, mode = "none", width = 760, tint = 0.32, dimUnlit = false, labels = true,
  chassis = "f75", label: ariaLabel,
}: {
  /** Case drawing: the F75's (cable on top), a laptop deck (no cable, flat surround), or the
   *  model's own outline and extras from its device definition (knob, screen, indicators). */
  chassis?: "f75" | "laptop" | "definition";
  /** Accessible name; defaults to the F75. */
  label?: string;
  layout: Layout;
  /** colors[slot] as "#rrggbb"; black or missing = unlit. */
  colors?: (string | undefined)[];
  /** Keys drawn with a white outline (selection, or the keys a layer covers). */
  outlined?: Set<number>;
  onSelect?: (slots: number[], mode: SelectMode) => void;
  /** Brush: called for each key the stroke enters. */
  onStroke?: (slot: number) => void;
  onStrokeEnd?: () => void;
  onPress?: (slot: number) => void;
  mode?: CanvasMode;
  width?: number | string;
  /** How strongly the key colour tints the cap (0 = legends and glow only). */
  tint?: number;
  /** Fade keys outside `outlined` (Chroma Studio: keys the selected layer does not cover). */
  dimUnlit?: boolean;
  /** Draw key legends (off for small thumbnails). */
  labels?: boolean;
}) {
  const svg = useRef<SVGSVGElement>(null);
  const [rect, setRect] = useState<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  const [hover, setHover] = useState<number | null>(null);
  const W = (layout.width + PAD * 2) * U;
  const H = (layout.height + PAD * 2 + TOP) * U;
  const ox = PAD * U;
  const oy = (PAD + TOP) * U;

  const toUnits = (e: { clientX: number; clientY: number }) => {
    const r = svg.current!.getBoundingClientRect();
    return { x: (((e.clientX - r.left) / r.width) * W - ox) / U, y: (((e.clientY - r.top) / r.height) * H - oy) / U };
  };
  const keyAt = (p: { x: number; y: number }) =>
    layout.keys.find((k) => k.led != null && p.x >= k.x && p.x < k.x + k.w && p.y >= k.y && p.y < k.y + k.h);

  const inRect = (k: KeyPos, r: { x0: number; y0: number; x1: number; y1: number }) => {
    const [ax, bx] = [Math.min(r.x0, r.x1), Math.max(r.x0, r.x1)];
    const [ay, by] = [Math.min(r.y0, r.y1), Math.max(r.y0, r.y1)];
    return k.x < bx && k.x + k.w > ax && k.y < by && k.y + k.h > ay;
  };

  const onDown = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    const start = toUnits(e);
    const key = keyAt(start);
    if (mode === "press") {
      if (key?.led != null) onPress?.(key.led);
      return;
    }
    if (mode === "brush" && onStroke) {
      e.preventDefault();
      const seen = new Set<number>();
      const hit = (p: { x: number; y: number }) => {
        const k = keyAt(p);
        if (k?.led != null && !seen.has(k.led)) { seen.add(k.led); onStroke(k.led); }
      };
      hit(start);
      const move = (ev: PointerEvent) => hit(toUnits(ev));
      const up = () => {
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", up);
        onStrokeEnd?.();
      };
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", up);
      return;
    }
    if (mode !== "select" || !onSelect) return;
    e.preventDefault();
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

  const onMove = (e: React.PointerEvent) => {
    if (mode === "none") return;
    const k = keyAt(toUnits(e));
    setHover(k?.led ?? null);
  };

  const keys = layout.keys.filter((k) => k.shape !== "knob" && k.shape !== "round");
  const knob = layout.keys.find((k) => k.shape === "knob");
  // Round buttons that are part of the drawing only (the laptop's power button: not backlit).
  const rounds = layout.keys.filter((k) => k.shape === "round");
  // Laptop layouts store each key as its cell (cap plus half the measured gap on every side):
  // inset by that half gap so caps and gaps keep the photo's proportions.
  const gap = chassis === "laptop" ? (U * 7.2) / 69.6 : GAP;
  const color = (k: KeyPos) => {
    const c = k.led != null ? colors?.[k.led] : undefined;
    return c && c !== "#000000" ? c : undefined;
  };
  const geom = (k: KeyPos) => ({ x: ox + k.x * U + gap, y: oy + k.y * U + gap, w: k.w * U - gap * 2, h: k.h * U - gap * 2 });

  return (
    <svg
      ref={svg}
      width={width}
      viewBox={`0 0 ${W} ${H}`}
      role="img"
      aria-label={ariaLabel ?? "AULA F75 keyboard"}
      className={`kbcanvas ${mode}`}
      onPointerDown={onDown}
      onPointerMove={onMove}
      onPointerLeave={() => setHover(null)}
    >
      <defs>
        <linearGradient id="kb-case" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#2c2c2f" />
          <stop offset="0.06" stopColor="#202023" />
          <stop offset="1" stopColor="#141416" />
        </linearGradient>
        <linearGradient id="kb-cap" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#2e2e32" />
          <stop offset="1" stopColor="#222225" />
        </linearGradient>
        <radialGradient id="kb-knob" cx="0.4" cy="0.35" r="0.7">
          <stop offset="0" stopColor="#4a4a4e" />
          <stop offset="1" stopColor="#1b1b1d" />
        </radialGradient>
        <filter id="kb-glow" x="-20%" y="-20%" width="140%" height="140%">
          <feGaussianBlur stdDeviation="5" />
        </filter>
      </defs>

      {/* USB-C cable leaving the top edge, left of centre (as on the F75) */}
      {chassis === "f75" && (
        <>
          <path d={`M ${W * 0.36} 0 L ${W * 0.36} ${U * 0.42}`} stroke="#0e0e0f" strokeWidth={9} />
          <rect x={W * 0.36 - 11} y={U * 0.3} width={22} height={U * 0.22} rx={3} fill="#1a1a1c" />
        </>
      )}

      {/* Case and plate */}
      {chassis === "definition" && layout.art ? (
        <g transform={`translate(${ox} ${oy}) scale(${U})`}>
          <path d={layout.art.outline} fill="url(#kb-case)" stroke="#3b3b3f" strokeWidth={1.5} vectorEffect="non-scaling-stroke" />
        </g>
      ) : (
        <rect x={2} y={U * 0.45} width={W - 4} height={H - U * 0.47} rx={16} fill="url(#kb-case)" stroke="#3b3b3f" strokeWidth={1.5} />
      )}
      <rect x={ox - U * 0.18} y={oy - U * 0.18} width={layout.width * U + U * 0.36} height={layout.height * U + U * 0.36} rx={7} fill="#0b0b0c"
        opacity={chassis === "definition" ? 0 : 1} />
      {chassis === "definition" && layout.art && <DefinitionExtras parts={layout.art.parts} ox={ox} oy={oy} />}

      {/* Underglow: one blurred layer for all lit keys */}
      <g filter="url(#kb-glow)" opacity={0.75} pointerEvents="none">
        {keys.map((k) => {
          const c = color(k);
          if (!c) return null;
          const g = geom(k);
          return <rect key={k.id} x={g.x - 1} y={g.y - 1} width={g.w + 2} height={g.h + 2} rx={4} fill={c} />;
        })}
      </g>

      {keys.map((k) => {
        const g = geom(k);
        const c = color(k);
        const isOut = k.led != null && !!outlined?.has(k.led);
        const inPreview = !!rect && k.led != null && inRect(k, rect);
        const isHover = hover === k.led && mode !== "none";
        const faded = dimUnlit && !isOut;
        const label = LABEL[k.id] ?? k.label;
        return (
          <g key={k.id} className="kbkey" opacity={faded ? 0.45 : 1} pointerEvents="none">
            {/* skirt */}
            <rect x={g.x} y={g.y} width={g.w} height={g.h} rx={4} fill={c ? mix(c, "#161618", 0.75) : "#18181a"} stroke={c ? mix(c, "#000000", 0.35) : "#0a0a0b"} strokeWidth={1} />
            {/* top surface */}
            <rect x={g.x + 3} y={g.y + 2} width={g.w - 6} height={g.h - 7} rx={3} fill="url(#kb-cap)" />
            {c && tint > 0 && <rect x={g.x + 3} y={g.y + 2} width={g.w - 6} height={g.h - 7} rx={3} fill={c} opacity={tint} />}
            {labels && label && k.shape !== "led" && (
              <text x={g.x + (g.h < 20 ? 5 : 7)} y={g.y + Math.min(14, g.h * 0.72)} fill={c ? legend(c) : "#8d8d92"}
                fontSize={Math.min(label.length > 2 ? 8.5 : 11, g.h * 0.62)}
                fontFamily="Segoe UI, sans-serif" fontWeight={label.length > 2 ? 400 : 500}>
                {label}
              </text>
            )}
            {k.id === "Space" && <rect x={g.x + g.w / 2 - 14} y={g.y + g.h / 2 - 2} width={28} height={1.5} fill={c ? legend(c) : "#55555a"} />}
            {(isOut || inPreview || isHover) && (
              <rect x={g.x - 1} y={g.y - 1} width={g.w + 2} height={g.h + 2} rx={5} fill="none"
                stroke="#ffffff" strokeWidth={isOut ? 2 : 1.5} strokeDasharray={isOut ? undefined : "4 3"} opacity={isOut ? 1 : 0.8} />
            )}
          </g>
        );
      })}

      {rounds.map((k) => {
        const g = geom(k);
        const cx = g.x + g.w / 2, cy = g.y + g.h / 2, r = Math.min(g.w, g.h) / 2;
        return (
          <g key={k.id} pointerEvents="none" aria-hidden>
            <circle cx={cx} cy={cy} r={r} fill="#18181a" stroke="#0a0a0b" strokeWidth={1} />
            <circle cx={cx} cy={cy} r={r - 2.5} fill="url(#kb-cap)" />
            <path d={`M ${cx - r * 0.32} ${cy - r * 0.22} A ${r * 0.42} ${r * 0.42} 0 1 0 ${cx + r * 0.32} ${cy - r * 0.22}`} fill="none" stroke="#6a6a70" strokeWidth={1.3} strokeLinecap="round" />
            <line x1={cx} y1={cy - r * 0.5} x2={cx} y2={cy - r * 0.05} stroke="#6a6a70" strokeWidth={1.3} strokeLinecap="round" />
          </g>
        );
      })}

      {knob && (() => {
        const g = geom(knob);
        const cx = g.x + g.w / 2, cy = g.y + g.h / 2, r = U * 0.46;
        return (
          <g pointerEvents="none">
            <circle cx={cx} cy={cy} r={r + 2} fill="#0b0b0c" />
            <circle cx={cx} cy={cy} r={r} fill="url(#kb-knob)" stroke="#55555a" strokeWidth={1.2} />
            {Array.from({ length: 24 }, (_, i) => {
              const a = (i / 24) * Math.PI * 2;
              return <line key={i} x1={cx + Math.cos(a) * r * 0.78} y1={cy + Math.sin(a) * r * 0.78} x2={cx + Math.cos(a) * r * 0.95} y2={cy + Math.sin(a) * r * 0.95} stroke="#2a2a2d" strokeWidth={1.5} />;
            })}
            <circle cx={cx} cy={cy} r={r * 0.55} fill="#252528" />
          </g>
        );
      })()}

      {rect && (
        <rect
          x={ox + Math.min(rect.x0, rect.x1) * U}
          y={oy + Math.min(rect.y0, rect.y1) * U}
          width={Math.abs(rect.x1 - rect.x0) * U}
          height={Math.abs(rect.y1 - rect.y0) * U}
          fill="rgba(255,255,255,0.08)"
          stroke="#ffffff"
          strokeDasharray="5 4"
          pointerEvents="none"
        />
      )}
    </svg>
  );
}

/** Knobs, screens, indicator LEDs and light strips of a definition keyboard (key units). */
function DefinitionExtras({ parts, ox, oy }: { parts: import("../types").ArtPart[]; ox: number; oy: number }) {
  return (
    <g pointerEvents="none">
      {parts.map((p, i) => {
        const x = ox + p.x * U, y = oy + p.y * U, w = p.w * U, h = p.h * U;
        if (p.kind === "knob") {
          const cx = x + w / 2, cy = y + h / 2, r = Math.min(w, h) / 2;
          return (
            <g key={i}>
              <circle cx={cx} cy={cy} r={r + 2} fill="#0b0b0c" />
              <circle cx={cx} cy={cy} r={r} fill="url(#kb-knob)" stroke="#55555a" strokeWidth={1.2} />
              <circle cx={cx} cy={cy} r={r * 0.55} fill="#252528" />
              <title>{p.label}</title>
            </g>
          );
        }
        if (p.kind === "screen")
          return (
            <g key={i}>
              <rect x={x} y={y} width={w} height={h} rx={(p.r ?? 0.08) * U} fill="#0a0a0b" stroke="#3c3c40" strokeWidth={1.2} />
              <rect x={x + 4} y={y + 4} width={w - 8} height={h - 8} rx={2} fill="#050506" />
              <title>{p.label}</title>
            </g>
          );
        if (p.kind === "indicator")
          return <circle key={i} cx={x + w / 2} cy={y + h / 2} r={Math.max(2, Math.min(w, h) / 2)} fill="#2a2a2e" stroke="#46464b" strokeWidth={0.8}><title>{p.label}</title></circle>;
        if (p.kind === "cable")
          return <rect key={i} x={x} y={y} width={w} height={h} rx={3} fill="#1a1a1c" />;
        return <rect key={i} x={x} y={y} width={w} height={h} rx={(p.r ?? 0) * U} fill="#1c1c1f" stroke="#38383c" strokeWidth={0.8}><title>{p.label}</title></rect>;
      })}
    </g>
  );
}

/** `a` mixed into `b`: amount 0 = a, 1 = b. */
function mix(a: string, b: string, amount: number) {
  const pa = parseInt(a.slice(1), 16), pb = parseInt(b.slice(1), 16);
  const ch = (v: number, s: number) => (v >> s) & 255;
  const m = (s: number) => Math.round(ch(pa, s) * (1 - amount) + ch(pb, s) * amount);
  return `rgb(${m(16)},${m(8)},${m(0)})`;
}

export const isLight = (hex: string) => luminance(hex) > 0.55;

/** Named key groups for quick selection (ids from the layout). */
export const KEY_GROUPS: { id: string; label: string; keys: string[] }[] = [
  { id: "wasd", label: "WASD", keys: ["W", "A", "S", "D"] },
  { id: "arrows", label: "Arrow keys", keys: ["Up", "Down", "Left", "Right"] },
  { id: "frow", label: "Function row", keys: ["Esc", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"] },
  { id: "numbers", label: "Number row", keys: ["Grave", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "Minus", "Equal"] },
  { id: "letters", label: "Letters", keys: "QWERTYUIOPASDFGHJKLZXCVBNM".split("") },
  { id: "mods", label: "Modifiers", keys: ["Tab", "CapsLock", "LShift", "RShift", "LCtrl", "RCtrl", "LWin", "LAlt", "Fn", "Space", "Enter", "Backspace"] },
  { id: "nav", label: "Navigation", keys: ["Delete", "PgUp", "PgDn", "End"] },
];

/** Other names the same key has in other keyboards' layouts (ids or printed labels). */
const KEY_ALIASES: Record<string, string[]> = {
  Grave: ["`"], Minus: ["-", "\u2212"], Equal: ["="], CapsLock: ["Caps", "Caps Lock"], Delete: ["Del"], Backspace: ["Back"],
  Up: ["\u2191"], Down: ["\u2193"], Left: ["\u2190"], Right: ["\u2192"], LShift: ["Shift"], LCtrl: ["Ctrl"], LWin: ["Win"], LAlt: ["Alt"],
};

/** LED slots of a group's keys. A key is found by its id; a layout that names it differently
 *  (another keyboard's drawing) is matched by the key's known aliases or its printed label. */
export function groupSlots(layout: Layout, keys: string[]) {
  const lit = layout.keys.filter((k) => k.led != null);
  const out: number[] = [];
  for (const g of keys) {
    let found = lit.filter((k) => k.id === g);
    if (!found.length) {
      const names = [g, ...(KEY_ALIASES[g] ?? [])].map((n) => n.toLowerCase());
      found = lit.filter((k) => names.includes(k.id.toLowerCase()) || (!!k.label && names.includes(k.label.toLowerCase())));
    }
    for (const k of found) if (!out.includes(k.led!)) out.push(k.led!);
  }
  return out;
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
