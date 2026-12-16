// Keyboard colour calibration and Ambient Awareness: types (mirroring ps_rgb::calibration,
// ps_profiles::CalibrationState, ps_capture) and backend calls.
import { invoke } from "@tauri-apps/api/core";
import { hasBackend } from "../backend";
import type { HardwareLighting, Hex, Scene } from "./api";

export interface WhiteBalance {
  /** 0.2..1 */
  red: number;
  green: number;
  blue: number;
  /** -1 warmer .. 1 cooler */
  temperature: number;
  /** -1 greener .. 1 more magenta */
  tint: number;
  /** 0.2..1 */
  intensity: number;
}

export interface HueAdjust {
  /** Degrees, -30..30. */
  hue: number;
  /** 0.5..1.5 */
  saturation: number;
  /** 0.5..1.5 */
  intensity: number;
}

export const ANCHORS = ["red", "orange", "yellow", "green", "cyan", "blue", "purple", "magenta", "pink"] as const;
export type Anchor = (typeof ANCHORS)[number];

export interface Calibration {
  white: WhiteBalance;
  colors: Record<Anchor, HueAdjust>;
  /** Keyboard level for each of TONE_LEVELS. */
  tone: number[];
}

export interface CalibrationPreset {
  id: string;
  name: string;
  modified: number;
  calibration: Calibration;
}

export interface CalibrationState {
  enabled: boolean;
  active: string | null;
  presets: CalibrationPreset[];
}

export interface DisplayInfo {
  id: string;
  name: string;
  width: number;
  height: number;
  x: number;
  y: number;
  primary: boolean;
  hdr: boolean;
  sdr_white_nits: number;
}

export interface AmbientStatus {
  request: string;
  display: DisplayInfo | null;
  fallback: boolean;
  hdr: boolean;
  method: string;
  target_hz: number;
  effective_hz: number;
  limited_by: string | null;
  frames: number;
  unchanged: number;
  similar: number;
  errors: number;
  last_error: string | null;
  sample_ms: number;
  latency_ms: number;
  paused: boolean;
}

/** What the reference window shows. */
export type ReferencePattern = { kind: "solid"; color: Hex } | { kind: "gradient"; colors: Hex[] };

export const TONE_LEVELS = [0.1, 0.25, 0.5, 0.75, 1];

export const identityAdjust = (): HueAdjust => ({ hue: 0, saturation: 1, intensity: 1 });
export const identityCalibration = (): Calibration => ({
  white: { red: 1, green: 1, blue: 1, temperature: 0, tint: 0, intensity: 1 },
  colors: Object.fromEntries(ANCHORS.map((a) => [a, identityAdjust()])) as Record<Anchor, HueAdjust>,
  tone: [...TONE_LEVELS],
});

export const isIdentity = (c: Calibration) => JSON.stringify(c) === JSON.stringify(identityCalibration());

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!hasBackend()) throw new Error("The Peripheral Studio core is not running.");
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : String(e));
  }
}

/** Mirrors lighting::MonoStatus. */
export interface MonoStatus {
  coverage: number;
  luminance: number;
  /** Logical brightness of the current frame, before smoothing. */
  target: number;
  /** Logical brightness after smoothing. */
  logical: number;
  /** Handed to the level stage, after the brightness response curve. */
  requested: number;
  level: number;
  levels: number;
  /** Level the keyboard confirmed (read back), if known. */
  hardware: number | null;
}

export const calApi = {
  get: (adapter: string) => call<CalibrationState>("calibration_get", { adapter }),
  save: (adapter: string, state: CalibrationState) => call<CalibrationState>("calibration_save", { adapter, state }),
  /** The wizard's working calibration on one keyboard; null = back to the saved one. */
  preview: (device: string, calibration: Calibration | null) => call<void>("calibration_preview", { device, calibration }),
  correct: (calibration: Calibration, colors: Hex[]) => call<Hex[]>("calibration_correct", { calibration, colors }),
  /** A test pattern on the keyboard instead of its lighting; null = back to the lighting. */
  override: (device: string, scene: Scene | null) => call<void>("lighting_override", { device, scene }),
  displays: () => call<DisplayInfo[]>("displays_list"),
  ambientStatus: () => call<AmbientStatus[]>("ambient_status"),
  /** Live screen-brightness numbers of a white single-zone keyboard (null when not running). */
  monoStatus: (device: string) => call<MonoStatus | null>("ambient_mono_status", { device }),
  referenceShow: (display: string, pattern: ReferencePattern) => call<void>("reference_show", { display, pattern }),
  referenceHide: () => call<void>("reference_hide"),
  referencePattern: () => call<ReferencePattern | null>("reference_pattern"),
};

/** A whole-keyboard test colour (one static layer). */
export const solidScene = (color: Hex): Scene => ({
  layers: [{ id: "calibration", name: "Calibration", visible: true, opacity: 1, blend: "normal", effect: { type: "static", color }, mask: null, group: null }],
  brightness: 1,
  groups: [],
});

/** A left-to-right gradient across the keyboard. */
export const gradientScene = (colors: Hex[]): Scene => ({
  layers: [{ id: "calibration", name: "Calibration", visible: true, opacity: 1, blend: "normal", effect: { type: "gradient", colors, direction: "right" }, mask: null, group: null }],
  brightness: 1,
  groups: [],
});

export type Support = { level: "full" | "partial" | "none"; text: string };

/** How much of the current lighting calibration can reach (see app/src-tauri lighting.rs
 *  `calibrate_native`). */
export function calibrationSupport(source: "hardware" | "studio", hw: HardwareLighting, effectHasColour: boolean): Support {
  if (source === "studio") return { level: "full", text: "Chroma Studio effects are rendered by Peripheral Studio: every colour is calibrated." };
  if (hw.mode === "quick") return { level: "full", text: "Effects on this device are rendered by Peripheral Studio: every colour is calibrated." };
  if (hw.mode === "per_key") return { level: "full", text: "Per-key colours are calibrated before they are written to the keyboard." };
  if (hw.mode === "off") return { level: "full", text: "Lighting is off." };
  if (!effectHasColour) return { level: "none", text: "This effect's colours are generated by the keyboard itself, so they cannot be calibrated. Recreate it in Chroma Studio for calibrated colours." };
  if (hw.colour === 7) return { level: "none", text: "Random Color is generated by the keyboard itself, so it cannot be calibrated. Pick a colour, or use Chroma Studio for calibrated colours." };
  return { level: "partial", text: "The effect's colour is calibrated before it is written. The keyboard computes this effect's fades and brightness steps itself, so those are not corrected." };
}

const hex2 = (v: number) => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, "0");
export const rgbHex = (r: number, g: number, b: number): Hex => `#${hex2(r)}${hex2(g)}${hex2(b)}`;
export const greyHex = (level: number): Hex => rgbHex(level * 255, level * 255, level * 255);
