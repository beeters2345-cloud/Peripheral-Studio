// Adaptive hardware calibration: types mirroring ps_rgb::adaptive and the backend calls.
// The interpolation itself runs only in the Peripheral Studio core (one implementation); the
// interface asks it what a profile does to colours (`evaluate`).
import { invoke } from "@tauri-apps/api/core";
import { hasBackend } from "../backend";
import type { Hex } from "./api";

export type PointStatus = "untested" | "working" | "faulty";

export interface AdaptivePoint {
  id: string;
  name: string;
  /** Degrees 0..360 (ignored for neutral points). */
  hue: number;
  /** HSV saturation 0..1. */
  saturation: number;
  /** Highest stable brightness 0..1. */
  max: number;
  /** Red, green, blue levels 0..1. */
  channels: [number, number, number];
  status: PointStatus;
  builtin: boolean;
}

/** One calibration (points and margin) on some LED slots: the unit the core compiles, and what
 *  the wizard and the curve work on for the zone being calibrated. */
export interface AdaptiveProfile {
  id: string;
  name: string;
  modified: number;
  zones: number[];
  /** 0..0.3 */
  margin: number;
  points: AdaptivePoint[];
}

/** The adaptive calibration of one explicitly selected LED slot (mirrors ps_rgb ZoneCalibration). */
export interface ZoneCalibration {
  slot: number;
  enabled: boolean;
  margin: number;
  points: AdaptivePoint[];
}

/** Calibration kept from a version that did not ask for a zone; applies nowhere until assigned. */
export interface PendingCalibration {
  margin: number;
  points: AdaptivePoint[];
  former_zones: number[];
}

/** Calibrations for one physical side panel, independent per zone. */
export interface SidePanelProfile {
  id: string;
  name: string;
  modified: number;
  zones: ZoneCalibration[];
  pending: PendingCalibration | null;
}

export interface AdaptiveState {
  version: number;
  enabled: boolean;
  active: string | null;
  profiles: SidePanelProfile[];
  /** Names the owner gave LED slots after identifying them (slot → name). */
  zone_names: Record<string, string>;
}

export type CompareMode = "original" | "calibrated" | "adaptive";
export interface Evaluated { calibrated: Hex; compensated: Hex }

/** Saturation below which a point is neutral (white or grey); matches the core. */
export const NEUTRAL_SAT = 0.15;
export const MAX_MARGIN = 0.3;

const p = (id: string, name: string, hue: number, saturation: number): AdaptivePoint =>
  ({ id, name, hue, saturation, max: 1, channels: [1, 1, 1], status: "untested", builtin: true });

/** The nine default points, as the core defines them. */
export const defaultPoints = (): AdaptivePoint[] => [
  p("red", "Red", 0, 1), p("orange", "Orange", 30, 1), p("yellow", "Yellow", 60, 1), p("green", "Green", 120, 1),
  p("cyan", "Cyan", 180, 1), p("blue", "Blue", 240, 1), p("purple", "Purple", 270, 1), p("magenta", "Magenta", 300, 1),
  p("white", "White", 0, 0),
];

export const newAdaptiveProfile = (name: string, zones: number[]): AdaptiveProfile =>
  ({ id: "", name, modified: 0, zones, margin: 0, points: defaultPoints() });

export const newPanel = (id: string, name: string): SidePanelProfile => ({ id, name, modified: 0, zones: [], pending: null });
export const newZone = (slot: number): ZoneCalibration => ({ slot, enabled: true, margin: 0, points: defaultPoints() });
/** A zone's calibration as a compile unit (for the curve, the wizard and evaluation). */
export const zoneUnit = (z: ZoneCalibration): AdaptiveProfile => ({ id: "", name: "", modified: 0, zones: [z.slot], margin: z.margin, points: z.points });
/** Whether a zone's calibration limits anything at all. */
export const zoneLimits = (z: { margin: number; points: AdaptivePoint[] }) =>
  z.margin > 0 || z.points.some((p) => p.max < 0.999 || p.channels.some((c) => c < 0.999));
/** Replaces (or adds) one zone's calibration in a panel. */
export const withZone = (p: SidePanelProfile, z: ZoneCalibration): SidePanelProfile =>
  ({ ...p, zones: [...p.zones.filter((x) => x.slot !== z.slot), z].sort((a, b) => a.slot - b.slot) });

export const resetPoint = (pt: AdaptivePoint): AdaptivePoint => ({ ...pt, max: 1, channels: [1, 1, 1], status: "untested" });

// ---- colour helpers ---------------------------------------------------------------------------

const h2 = (n: number) => Math.round(Math.max(0, Math.min(255, n))).toString(16).padStart(2, "0");
export const rgbHex = (r: number, g: number, b: number): Hex => `#${h2(r)}${h2(g)}${h2(b)}`;
export const hexRgb = (c: Hex): [number, number, number] => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16) || 0) as [number, number, number];

/** HSV (hue in degrees, s and v 0..1) → hex. */
export function hsvHex(h: number, s: number, v: number): Hex {
  const f = (n: number) => {
    const k = (n + h / 60) % 6;
    return v - v * s * Math.max(0, Math.min(k, 4 - k, 1));
  };
  return rgbHex(f(5) * 255, f(3) * 255, f(1) * 255);
}

/** Hue (degrees), saturation and value (0..1) of a hex colour. */
export function hexHsv(c: Hex): [number, number, number] {
  const [r, g, b] = hexRgb(c).map((x) => x / 255);
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min;
  if (max <= 0) return [0, 0, 0];
  let h = 0;
  if (d > 0) {
    if (max === r) h = 60 * ((((g - b) / d) % 6 + 6) % 6);
    else if (max === g) h = 60 * ((b - r) / d + 2);
    else h = 60 * ((r - g) / d + 4);
  }
  return [h, d / max, max];
}

export const valueOf = (c: Hex) => Math.max(...hexRgb(c)) / 255;
/** The colour of a point at a brightness, with its channel levels. */
export const pointColor = (pt: AdaptivePoint, v = 1): Hex => {
  const [r, g, b] = hexRgb(hsvHex(pt.hue, pt.saturation, v));
  return rgbHex(r * pt.channels[0], g * pt.channels[1], b * pt.channels[2]);
};

/** Shortest distance between two hues, in degrees. */
export const hueDist = (a: number, b: number) => Math.abs(((a - b + 540) % 360) - 180);

// ---- backend ------------------------------------------------------------------------------------

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!hasBackend()) throw new Error("The Peripheral Studio core is not running.");
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : String(e));
  }
}

export const adaptiveApi = {
  get: (adapter: string) => call<AdaptiveState>("adaptive_get", { adapter }),
  save: (adapter: string, state: AdaptiveState) => call<AdaptiveState>("adaptive_save", { adapter, state }),
  /** The wizard's working side panel profile on one device (`null` = back to the stored one). */
  preview: (device: string, profile: SidePanelProfile | null) => call<void>("adaptive_preview", { device, profile }),
  evaluate: (adapter: string, profile: AdaptiveProfile | null, colors: Hex[]) => call<Evaluated[]>("adaptive_evaluate", { adapter, profile, colors }),
  compare: (device: string, mode: CompareMode) => call<void>("lighting_compare", { device, mode }),
  /** A test colour on some slots; `others` sets every other slot (zone identification). */
  zoneTest: (device: string, test: { slots: number[]; color: Hex; others?: Hex | null } | null) => call<void>("lighting_zone_test", { device, test }),
  sent: (device: string) => call<Hex[] | null>("lighting_sent", { device }),
};
