// Mice and mousepads drawn from their device definition: an original outline in millimetres,
// unlit details (buttons, wheel, cable) and every independently addressable lighting zone at its
// physical position. One model coordinate system, scaled uniformly by the SVG viewBox, so the
// drawing keeps its proportions at every window size and display scaling.
import { useRef, useState } from "react";
import type { KeyPos, Layout } from "../types";
import type { CanvasMode, SelectMode } from "./KeyboardCanvas";

const PAD = 6; // mm around the drawing (glow room)

export function ZoneCanvas({
  layout, colors, outlined, onSelect, onStroke, onStrokeEnd, onPress, mode = "none", width = "100%", dimUnlit = false, label,
}: {
  layout: Layout;
  colors?: (string | undefined)[];
  outlined?: Set<number>;
  onSelect?: (slots: number[], mode: SelectMode) => void;
  onStroke?: (slot: number) => void;
  onStrokeEnd?: () => void;
  onPress?: (slot: number) => void;
  mode?: CanvasMode;
  width?: number | string;
  dimUnlit?: boolean;
  label?: string;
}) {
  const svg = useRef<SVGSVGElement>(null);
  const [rect, setRect] = useState<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  const [hover, setHover] = useState<number | null>(null);
  const art = layout.art!;
  const W = layout.width + PAD * 2, H = layout.height + PAD * 2;
  const pad = art.kind === "mousepad";
  // Lighting zones are small next to the outline: hit areas get a minimum size.
  const zones = layout.keys.filter((k) => k.led != null);

  const toMm = (e: { clientX: number; clientY: number }) => {
    const r = svg.current!.getBoundingClientRect();
    // The SVG keeps its aspect ratio (xMidYMid meet): map through the drawn box.
    const s = Math.min(r.width / W, r.height / H);
    const dx = (r.width - W * s) / 2, dy = (r.height - H * s) / 2;
    return { x: (e.clientX - r.left - dx) / s - PAD, y: (e.clientY - r.top - dy) / s - PAD };
  };
  const hitPad = pad ? 4 : 2;
  const zoneAt = (p: { x: number; y: number }) => {
    let best: KeyPos | undefined, dist = Infinity;
    for (const k of zones) {
      const inside = p.x >= k.x - hitPad && p.x <= k.x + k.w + hitPad && p.y >= k.y - hitPad && p.y <= k.y + k.h + hitPad;
      if (!inside) continue;
      const d = Math.hypot(p.x - (k.x + k.w / 2), p.y - (k.y + k.h / 2));
      if (d < dist) { dist = d; best = k; }
    }
    return best;
  };
  const inRect = (k: KeyPos, r: { x0: number; y0: number; x1: number; y1: number }) => {
    const [ax, bx] = [Math.min(r.x0, r.x1), Math.max(r.x0, r.x1)];
    const [ay, by] = [Math.min(r.y0, r.y1), Math.max(r.y0, r.y1)];
    return k.x < bx && k.x + k.w > ax && k.y < by && k.y + k.h > ay;
  };

  const onDown = (e: React.PointerEvent) => {
    if (e.button !== 0 || mode === "none") return;
    const start = toMm(e);
    const z = zoneAt(start);
    if (mode === "press") { if (z?.led != null) onPress?.(z.led); return; }
    if (mode === "brush" && onStroke) {
      e.preventDefault();
      const seen = new Set<number>();
      const hit = (p: { x: number; y: number }) => { const k = zoneAt(p); if (k?.led != null && !seen.has(k.led)) { seen.add(k.led); onStroke(k.led); } };
      hit(start);
      const move = (ev: PointerEvent) => hit(toMm(ev));
      const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); onStrokeEnd?.(); };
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
      const p = toMm(ev);
      if (Math.abs(p.x - start.x) + Math.abs(p.y - start.y) > 3) moved = true;
      cur = { ...cur, x1: p.x, y1: p.y };
      if (moved) setRect(cur);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      setRect(null);
      if (moved) onSelect(zones.filter((k) => inRect(k, cur)).map((k) => k.led!), how === "toggle" ? "add" : how);
      else if (z?.led != null) onSelect([z.led], how);
      else if (how === "replace") onSelect([], "replace");
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const color = (k: KeyPos) => {
    const c = k.led != null ? colors?.[k.led] : undefined;
    return c && c !== "#000000" ? c : undefined;
  };
  const shape = (k: KeyPos, grow = 0, props: React.SVGProps<SVGElement> = {}) => {
    const x = k.x - grow, y = k.y - grow, w = k.w + grow * 2, h = k.h + grow * 2;
    if ((k.shape as string) === "ring") {
      // One LED lighting the whole edge: drawn as a band around the outline.
      const p = props as React.SVGProps<SVGRectElement>;
      return <rect x={x + 2} y={y + 2} width={w - 4} height={h - 4} rx={8} {...p} fill="none" stroke={(p.fill as string) === "none" ? p.stroke : p.fill} strokeWidth={(p.fill as string) === "none" ? p.strokeWidth : 3} />;
    }
    if (k.shape === "ellipse" || k.shape === "led")
      return <ellipse cx={x + w / 2} cy={y + h / 2} rx={w / 2} ry={h / 2} {...(props as React.SVGProps<SVGEllipseElement>)} />;
    return <rect x={x} y={y} width={w} height={h} rx={Math.min(w, h) / 2.4} {...(props as React.SVGProps<SVGRectElement>)} />;
  };
  const glow = pad ? 5 : 3.2;

  return (
    <svg ref={svg} width={width} viewBox={`${-PAD} ${-PAD} ${W} ${H}`} preserveAspectRatio="xMidYMid meet"
      role="img" aria-label={label ?? "Device"} className={`zonecanvas ${mode} ${art.kind}`}
      onPointerDown={onDown}
      onPointerMove={(e) => { if (mode !== "none") setHover(zoneAt(toMm(e))?.led ?? null); }}
      onPointerLeave={() => setHover(null)}>
      <defs>
        <linearGradient id="zc-shell" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor={pad ? "#1c1c1f" : "#232326"} />
          <stop offset="1" stopColor={pad ? "#121214" : "#111113"} />
        </linearGradient>
        <filter id="zc-glow" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation={glow} /></filter>
      </defs>

      {/* light spilling from lit zones (under the body for underglow, around strips) */}
      <g filter="url(#zc-glow)" opacity={0.85} pointerEvents="none">
        {zones.map((k) => { const c = color(k); return c ? <g key={k.id}>{shape(k, pad ? 1.5 : 1, { fill: c })}</g> : null; })}
      </g>

      <path d={art.outline} fill="url(#zc-shell)" stroke="#3c3c40" strokeWidth={pad ? 0.9 : 0.7} />

      {art.parts.map((p, i) => {
        if (p.kind === "line" && p.path) return <path key={i} d={p.path} fill="none" stroke="#2c2c30" strokeWidth={0.7} pointerEvents="none" />;
        if (p.kind === "cable") return <rect key={i} x={p.x} y={p.y} width={p.w} height={p.h} rx={p.r} fill="#0e0e0f" stroke="#2a2a2d" strokeWidth={0.5} pointerEvents="none" />;
        if (p.kind === "wheel") return <rect key={i} x={p.x} y={p.y} width={p.w} height={p.h} rx={p.r || p.w / 2} fill="#1b1b1e" stroke="#4a4a4e" strokeWidth={0.6} pointerEvents="none"><title>{p.label}</title></rect>;
        if (p.kind === "screen") return <rect key={i} x={p.x} y={p.y} width={p.w} height={p.h} rx={p.r} fill="#060607" stroke="#3a3a3e" strokeWidth={0.6} pointerEvents="none"><title>{p.label}</title></rect>;
        return <rect key={i} x={p.x} y={p.y} width={p.w} height={p.h} rx={p.r} fill="#1e1e21" stroke="#3a3a3e" strokeWidth={0.45} pointerEvents="none"><title>{p.label}</title></rect>;
      })}

      {zones.map((k) => {
        const c = color(k);
        const isOut = outlined?.has(k.led!) ?? false;
        const preview = !!rect && inRect(k, rect);
        const isHover = hover === k.led;
        return (
          <g key={k.id} className="zone" opacity={dimUnlit && !isOut ? 0.45 : 1} pointerEvents="none">
            {shape(k, 0, { fill: c ?? "#29292d", stroke: c ? "#00000055" : "#46464b", strokeWidth: 0.4, opacity: c ? 0.95 : 1 })}
            {(mode !== "none" || isOut) && shape(k, pad ? 1.6 : 1.1, {
              fill: "none", stroke: "#ffffff", strokeWidth: 0.8, className: `zring${isOut ? " on" : preview ? " near" : isHover ? " over" : ""}`,
            })}
            <title>{k.label}</title>
          </g>
        );
      })}

      {rect && (
        <rect x={Math.min(rect.x0, rect.x1)} y={Math.min(rect.y0, rect.y1)} width={Math.abs(rect.x1 - rect.x0)} height={Math.abs(rect.y1 - rect.y0)}
          fill="rgba(255,255,255,0.08)" stroke="#ffffff" strokeWidth={0.5} strokeDasharray="2 1.5" pointerEvents="none" />
      )}
    </svg>
  );
}
