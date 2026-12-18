// Original device drawings. No vendor artwork is used.
import { KeyboardCanvas } from "./KeyboardCanvas";
import { MouseCanvas } from "./MouseCanvas";
import { ZoneCanvas } from "./ZoneCanvas";
import type { DeviceInfo } from "../types";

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
  if (device.adapter === "razer-naga-pro") {
    if (device.layout) return <MouseCanvas layout={device.layout} width={size === "page" ? 190 : 92} />;
    return <NagaPro width={size === "page" ? 190 : 92} />;
  }
  if (device.layout?.art && device.layout.art.kind !== "keyboard")
    return <ZoneCanvas layout={device.layout} width={size === "page" ? (device.kind === "mousepad" ? 380 : 190) : device.kind === "mousepad" ? 170 : 92} label={device.name} />;
  if (device.layout)
    return <KeyboardCanvas layout={device.layout} width={size === "page" ? 760 : 250} labels={size === "page"}
      chassis={device.adapter === "asus-tuf-a14" ? "laptop" : device.layout.art ? "definition" : "f75"} label={device.name} />;
  return <GenericArt device={device} size={size} />;
}

/** A plain outline for peripherals without a drawing (no driver yet): the kind of device, not a
 *  picture of the product, so nothing pretends to know its layout. */
function GenericArt({ device, size }: { device: DeviceInfo; size: "tile" | "page" | "tab" }) {
  const s = size === "page" ? 1.6 : 1;
  const stroke = { fill: "none", stroke: "var(--text-3)", strokeWidth: 1.5 / s, vectorEffect: "non-scaling-stroke" as const };
  switch (device.kind) {
    case "keyboard":
      return (
        <svg width={200 * s} height={76 * s} viewBox="0 0 200 76" role="img" aria-label={device.name}>
          <rect x="1" y="1" width="198" height="74" rx="6" {...stroke} />
          {[0, 1, 2, 3].map((r) => <line key={r} x1="14" x2="186" y1={16 + r * 14} y2={16 + r * 14} {...stroke} strokeDasharray="8 4" />)}
          <line x1="58" x2="142" y1="62" y2="62" {...stroke} />
        </svg>
      );
    case "mouse":
      return (
        <svg width={56 * s} height={92 * s} viewBox="0 0 56 92" role="img" aria-label={device.name}>
          <path d="M28 1C12 1 1 14 1 32v28c0 18 12 31 27 31s27-13 27-31V32C55 14 44 1 28 1z" {...stroke} />
          <line x1="28" x2="28" y1="1" y2="34" {...stroke} />
          <rect x="25" y="12" width="6" height="12" rx="3" {...stroke} />
        </svg>
      );
    case "mousepad":
      return (
        <svg width={170 * s} height={70 * s} viewBox="0 0 170 70" role="img" aria-label={device.name}>
          <rect x="1" y="1" width="168" height="68" rx="5" {...stroke} />
        </svg>
      );
    default:
      return (
        <svg width={48 * s} height={70 * s} viewBox="0 0 48 70" role="img" aria-label={device.name}>
          <rect x="10" y="1" width="28" height="22" rx="2" {...stroke} />
          <rect x="4" y="23" width="40" height="46" rx="5" {...stroke} />
        </svg>
      );
  }
}
