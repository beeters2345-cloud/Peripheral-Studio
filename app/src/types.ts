// Mirrors ps-core's serialized types.

export type Support =
  | "hardware"
  | "software"
  | "requires_wired"
  | "requires_service"
  | "physically_unsupported"
  | "not_implemented"
  | "not_verified";

export interface Feature {
  id: string;
  page: string;
  label: string;
  support: Support;
  note: string | null;
}

export interface Page {
  id: string;
  label: string;
}

export type Identity =
  | { state: "confirmed"; detail: string }
  | { state: "ids_only"; detail: string }
  | { state: "deferred"; detail: string }
  | { state: "mismatch"; detail: string };

export interface KeyPos {
  id: string;
  label: string;
  x: number;
  y: number;
  w: number;
  h: number;
  led: number | null;
  /** key / knob / round on keyboards; zone, rect, ellipse, led (dot) or strip on mice and mousepads. */
  shape: "key" | "knob" | "zone" | "round" | "rect" | "ellipse" | "led" | "strip" | "ring";
}

export interface Layout {
  width: number;
  height: number;
  led_slots: number;
  keys: KeyPos[];
  /** Model drawing for definition-driven devices (mm for mice and mousepads, key units for keyboards). */
  art?: Art | null;
}

export interface ArtPart {
  kind: "button" | "wheel" | "knob" | "screen" | "indicator" | "cable" | "line" | string;
  label?: string;
  x: number;
  y: number;
  w: number;
  h: number;
  r?: number;
  path?: string | null;
}

export interface Art {
  kind: "keyboard" | "mouse" | "mousepad" | "dock";
  outline: string;
  parts: ArtPart[];
  /** "reference" = checked against dimensions and photos; "approximate" = family outline at the documented size. */
  accuracy: "reference" | "approximate" | string;
}

export interface DeviceInfo {
  id: string;
  adapter: string | null;
  name: string;
  vendor: string;
  kind: "keyboard" | "mouse" | "mousepad" | "receiver" | "other";
  connection: "wired" | "receiver" | "bluetooth";
  vid: number;
  pid: number;
  firmware: string | null;
  identity: Identity;
  battery: number | null;
  interfaces: number;
  conflicts: string[];
  /** Software that also changes the device without blocking it. */
  notices?: string[];
  capabilities: { pages: Page[]; features: Feature[] };
  layout: Layout | null;
  lighting?: import("./lighting/api").LightingModel | null;
  /** Device-database entry (crates/ps-devices) the device was matched to. */
  definition?: string | null;
  /** Other models the same USB ids match: the device page asks which one it is. */
  alternatives?: string[];
}

export const SUPPORT_LABEL: Record<Support, string> = {
  hardware: "Hardware",
  software: "Software",
  requires_wired: "Requires cable",
  requires_service: "Requires background service",
  physically_unsupported: "Not supported by device",
  not_implemented: "Not yet implemented",
  not_verified: "Not yet verified",
};

export const usable = (s: Support) => s === "hardware" || s === "software";

export const CONNECTION_LABEL: Record<DeviceInfo["connection"], string> = {
  wired: "Wired",
  receiver: "2.4 GHz receiver",
  bluetooth: "Bluetooth",
};

export const IDENTITY_LABEL: Record<Identity["state"], string> = {
  confirmed: "Verified",
  ids_only: "Recognised (read-only)",
  deferred: "Check pending (read-only)",
  mismatch: "Unsupported variant (read-only)",
};

/** Models run by a dedicated, hardware-tested adapter. Every other database model is driven by
 *  a shared protocol and has not been tested on the device. */
const TESTED_ADAPTERS = ["aula-f75", "razer-naga-pro", "asus-tuf-a14"];

/** The identity line for a device: a confirmed identity on an untested model is not "Verified". */
export function identityLabel(d: DeviceInfo): string {
  if (d.identity.state === "confirmed" && d.adapter && !TESTED_ADAPTERS.includes(d.adapter)) return "Connected · model not yet tested";
  return IDENTITY_LABEL[d.identity.state];
}

export const hex4 = (n: number) => n.toString(16).toUpperCase().padStart(4, "0");
