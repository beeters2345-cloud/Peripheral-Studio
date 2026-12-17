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
  return null;
}
