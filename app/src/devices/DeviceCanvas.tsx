// Picks the drawing for a device: the Naga Pro mouse, the ASUS laptop keyboard or the F75.
import type { ComponentProps } from "react";
import type { DeviceInfo } from "../types";
import type { SidePlate } from "../lighting/api";
import { KeyboardCanvas } from "./KeyboardCanvas";
import { MouseCanvas } from "./MouseCanvas";

export const isMouse = (d: DeviceInfo) => d.adapter === "razer-naga-pro";

export function DeviceCanvas({ device, plate, ...rest }: { device: DeviceInfo; plate?: SidePlate } & Omit<ComponentProps<typeof KeyboardCanvas>, "layout">) {
  const layout = device.layout!;
  if (isMouse(device)) {
    const { colors, outlined, onSelect, onPress, mode, dimUnlit } = rest;
    return (
      <div className="mousestage">
        <MouseCanvas layout={layout} colors={colors} outlined={outlined} onSelect={onSelect} onPress={onPress} mode={mode}
          plate={plate} dimUnlit={dimUnlit} width="100%" />
      </div>
    );
  }
  return <KeyboardCanvas layout={layout} chassis={device.adapter === "asus-tuf-a14" ? "laptop" : "f75"} label={device.name} {...rest} />;
}
