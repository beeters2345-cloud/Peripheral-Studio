// Unified Chroma Studio: desk model helpers (pure functions, unit-testable without a backend).
import { isTested, type DeviceInfo } from "../types";
import { normScene, type Desk, type DeskDevice, type Layer, type Scene } from "../lighting/api";

export const DESK_W = 120;
export const DESK_H = 56;

/** Devices with a drawing that take streamed scenes. */
export const onDesk = (d: DeviceInfo) => !!d.layout && !!d.adapter && (isTested(d) || (!!d.layout.art && !!d.lighting));

/** Real-world-ish footprint (desk units ≈ cm) so devices start at plausible relative sizes. */
export function footprint(d: DeviceInfo): { w: number; h: number } {
  switch (d.adapter) {
    case "razer-naga-pro": return { w: 7.5, h: 11.9 };
    case "asus-tuf-a14": return { w: 28, h: 11 };
    default: {
      const l = d.layout!;
      // Definition drawings of mice and mousepads are in millimetres: desk units are centimetres.
      if (l.art && l.art.kind !== "keyboard") return { w: l.width / 10, h: l.height / 10 };
      // Definition keyboards are drawn in key units of 19.05 mm.
      if (l.art) return { w: l.width * 1.905 + 1, h: l.height * 1.905 + 1.5 };
      return { w: 32, h: (32 * l.height) / l.width + 2 };
    }
  }
}

/** Places a new device to the right of what is already on the desk. */
export function placeNew(desk: Desk, d: DeviceInfo): DeskDevice {
  const f = footprint(d);
  const right = desk.devices.reduce((m, x) => Math.max(m, x.x + x.w), 0);
  const x = Math.min(desk.width - f.w - 2, right + (desk.devices.length ? 9 : 6));
  return { device: d.id, adapter: d.adapter!, name: d.name, x: Math.max(2, x), y: (desk.height - f.h) / 2, w: f.w, h: f.h, shared: true, layers: [], visible: true };
}

export function newDesk(devices: DeviceInfo[], name = "My desk"): Desk {
  let desk: Desk = { id: "", name, width: DESK_W, height: DESK_H, layers: [], brightness: 1, synchronised: true, devices: [] };
  for (const d of devices.filter(onDesk)) desk = { ...desk, devices: [...desk.devices, placeNew(desk, d)] };
  return desk;
}

/** The scene one desk device renders: shared layers (if it takes them) under its own layers,
 *  placed in desk coordinates when the desk is synchronised. */
export function deskScene(desk: Desk, dd: DeskDevice): Scene {
  const shared: Layer[] = dd.shared ? desk.layers : [];
  return normScene({
    layers: [...shared, ...dd.layers],
    brightness: desk.brightness,
    groups: [],
    placement: desk.synchronised
      ? { x: dd.x / desk.width, y: dd.y / desk.height, w: dd.w / desk.width, h: dd.h / desk.height, aspect: desk.width / desk.height }
      : null,
  });
}

/** Keeps a rectangle inside the desk. */
export function clampRect(desk: Desk, r: { x: number; y: number; w: number; h: number }) {
  const w = Math.max(3, Math.min(desk.width, r.w));
  const h = Math.max(3, Math.min(desk.height, r.h));
  return { w, h, x: Math.max(0, Math.min(desk.width - w, r.x)), y: Math.max(0, Math.min(desk.height - h, r.y)) };
}

const NUMBER: Record<number, string> = { 2: "Two", 3: "Three", 4: "Four", 5: "Five", 6: "Six" };

/** What a desk effect becomes on each kind of device (shown under the device list). */
export function capabilityNote(d: DeviceInfo): string {
  switch (d.lighting?.kind ?? (d.adapter === "aula-f75" ? "per_key_rgb" : undefined)) {
    case "per_key_rgb": return "Per-key colour. Ambient Awareness follows the screen area under each key.";
    case "zone_rgb": {
      const zones = (d.layout?.keys ?? []).filter((k) => k.led != null);
      if (zones.length === 1) return "One colour zone. It takes the colour at its position.";
      const names = zones.length <= 4 ? ` (${zones.map((z) => z.label.replace(/ \(.*\)$/, "").toLowerCase().replace("scroll wheel", "wheel")).join(", ")})` : "";
      return `${NUMBER[zones.length] ?? zones.length} colour zones${names}. Each zone takes the colour at its position.`;
    }
    case "monochrome": return "One white zone with four levels. Colours become brightness; Ambient follows white areas.";
    default: return "Preview only.";
  }
}
