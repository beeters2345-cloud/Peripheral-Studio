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
  shape: "key" | "knob" | "zone" | "round";
}

export interface Layout {
  width: number;
  height: number;
  led_slots: number;
  keys: KeyPos[];
}

export interface DeviceInfo {
  id: string;
  adapter: string | null;
  name: string;
  vendor: string;
  kind: "keyboard" | "mouse" | "receiver" | "other";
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

export const hex4 = (n: number) => n.toString(16).toUpperCase().padStart(4, "0");
