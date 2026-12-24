// The Razer Naga Pro drawn as an original top/side view with its three lighting zones (scroll
// wheel, logo, side-panel buttons), positioned from the device layout the backend provides. Zone
// light shows as a tinted surface plus a soft glow, like the KeyboardCanvas keys. The side panel
// is drawn for the plate the owner selected; only the 12-button plate is lit.
import { useState } from "react";
import type { KeyPos, Layout } from "../types";
import type { SidePlate } from "../lighting/api";
import type { SelectMode } from "./KeyboardCanvas";

export function MouseCanvas({
  layout, colors, outlined, onSelect, onPress, mode = "none", width = 260, plate = "twelve", dimUnlit = false,
}: {
  layout: Layout;
  colors?: (string | undefined)[];
  outlined?: Set<number>;
  onSelect?: (slots: number[], mode: SelectMode) => void;
  onPress?: (slot: number) => void;
  mode?: "none" | "select" | "brush" | "press";
  width?: number | string;
  plate?: SidePlate;
  dimUnlit?: boolean;
}) {
  const zone = (id: string) => layout.keys.find((k) => k.id === id);
  const lit = (k?: KeyPos) => {
    const c = k?.led != null ? colors?.[k.led] : undefined;
    return c && c !== "#000000" ? c : undefined;
  };
  const sideLit = plate === "twelve";
  const click = (k: KeyPos | undefined, e: React.MouseEvent) => {
    if (!k || k.led == null) return;
    if (mode === "press") onPress?.(k.led);
    else if (mode === "select" || mode === "brush") onSelect?.([k.led], e.ctrlKey || e.metaKey ? "toggle" : e.shiftKey ? "add" : "replace");
  };
  const ring = (k?: KeyPos) => k?.led != null && outlined?.has(k.led);
  const faded = (k?: KeyPos) => dimUnlit && !ring(k);
  const wheel = zone("wheel"), logo = zone("logo"), side = zone("side");
  const interactive = mode !== "none";
  const [hover, setHover] = useState<string | null>(null);
  const over = (k: KeyPos) => ({ onPointerEnter: () => setHover(k.id), onPointerLeave: () => setHover((h) => (h === k.id ? null : h)) });

  return (
    <svg width={width} viewBox={`-10 -4 ${layout.width + 20} ${layout.height + 8}`} role="img" aria-label="Razer Naga Pro mouse"
      className={`mousecanvas ${mode}`}>
      <defs>
        <linearGradient id="ms-shell" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#222225" />
          <stop offset="1" stopColor="#111113" />
        </linearGradient>
        <filter id="ms-glow" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="6" /></filter>
      </defs>

      {/* glow under lit zones */}
      <g filter="url(#ms-glow)" opacity={0.8} pointerEvents="none">
        {wheel && lit(wheel) && <rect x={wheel.x} y={wheel.y} width={wheel.w} height={wheel.h} rx={9} fill={lit(wheel)} />}
        {logo && lit(logo) && <circle cx={logo.x + logo.w / 2} cy={logo.y + logo.h / 2} r={logo.w / 2} fill={lit(logo)} />}
        {side && sideLit && lit(side) && <rect x={side.x} y={side.y} width={side.w} height={side.h} rx={6} fill={lit(side)} />}
      </g>

      {/* shell */}
      <path d="M75 6c-34 0-56 26-58 64l-4 70c-2 48 24 84 62 84s66-34 62-84l-4-70C131 32 109 6 75 6z" fill="url(#ms-shell)" stroke="#3c3c40" strokeWidth={2} />
      <path d="M75 8v76M20 84h110" stroke="#2c2c30" strokeWidth={2} />
      <rect x={70} y={72} width={10} height={9} rx={2} fill="#1f1f22" stroke="#3a3a3e" />
      <rect x={70} y={84} width={10} height={9} rx={2} fill="#1f1f22" stroke="#3a3a3e" />

      {/* scroll wheel */}
      {wheel && (
        <g className="zone" {...over(wheel)} opacity={faded(wheel) ? 0.45 : 1} onClick={(e) => click(wheel, e)} style={{ cursor: interactive ? "pointer" : undefined }}>
          <rect x={wheel.x} y={wheel.y} width={wheel.w} height={wheel.h} rx={9} fill="#1c1c1f" stroke="#4a4a4e" strokeWidth={1.5} />
          {lit(wheel) && <rect x={wheel.x + 2} y={wheel.y + 2} width={wheel.w - 4} height={wheel.h - 4} rx={7} fill={lit(wheel)} opacity={0.55} />}
          {Array.from({ length: 7 }, (_, i) => (
            <line key={i} x1={wheel.x + 4} x2={wheel.x + wheel.w - 4} y1={wheel.y + 6 + i * ((wheel.h - 12) / 6)} y2={wheel.y + 6 + i * ((wheel.h - 12) / 6)} stroke="#0d0d0f" strokeWidth={1.2} />
          ))}
          <title>{wheel.label}</title>
        </g>
      )}

      {/* logo: an original three-curve mark, not the vendor logo */}
      {logo && (
        <g className="zone" {...over(logo)} opacity={faded(logo) ? 0.45 : 1} onClick={(e) => click(logo, e)} style={{ cursor: interactive ? "pointer" : undefined }}>
          <circle cx={logo.x + logo.w / 2} cy={logo.y + logo.h / 2} r={logo.w / 2} fill="#151517" stroke="#2f2f33" />
          <g fill="none" stroke={lit(logo) ?? "#3a3a3e"} strokeWidth={2.4} strokeLinecap="round">
            {[0, 120, 240].map((a) => (
              <path key={a} transform={`rotate(${a} ${logo.x + logo.w / 2} ${logo.y + logo.h / 2})`}
                d={`M${logo.x + logo.w / 2} ${logo.y + 7} q 9 6 3 ${logo.h / 2 - 9}`} />
            ))}
          </g>
          <title>{logo.label}</title>
        </g>
      )}

      {/* side panel (left side, drawn as a strip; the button pattern follows the plate) */}
      {side && (
        <g className="zone" {...over(side)} opacity={faded(side) ? 0.45 : 1} onClick={(e) => click(side, e)} style={{ cursor: interactive ? "pointer" : undefined }}>
          <rect x={side.x} y={side.y} width={side.w} height={side.h} rx={6} fill="#18181b" stroke="#3a3a3e" />
          {sideButtons(plate, side).map((b, i) => (
            <rect key={i} x={b.x} y={b.y} width={b.w} height={b.h} rx={1.8}
              fill={sideLit && lit(side) ? lit(side) : "#232327"} opacity={sideLit && lit(side) ? 0.75 : 1} stroke="#0c0c0e" strokeWidth={0.8} />
          ))}
          <title>{sideLit ? side.label : `Side panel (${plate === "two" ? "2" : "6"}-button plate, unlit)`}</title>
        </g>
      )}

      {[wheel, logo, side].map((k) => k && (interactive || ring(k)) && (
        <rect key={k.id} className={`ring${ring(k) ? " on" : hover === k.id && k.led != null ? " over" : ""}`}
          x={k.x - 2} y={k.y - 2} width={k.w + 4} height={k.h + 4} rx={8} pointerEvents="none" />
      ))}
    </svg>
  );
}

function sideButtons(plate: SidePlate, s: KeyPos) {
  const out: { x: number; y: number; w: number; h: number }[] = [];
  if (plate === "two") {
    out.push({ x: s.x + 3, y: s.y + 10, w: s.w - 6, h: 22 }, { x: s.x + 3, y: s.y + 36, w: s.w - 6, h: 22 });
  } else if (plate === "six") {
    for (let r = 0; r < 3; r++) for (let c = 0; c < 2; c++) out.push({ x: s.x + 2 + c * (s.w / 2 - 1), y: s.y + 8 + r * 20, w: s.w / 2 - 3, h: 16 });
  } else {
    for (let r = 0; r < 4; r++) for (let c = 0; c < 3; c++) out.push({ x: s.x + 1.5 + c * ((s.w - 3) / 3), y: s.y + 4 + r * ((s.h - 8) / 4), w: (s.w - 3) / 3 - 1.5, h: (s.h - 8) / 4 - 2 });
  }
  return out;
}
