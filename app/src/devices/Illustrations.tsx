// Original device drawings. No vendor artwork is used.
import { F75_HEIGHT, F75_KEYS, F75_KNOB, F75_WIDTH } from "./f75Layout";
import type { DeviceInfo } from "../types";

const U = 40; // px per key unit at scale 1
const PAD = 0.45;

/** AULA F75. `colors` maps an LED index to a CSS colour (used by later stages for previews). */
export function F75({ width = 720, colors }: { width?: number; colors?: Record<number, string> }) {
  const W = (F75_WIDTH + PAD * 2) * U;
  const H = (F75_HEIGHT + PAD * 2) * U;
  const gap = 3;
  return (
    <svg width={width} viewBox={`0 0 ${W} ${H}`} role="img" aria-label="AULA F75 keyboard">
      <rect x={1} y={1} width={W - 2} height={H - 2} rx={10} fill="#0d0d0d" stroke="#3a3a3a" strokeWidth={2} />
      <rect x={10} y={10} width={W - 20} height={H - 20} rx={6} fill="#151515" />
      {F75_KEYS.map((k) => {
        const x = (k.x + PAD) * U + gap;
        const y = (k.y + PAD) * U + gap;
        const w = k.w * U - gap * 2;
        const h = U - gap * 2;
        const glow = colors?.[k.led];
        return (
          <g key={k.id}>
            <rect x={x} y={y} width={w} height={h} rx={3} fill="#232323" stroke={glow ?? "#353535"} strokeWidth={glow ? 2 : 1} />
            <rect x={x + 3} y={y + 2} width={w - 6} height={h - 8} rx={2} fill="#2b2b2b" />
            {k.label && (
              <text x={x + 7} y={y + 15} fill={glow ?? "#bdbdbd"} fontSize={k.label.length > 3 ? 9 : 11} fontFamily="Segoe UI, sans-serif">
                {k.label}
              </text>
            )}
          </g>
        );
      })}
      <g>
        <circle cx={(F75_KNOB.x + PAD + 0.5) * U} cy={(F75_KNOB.y + PAD + 0.5) * U} r={U * 0.44} fill="#1c1c1c" stroke="#4a4a4a" strokeWidth={2} />
        {Array.from({ length: 18 }, (_, i) => {
          const a = (i / 18) * Math.PI * 2;
          const cx = (F75_KNOB.x + PAD + 0.5) * U;
          const cy = (F75_KNOB.y + PAD + 0.5) * U;
          return <line key={i} x1={cx + Math.cos(a) * U * 0.34} y1={cy + Math.sin(a) * U * 0.34} x2={cx + Math.cos(a) * U * 0.42} y2={cy + Math.sin(a) * U * 0.42} stroke="#3a3a3a" strokeWidth={2} />;
        })}
      </g>
    </svg>
  );
}

/** Razer Naga Pro, top view, simplified. */
export function NagaPro({ width = 150 }: { width?: number }) {
  return (
    <svg width={width} viewBox="0 0 150 230" role="img" aria-label="Razer Naga Pro mouse">
      <path d="M75 6c-34 0-56 26-58 64l-4 70c-2 48 24 84 62 84s66-34 62-84l-4-70C131 32 109 6 75 6z" fill="#141414" stroke="#3c3c3c" strokeWidth={2} />
      <path d="M75 8v76M20 84h110" stroke="#2c2c2c" strokeWidth={2} />
      <rect x={68} y={30} width={14} height={36} rx={7} fill="#1f1f1f" stroke="#4a4a4a" strokeWidth={1.5} />
      <rect x={70} y={72} width={10} height={9} rx={2} fill="#1f1f1f" stroke="#3a3a3a" />
      <rect x={70} y={84} width={10} height={9} rx={2} fill="#1f1f1f" stroke="#3a3a3a" />
      <path d="M14 100c-4 18-4 44 0 62l6-2c-3-18-3-40 0-58z" fill="#1d1d1d" stroke="#3a3a3a" />
    </svg>
  );
}

export function DeviceArt({ device, size = "tile" }: { device: DeviceInfo; size?: "tile" | "page" | "tab" }) {
  if (device.adapter === "aula-f75") return <F75 width={size === "page" ? 760 : 250} />;
  if (device.adapter === "razer-naga-pro") return <NagaPro width={size === "page" ? 190 : 92} />;
  return null;
}
