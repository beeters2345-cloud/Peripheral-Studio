// Picks the drawing for a device: the hand-drawn Naga Pro, ASUS laptop keyboard and F75, or the
// definition-driven drawing (ps-devices) for every other model.
import type { ComponentProps } from "react";
import type { DeviceInfo } from "../types";
import type { SidePlate } from "../lighting/api";
import { KeyboardCanvas } from "./KeyboardCanvas";
import { MouseCanvas } from "./MouseCanvas";
import { ZoneCanvas } from "./ZoneCanvas";

/** The Razer Naga Pro with its own adapter (side plates, adaptive calibration). */
export const isNaga = (d: DeviceInfo) => d.adapter === "razer-naga-pro";
/** Devices drawn as lighting zones rather than keys: mice and mousepads. */
export const isMouse = (d: DeviceInfo) => isNaga(d) || d.kind === "mouse" || d.kind === "mousepad" || (d.kind === "other" && !!d.layout?.art);

/** Word for the device in sentences ("Sync with mouse"). */
export const deviceNoun = (d: DeviceInfo) => (d.kind === "mousepad" ? "mousepad" : d.kind === "mouse" ? "mouse" : d.kind === "keyboard" ? "keyboard" : "device");

/** Width / height of the drawing, for stages that size themselves to it. */
export function drawingAspect(d: DeviceInfo) {
  const l = d.layout!;
  if (isNaga(d)) return 170 / 238;
  if (l.art && d.kind !== "keyboard") return (l.width + 12) / (l.height + 12);
  return (l.width + 1.1) / (l.height + 1.45);
}

export function DeviceCanvas({ device, plate, ...rest }: { device: DeviceInfo; plate?: SidePlate } & Omit<ComponentProps<typeof KeyboardCanvas>, "layout">) {
  const layout = device.layout!;
  if (isNaga(device)) {
    const { colors, outlined, onSelect, onPress, mode, dimUnlit } = rest;
    return (
      <div className="mousestage">
        <MouseCanvas layout={layout} colors={colors} outlined={outlined} onSelect={onSelect} onPress={onPress} mode={mode}
          plate={plate} dimUnlit={dimUnlit} width="100%" />
      </div>
    );
  }
  if (layout.art && layout.art.kind !== "keyboard") {
    const { colors, outlined, onSelect, onStroke, onStrokeEnd, onPress, mode, dimUnlit } = rest;
    return (
      <div className={`mousestage ${layout.art.kind}`}>
        <ZoneCanvas layout={layout} colors={colors} outlined={outlined} onSelect={onSelect} onStroke={onStroke} onStrokeEnd={onStrokeEnd}
          onPress={onPress} mode={mode} dimUnlit={dimUnlit} label={device.name} />
      </div>
    );
  }
  const chassis = device.adapter === "asus-tuf-a14" ? "laptop" : layout.art ? "definition" : "f75";
  return <KeyboardCanvas layout={layout} chassis={chassis} label={device.name} {...rest} />;
}
