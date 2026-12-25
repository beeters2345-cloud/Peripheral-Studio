// The mouse with every button that can be assigned, at its place: a top view in the model's own
// outline and, for mice with a thumb grid, the side as seen with the mouse's front to the left.
// Buttons without a known position are not drawn anywhere; the list next to the drawing has all.
import type { ReactNode } from "react";
import type { DeviceInfo } from "../types";
import type { Control, Panel } from "./api";

interface Box { x: number; y: number; w: number; h: number; shape?: "chevron-up" | "chevron-down" | "chevron-left" | "chevron-right"; clip?: boolean }

const PART: Record<string, RegExp> = {
  dpi_up: /dpi stage up/i, dpi_down: /dpi stage down/i, dpi: /dpi cycle/i, scroll_mode: /scroll mode/i,
  forward: /^side forward/i, back: /^side back/i, clutch: /clutch/i, trigger: /clutch/i,
};

const NAGA_OUTLINE = "M75 6c-34 0-56 26-58 64l-4 70c-2 48 24 84 62 84s66-34 62-84l-4-70C131 32 109 6 75 6z";

interface Drawing { w: number; h: number; pad: number; unit: number; outline: string; lines: string[]; wheel: Box; at: Record<string, Box> }

function drawing(d: DeviceInfo): Drawing | null {
  let g: Omit<Drawing, "at" | "unit"> & { parts: Record<string, Box> };
  if (d.adapter === "razer-naga-pro") {
    g = { w: 150, h: 230, pad: 10, outline: NAGA_OUTLINE, lines: ["M75 8v76M20 84h110"], wheel: { x: 66, y: 28, w: 18, h: 40 },
      parts: { dpi_up: { x: 68, y: 79, w: 14, h: 11 }, dpi_down: { x: 68, y: 92, w: 14, h: 11 } } };
  } else {
    const l = d.layout, art = l?.art;
    const wheel = art?.parts.find((p) => p.kind === "wheel");
    if (!l || !art || art.kind !== "mouse" || !wheel) return null;
    const parts: Record<string, Box> = {};
    for (const [key, re] of Object.entries(PART)) {
      const p = art.parts.find((x) => x.kind === "button" && re.test(x.label ?? ""));
      if (p) parts[key] = { x: p.x, y: p.y, w: p.w, h: p.h };
    }
    g = { w: l.width, h: l.height, pad: 6, outline: art.outline, lines: art.parts.filter((p) => p.kind === "line" && p.path).map((p) => p.path!), wheel, parts };
  }
  const u = g.w / 75, w = g.wheel, cx = w.x + w.w / 2, split = Math.max(w.y + w.h + 2 * u, g.h * 0.36);
  // The scroll-down mark fits between the wheel and the first button behind it.
  const next = Math.min(...Object.values(g.parts).filter((p) => p.y > w.y + w.h && p.x < w.x + w.w && p.x + p.w > w.x).map((p) => p.y), Infinity);
  const room = Math.max(2.4 * u, Math.min(5 * u, next - w.y - w.h - 1.2 * u));
  const at: Record<string, Box> = {
    left: { x: -g.pad, y: -g.pad, w: cx + g.pad, h: split + g.pad, clip: true },
    right: { x: cx, y: -g.pad, w: g.w - cx + g.pad, h: split + g.pad, clip: true },
    middle: w,
    scroll_up: { x: w.x, y: w.y - 6 * u, w: w.w, h: 5 * u, shape: "chevron-up" },
    scroll_down: { x: w.x, y: w.y + w.h + u * 0.6, w: w.w, h: room, shape: "chevron-down" },
    tilt_left: { x: w.x - 7 * u, y: w.y + w.h / 2 - 5 * u, w: 6 * u, h: 10 * u, shape: "chevron-left" },
    tilt_right: { x: w.x + w.w + u, y: w.y + w.h / 2 - 5 * u, w: 6 * u, h: 10 * u, shape: "chevron-right" },
    ...g.parts,
  };
  return { ...g, unit: u, at };
}

/** Thumb buttons on the side view. Columns run front to back, as seen from the left side. */
function plate(controls: Control[], panel: Panel | null): { boxes: Record<number, Box>; note?: string } | null {
  const grid = controls.filter((c) => /^grid\d+$/.test(c.key) && (!c.panel || c.panel === panel));
  const boxes: Record<number, Box> = {};
  if (grid.length === 12) {
    // Photographed on a Naga: 1-2-3 stand in the front column with 3 on top.
    for (const c of grid) {
      const n = Number(c.key.slice(4)) - 1;
      boxes[c.id] = { x: 46 + Math.floor(n / 3) * 30, y: 22 + (2 - (n % 3)) * 25, w: 26, h: 21 };
    }
    return { boxes };
  }
  const six = controls.filter((c) => c.panel === "six");
  if (panel === "six" && six.length) {
    six.forEach((c, n) => { boxes[c.id] = { x: 54 + (n % 3) * 36, y: 30 + Math.floor(n / 3) * 33, w: 30, h: 27 }; });
    return { boxes, note: "The numbers follow the mouse's own numbering. Their order on the six-button plate is not confirmed yet: try one button to check." };
  }
  const two = controls.filter((c) => c.panel === "two");
  if (panel === "two" && two.length) {
    for (const c of two) boxes[c.id] = c.key === "forward" ? { x: 50, y: 40, w: 50, h: 24 } : { x: 106, y: 40, w: 50, h: 24 };
    return { boxes };
  }
  return null;
}

const SHORT = (c: Control) => c.key.match(/^(?:grid|side)(\d+)$/)?.[1] ?? (c.key === "forward" ? "5" : c.key === "back" ? "4" : "");

export function MouseMap({ device, controls, panel, selected, hovered, changed, text, onSelect, onHover }: {
  device: DeviceInfo;
  controls: Control[];
  panel: Panel | null;
  selected: number | null;
  hovered: number | null;
  /** Buttons this profile assigns. */
  changed: Set<number>;
  text: (c: Control) => string;
  onSelect: (id: number) => void;
  onHover: (id: number | null) => void;
}) {
  const top = drawing(device);
  const side = plate(controls, panel);
  const id = `mm-${device.adapter}`;

  const hot = (c: Control, b: Box, unit: number, body?: ReactNode) => {
    const cls = `mm-btn${selected === c.id ? " on" : ""}${hovered === c.id ? " over" : ""}${changed.has(c.id) ? " set" : ""}`;
    const cx = b.x + b.w / 2, cy = b.y + b.h / 2, r = Math.min(b.w, b.h) * 0.22;
    const chevron = { "chevron-up": `M${cx - r * 1.4} ${cy + r * 0.7}L${cx} ${cy - r * 0.7}L${cx + r * 1.4} ${cy + r * 0.7}`, "chevron-down": `M${cx - r * 1.4} ${cy - r * 0.7}L${cx} ${cy + r * 0.7}L${cx + r * 1.4} ${cy - r * 0.7}`,
      "chevron-left": `M${cx + r * 0.7} ${cy - r * 1.4}L${cx - r * 0.7} ${cy}L${cx + r * 0.7} ${cy + r * 1.4}`, "chevron-right": `M${cx - r * 0.7} ${cy - r * 1.4}L${cx + r * 0.7} ${cy}L${cx - r * 0.7} ${cy + r * 1.4}` };
    return (
      <g key={c.id} className={cls} role="button" tabIndex={0} aria-pressed={selected === c.id} aria-label={`${c.label}: ${text(c)}`}
        onClick={() => onSelect(c.id)} onPointerEnter={() => onHover(c.id)} onPointerLeave={() => onHover(null)} onFocus={() => onHover(c.id)} onBlur={() => onHover(null)}
        onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); onSelect(c.id); } }}>
        <rect className="mm-face" x={b.x} y={b.y} width={b.w} height={b.h} rx={b.clip ? 0 : Math.min(b.w, b.h) * 0.28} clipPath={b.clip ? `url(#${id})` : undefined} strokeWidth={unit * 0.7} />
        {b.shape && <path className="mm-mark" d={chevron[b.shape]} strokeWidth={unit * 0.9} />}
        {body}
        <title>{`${c.label}: ${text(c)}`}</title>
      </g>
    );
  };

  return (
    <div className={`mm${side ? " two" : ""}`}>
      {top && (
        <figure className="mm-view">
          <svg viewBox={`${-top.pad} ${-top.pad} ${top.w + 2 * top.pad} ${top.h + 2 * top.pad}`} role="group" aria-label={`${device.name}, seen from above`}>
            <defs><clipPath id={id}><path d={top.outline} /></clipPath></defs>
            <path className="mm-body" d={top.outline} strokeWidth={top.unit * 0.8} />
            {controls.filter((c) => top.at[c.key]?.clip).map((c) => hot(c, top.at[c.key], top.unit))}
            {top.lines.map((p, i) => <path key={i} className="mm-line" d={p} strokeWidth={top.unit * 0.7} />)}
            {controls.filter((c) => top.at[c.key] && !top.at[c.key].clip && !side?.boxes[c.id]).map((c) => hot(c, top.at[c.key], top.unit))}
          </svg>
          <figcaption>Top</figcaption>
        </figure>
      )}
      {side && (
        <figure className="mm-view side">
          <svg viewBox="0 0 206 112" role="group" aria-label="Side buttons, seen from the left with the front of the mouse to the left">
            <path className="mm-body" d="M8 84C10 42 38 10 92 8c58-2 98 26 106 76 1 10-4 18-14 18H22C12 102 7 96 8 84z" strokeWidth={1.4} />
            <path className="mm-plate" d="M34 88c0-34 10-72 40-74h66c26 4 38 38 38 74 0 6-4 9-9 9H42c-5 0-8-3-8-9z" strokeWidth={1} />
            {controls.filter((c) => side.boxes[c.id]).map((c) => {
              const b = side.boxes[c.id];
              return hot(c, b, 1.5, <text className="mm-num" x={b.x + b.w / 2} y={b.y + b.h / 2} fontSize={11}>{SHORT(c)}</text>);
            })}
          </svg>
          <figcaption>Side, front of the mouse to the left</figcaption>
          {side.note && <p className="muted small">{side.note}</p>}
        </figure>
      )}
    </div>
  );
}
