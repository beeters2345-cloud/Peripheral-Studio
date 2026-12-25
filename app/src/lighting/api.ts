// Lighting types (mirroring ps-rgb, aula-f75::lighting, ps-profiles) and backend calls.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { hasBackend } from "../backend";

export type Hex = string; // "#rrggbb"

export type Direction = "right" | "left" | "down" | "up" | "out" | "in";
export type Rotation = "clockwise" | "counterclockwise";
export type BlendMode = "normal" | "add" | "multiply" | "screen" | "lighten";

export type Effect =
  | { type: "static"; color: Hex }
  | { type: "breathing"; colors: Hex[]; speed: number }
  | { type: "spectrum"; speed: number }
  | { type: "wave"; colors: Hex[]; speed: number; direction: Direction; width: number }
  | { type: "gradient"; colors: Hex[]; direction: Direction }
  | { type: "reactive"; color: Hex; duration: number }
  | { type: "ripple"; color: Hex; speed: number; width: number }
  | { type: "starlight"; colors: Hex[]; density: number; speed: number }
  | { type: "fire"; speed: number; intensity: number }
  | { type: "wheel"; colors: Hex[]; speed: number; rotation: Rotation }
  | { type: "rain"; colors: Hex[]; speed: number; density: number }
  | { type: "snake"; colors: Hex[]; speed: number; length: number }
  | { type: "paint"; colors: Record<string, Hex> }
  | ({ type: "ambient" } & AmbientParams)
  | ({ type: "keyframes" } & KeyframeParams)
  | ({ type: "audio" } & AudioParams)
  | ({ type: "script" } & ScriptEffect);

/** A community effect (PSFX script) and its setting values (mirrors ps_rgb::ScriptParams). */
export type ScriptValue = boolean | number | Hex | Hex[];
export interface ScriptEffect {
  /** The community package it came from. */
  package?: string;
  name: string;
  source: string;
  params: Record<string, ScriptValue>;
}

// ---- device diagnostics (mirrors lighting::Diagnostics) ----
export interface DiagStep { id: "detected" | "authorised" | "connected" | "synced" | "responding"; label: string; state: "ok" | "wait" | "action" | "fail"; detail: string }
export interface Diagnostics { device: string; steps: DiagStep[]; notices: string[]; confirmed: number }

// ---- Audio Meter (mirrors ps_rgb::effects::AudioParams) ----
export interface AudioParams {
  /** Colours from quiet to loud. */
  colors: Hex[];
  /** Gain 0.25..4. */
  sensitivity: number;
  /** Loudness below this (0..1) counts as silence. */
  floor: number;
  min: number;
  max: number;
}
export const defaultAudio = (): AudioParams => ({ colors: ["#ffffff"], sensitivity: 1, floor: 0.08, min: 0, max: 1 });

// ---- Keyframe brightness effect (mirrors ps_rgb::effects::Keyframes) ----
export type Interp = "linear" | "smooth" | "ease_in_out" | "step";
export type Repeat = "loop" | "ping_pong" | "once";
export type Trigger = "always" | "key_press";
export interface Keyframe { at: number; level: number }
export interface KeyframeParams {
  keys: Keyframe[];
  /** Seconds per cycle. */
  duration: number;
  /** 0.25..4. */
  speed: number;
  min: number;
  max: number;
  interp: Interp;
  repeat: Repeat;
  /** 0..1: random dimming per cycle. */
  random: number;
  trigger: Trigger;
  color: Hex;
}
export const defaultKeyframes = (): KeyframeParams => ({
  keys: [{ at: 0, level: 0 }, { at: 0.5, level: 1 }, { at: 1, level: 0 }],
  duration: 3, speed: 1, min: 0, max: 1, interp: "smooth", repeat: "loop", random: 0, trigger: "always", color: "#ffffff",
});
/** Ready-made keyframe effects. */
export const KEYFRAME_PRESETS: { id: string; label: string; params: Partial<KeyframeParams> }[] = [
  { id: "pulse", label: "Slow pulse", params: { keys: [{ at: 0, level: 0.15 }, { at: 0.5, level: 1 }, { at: 1, level: 0.15 }], duration: 4, interp: "ease_in_out", repeat: "loop", trigger: "always" } },
  { id: "heartbeat", label: "Heartbeat", params: { keys: [{ at: 0, level: 0 }, { at: 0.08, level: 1 }, { at: 0.16, level: 0.2 }, { at: 0.26, level: 1 }, { at: 0.4, level: 0 }, { at: 1, level: 0 }], duration: 1.6, interp: "linear", repeat: "loop", trigger: "always" } },
  { id: "flash", label: "Key flash", params: { keys: [{ at: 0, level: 1 }, { at: 1, level: 0 }], duration: 1.2, interp: "smooth", repeat: "once", trigger: "key_press" } },
  { id: "candle", label: "Candle flicker", params: { keys: [{ at: 0, level: 0.7 }, { at: 0.3, level: 1 }, { at: 0.55, level: 0.6 }, { at: 1, level: 0.85 }], duration: 0.9, interp: "smooth", repeat: "loop", random: 0.5, trigger: "always" } },
  { id: "steps", label: "Stair steps", params: { keys: [{ at: 0, level: 0 }, { at: 0.25, level: 0.34 }, { at: 0.5, level: 0.67 }, { at: 0.75, level: 1 }], duration: 4, interp: "step", repeat: "ping_pong", trigger: "always" } },
];

// ---- device lighting models (mirrors ps_core::LightingModel) ----
export type LightingModel = { kind: "per_key_rgb" } | { kind: "zone_rgb" } | { kind: "monochrome"; levels: number };

/** How an effect works on a single-zone white keyboard. */
export type MonoSupport = { ok: true; note?: string } | { ok: false; note: string };
export function monoSupport(t: EffectType): MonoSupport {
  switch (t) {
    case "static": return { ok: true };
    case "breathing": return { ok: true, note: "Uses the keyboard's own smooth breathing, up to the Brightness level. Speeds up to 80 % use its slow rate, the smoothest; above that, normal and fast." };
    case "reactive": return { ok: true, note: "Any key press lights the whole keyboard, then it fades by level." };
    case "keyframes": return { ok: true };
    case "ambient": return { ok: true, note: "Follows white areas of the screen." };
    case "audio": return { ok: true, note: "Louder sound, brighter backlight; silence turns it off." };
    case "script": return { ok: true, note: "Community effects show their brightness on a white backlight." };
    case "spectrum": case "wheel": case "gradient": case "fire": case "paint":
      return { ok: false, note: "Needs colours or separate keys; this keyboard has one white zone." };
    default:
      return { ok: false, note: "A moving pattern across keys; this keyboard has one zone, so it cannot be shown." };
  }
}

export const LEVEL_NAMES = ["Off", "Low", "Medium", "High"];

export type EffectType = Effect["type"];

// ---- Ambient Awareness (mirrors ps_rgb::ambient::AmbientParams) ----
export type SamplingMode = "spatial" | "dominant" | "average" | "edges" | "region";
export type DarkScene = "follow" | "hold";
export type Performance = "eco" | "balanced" | "high" | "custom";
export interface AmbientParams {
  /** GDI display id; null = the primary display. */
  display: string | null;
  mode: SamplingMode;
  /** Region mode: x0, y0, x1, y1 as fractions of the screen. */
  region: [number, number, number, number];
  /** Maximum brightness 0..1. */
  brightness: number;
  /** Chroma factor 0..3 (0 = greyscale, 1 = as sampled). */
  saturation: number;
  /** 0..1: extra colour for muted colours only. */
  vibrance: number;
  sensitivity: number;
  /** 0.5..2. */
  contrast: number;
  /** 0.4..2.5. */
  gamma: number;
  /** 0.5..2. */
  intensity: number;
  /** Perceptual lightness 0..0.4 below which a colour is off. */
  black_threshold: number;
  /** Perceptual lightness 0.5..1 from which a colour is full brightness. */
  white_threshold: number;
  highlight_protection: number;
  shadow_protection: number;
  dark_scene: DarkScene;
  /** Brightness floor 0..0.5 for lit colours. */
  min_brightness: number;
  /** Black stays off even with a minimum brightness. */
  preserve_black: boolean;
  black_bars: boolean;
  smoothing: number;
  response: number;
  /** Seconds. */
  transition: number;
  performance: Performance;
  /** Samples per second for Custom. */
  rate: number;
  /** Single-zone white keyboards only. */
  mono: MonoParams;
  /** Spatial screen mapping per display ("primary" or the display id). */
  mappings?: Record<string, ScreenMapping>;
}

// ---- Spatial screen mapping (mirrors ps_rgb::ambient::ScreenMapping) ----
export type MapMode = "full" | "fit" | "fill" | "custom";
export interface ScreenMapping {
  mode: MapMode;
  /** Custom: x0, y0, x1, y1 as fractions of the display. */
  region: [number, number, number, number];
  /** Shift of the sampled area, fractions of the display (-1..1). */
  offset: [number, number];
  /** Horizontal and vertical size relative to the mode's (0.2..3). */
  scale: [number, number];
  /** 1..4 */
  zoom: number;
  flip_x: boolean;
  flip_y: boolean;
  lock_aspect: boolean;
  /** Desk scenes: one display across the whole desk. */
  span_desk: boolean;
}
export interface MappedPoint { slot: number; x: number; y: number; rx: number; ry: number; mapped: boolean; clip?: [number, number, number, number] }
export interface ScreenSnapshot { cols: number; rows: number; aspect: number; content_rect: [number, number, number, number]; cells: Hex[] }

export const defaultMapping = (): ScreenMapping => ({
  mode: "full", region: [0, 0, 1, 1], offset: [0, 0], scale: [1, 1], zoom: 1, flip_x: false, flip_y: false, lock_aspect: false, span_desk: false,
});
export const displayKey = (p: AmbientParams) => p.display ?? "primary";
const clampN = (v: number, lo: number, hi: number, d: number) => (Number.isFinite(v) ? Math.max(lo, Math.min(hi, v)) : d);
const regionOf = (r: number[]): [number, number, number, number] => {
  const x0 = clampN(r[0], 0, 0.95, 0), y0 = clampN(r[1], 0, 0.95, 0);
  return [x0, y0, clampN(r[2], x0 + 0.05, 1, 1), clampN(r[3], y0 + 0.05, 1, 1)];
};
export function sanitizeMapping(m: ScreenMapping): ScreenMapping {
  const scale: [number, number] = [clampN(m.scale[0], 0.2, 3, 1), clampN(m.scale[1], 0.2, 3, 1)];
  if (m.lock_aspect) scale[1] = scale[0];
  return { ...m, region: regionOf(m.region), offset: [clampN(m.offset[0], -1, 1, 0), clampN(m.offset[1], -1, 1, 0)], scale, zoom: clampN(m.zoom, 1, 4, 1) };
}
/** The mapping in effect for the layer's display (as AmbientParams::mapping in the core). */
export function mappingOf(p: AmbientParams): ScreenMapping {
  const m = p.mappings?.[displayKey(p)];
  if (m) return sanitizeMapping({ ...defaultMapping(), ...m });
  if (p.mode === "region") return { ...defaultMapping(), mode: "custom", region: regionOf(p.region) };
  return defaultMapping();
}
/** The display area the lighting area covers: [cx, cy, w, h] (as ScreenMapping::source). */
export function mappingSource(m0: ScreenMapping, screen: number, board: number): [number, number, number, number] {
  const m = sanitizeMapping(m0);
  const sa = Math.max(0.05, Number.isFinite(screen) ? screen : 16 / 9), ba = Math.max(0.05, Number.isFinite(board) ? board : 1);
  let c: [number, number, number, number];
  switch (m.mode) {
    case "fit": c = ba > sa ? [0.5, 0.5, ba / sa, 1] : [0.5, 0.5, 1, sa / ba]; break;
    case "fill": c = ba > sa ? [0.5, 0.5, 1, sa / ba] : [0.5, 0.5, ba / sa, 1]; break;
    case "custom": { const r = m.region; c = [(r[0] + r[2]) / 2, (r[1] + r[3]) / 2, r[2] - r[0], r[3] - r[1]]; break; }
    default: c = [0.5, 0.5, 1, 1];
  }
  return [c[0] + m.offset[0], c[1] + m.offset[1], (c[2] * m.scale[0]) / m.zoom, (c[3] * m.scale[1]) / m.zoom];
}

export type MonoMode = "white_area" | "luminance";
export type ResponseCurve = "linear" | "ease_in" | "ease_out" | "smooth";
/** Mirrors ps_rgb::ambient::MonoParams (single-zone white keyboards). */
export interface MonoParams {
  mode: MonoMode;
  /** White detection threshold (luma 0.5..0.98). */
  white_level: number;
  tolerance: number;
  min: number;
  max: number;
  sensitivity: number;
  curve: ResponseCurve;
  gamma: number;
  /** Black screen threshold 0..0.2. */
  black_threshold: number;
  /** Response speed 0..1. */
  response: number;
  /** Brightening speed 0..1. */
  rise: number;
  /** Dimming speed 0..1. */
  fall: number;
  /** Transition smoothness 0..1. */
  smoothness: number;
  /** Dead band 0..0.15 around each hardware level boundary. */
  hysteresis: number;
}

export const defaultMono = (): MonoParams => ({
  mode: "white_area", white_level: 0.8, tolerance: 0.12, min: 0, max: 1, sensitivity: 1, curve: "linear", gamma: 1,
  black_threshold: 0.01, response: 0.6, rise: 0.7, fall: 0.5, smoothness: 0.5, hysteresis: 0.06,
});

export const defaultAmbient = (): AmbientParams => ({
  display: null, mode: "spatial", region: [0.25, 0.25, 0.75, 0.75], brightness: 1, ...defaultTone(), sensitivity: 0.6,
  dark_scene: "follow", black_bars: true, smoothing: 0.5, response: 0.6, transition: 0.35, performance: "balanced", rate: 30,
  mono: defaultMono(),
});

/** Defaults of the colour and tone controls (mirrors AmbientParams::default in ps-rgb). */
export const defaultTone = () => ({
  saturation: 1.15, vibrance: 0.2, contrast: 1, gamma: 1, intensity: 1, black_threshold: 0.12, white_threshold: 1,
  highlight_protection: 0.5, shadow_protection: 0, min_brightness: 0, preserve_black: true,
});

/** Fills fields added after a layer was saved (older profiles lack them). */
export const withAmbientDefaults = (p: Partial<AmbientParams>): AmbientParams => ({ ...defaultAmbient(), ...p, mono: { ...defaultMono(), ...(p.mono ?? {}) } });

export interface Layer {
  id: string;
  name: string;
  visible: boolean;
  opacity: number;
  blend: BlendMode;
  effect: Effect;
  mask: number[] | null;
  group?: string | null;
}

export interface Group {
  id: string;
  name: string;
  visible: boolean;
  collapsed: boolean;
}

export interface Placement { x: number; y: number; w: number; h: number; aspect: number }
export interface Scene {
  layers: Layer[];
  brightness: number;
  groups: Group[];
  /** Position on the shared desk canvas (unified Chroma Studio). */
  placement?: Placement | null;
}

export type HardwareLighting =
  | { mode: "effect"; effect: number; brightness: number; speed: number; colour: number; palette: Hex[] }
  | { mode: "per_key"; colors: Record<string, Hex> }
  | { mode: "off" }
  /** Devices without firmware effects: one software effect (Quick Effect). */
  | { mode: "quick"; effect: Effect; brightness: number };

export interface EffectInfo {
  id: number;
  label: string;
  app_name: string;
  speed: boolean;
  colour: boolean;
  brightness: boolean;
}

export interface SwitchOff {
  display_off: boolean;
  idle: boolean;
  /** 1..15 */
  idle_minutes: number;
  /** Battery rules (laptops). */
  battery?: boolean;
  battery_brightness?: number;
  battery_idle_minutes?: number;
}

export interface Power {
  lights_on: boolean;
  switch_off: SwitchOff;
}

export interface ProfileLighting {
  source: "hardware" | "studio";
  hardware: HardwareLighting | null;
  studio: Scene | null;
  lights_on: boolean;
  switch_off: SwitchOff;
}

export interface LightingProfile {
  id: string;
  name: string;
  adapter: string;
  modified: number;
  lighting: ProfileLighting;
}

/** What the device shows: the keyboard's own firmware effect, or a streamed Studio scene. */
export type Target = { kind: "native"; lighting: HardwareLighting } | { kind: "scene"; scene: Scene };

export interface FramePayload {
  device: string;
  colors: Hex[];
  approximate: boolean;
}

export type SyncState = "preview_only" | "pending" | "synced" | "streaming" | "error";

export interface OutputStatus {
  device: string;
  state: SyncState;
  message: string;
  backup: string | null;
}

export type SidePlate = "two" | "six" | "twelve";
export interface Settings {
  hardware_output: Record<string, boolean>;
  permitted?: string[];
  naga_side_plate?: SidePlate;
  caps_indicator?: CapsIndicator;
  /** Brightness limit in percent: model → connection. */
  connection_brightness?: Record<string, Record<string, number>>;
}

/** Software Caps Lock indicator on the F75's Caps Lock key, drawn while lighting is streamed. */
export interface CapsIndicator { enabled: boolean; color: Hex; brightness: number }
export const DEFAULT_CAPS: CapsIndicator = { enabled: true, color: "#ffffff", brightness: 1 };

const NO_BACKEND = "The Peripheral Studio core is not running.";

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!hasBackend()) throw new Error(NO_BACKEND);
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : String(e));
  }
}

export const api = {
  effects: () => call<EffectInfo[]>("f75_effects"),
  read: (device: string) => call<HardwareLighting>("lighting_read", { device }),
  /** The single entry point: the preview and (when sync is on) the keyboard follow `target`. */
  set: (device: string, target: Target, power: Power | null) => call<void>("lighting_set", { device, target, power }),
  ambientMapping: (device: string, params: AmbientParams, aspect: number) => call<MappedPoint[]>("ambient_mapping", { device, params, aspect }),
  ambientSnapshot: (params: AmbientParams) => call<ScreenSnapshot | null>("ambient_snapshot", { params }),
  previewEnable: (device: string, on: boolean) => (hasBackend() ? call<void>("preview_enable", { device, on }) : Promise.resolve()),
  previewScene: (device: string, scene: Scene | null) => call<void>("preview_scene", { device, scene }),
  pause: (device: string, paused: boolean) => call<void>("preview_pause", { device, paused }),
  previewKey: (device: string, slot: number) => call<void>("preview_key", { device, slot }),
  status: (device: string) => call<OutputStatus | null>("output_status", { device }),
  storePerKey: (device: string, colors: Record<string, Hex>) => call<string>("lighting_store_per_key", { device, colors }),
  settings: () => call<Settings>("settings_get"),
  setHardwareOutput: (adapter: string, on: boolean) => call<Settings>("hardware_output_set", { adapter, on }),
  setPermission: (adapter: string, on: boolean) => call<Settings>("hardware_permission_set", { adapter, on }),
  diagnostics: (device: string) => call<Diagnostics>("device_diagnostics", { device }),
  setSidePlate: (plate: SidePlate) => call<Settings>("naga_side_plate_set", { plate }),
  setConnectionBrightness: (adapter: string, connection: string, limit: number) => call<Settings>("connection_brightness_set", { adapter, connection, limit }),
  setCapsIndicator: (caps: CapsIndicator) => call<Settings>("caps_indicator_set", { caps }),
  capsLock: () => call<boolean>("caps_lock_state"),
  desks: () => call<Desk[]>("desk_list"),
  saveDesk: (desk: Desk) => call<Desk>("desk_save", { desk }),
  deleteDesk: (id: string) => call<void>("desk_delete", { id }),
  profiles: (adapter: string) => call<{ profiles: LightingProfile[]; active: string | null }>("profiles_list", { adapter }),
  saveProfile: (profile: LightingProfile) => call<LightingProfile>("profile_save", { profile }),
  deleteProfile: (adapter: string, id: string) => call<void>("profile_delete", { adapter, id }),
  duplicateProfile: (adapter: string, id: string) => call<LightingProfile>("profile_duplicate", { adapter, id }),
  renameProfile: (adapter: string, id: string, name: string) => call<LightingProfile>("profile_rename", { adapter, id, name }),
  activateProfile: (adapter: string, id: string | null) => call<void>("profile_activate", { adapter, id }),
  exportProfile: (adapter: string, id: string, path: string) => call<void>("profile_export", { adapter, id, path }),
  importProfile: (adapter: string, path: string) => call<LightingProfile>("profile_import", { adapter, path }),
};

export function onFrame(device: string, cb: (f: FramePayload) => void): () => void {
  return subscribe<FramePayload>("rgb-frame", (f) => f.device === device && cb(f));
}

export function onOutputStatus(device: string, cb: (s: OutputStatus) => void): () => void {
  return subscribe<OutputStatus>("output-status", (s) => s.device === device && cb(s));
}

function subscribe<T>(event: string, cb: (p: T) => void): () => void {
  if (!hasBackend()) return () => {};
  let un: (() => void) | undefined;
  let cancelled = false;
  listen<T>(event, (e) => cb(e.payload)).then((u) => (cancelled ? u() : (un = u)));
  return () => {
    cancelled = true;
    un?.();
  };
}

// ---- defaults ---------------------------------------------------------------------------------

export const DEFAULT_COLORS: Hex[] = ["#ff0000", "#ff8000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff"];

export function defaultEffect(type: EffectType): Effect {
  const two: Hex[] = ["#ffffff", "#ff8000"];
  switch (type) {
    case "static": return { type, color: "#ffffff" };
    case "breathing": return { type, colors: two, speed: 0.4 };
    case "spectrum": return { type, speed: 0.3 };
    case "wave": return { type, colors: [], speed: 0.4, direction: "right", width: 1 };
    case "gradient": return { type, colors: ["#ff0000", "#0000ff"], direction: "right" };
    case "reactive": return { type, color: "#ffffff", duration: 0.8 };
    case "ripple": return { type, color: "#00ffff", speed: 0.5, width: 0.12 };
    case "starlight": return { type, colors: two, density: 0.3, speed: 0.4 };
    case "fire": return { type, speed: 0.5, intensity: 1 };
    case "wheel": return { type, colors: [], speed: 0.3, rotation: "clockwise" };
    case "rain": return { type, colors: ["#3fa9ff", "#ffffff"], speed: 0.5, density: 0.7 };
    case "snake": return { type, colors: ["#00ff00", "#003300"], speed: 0.5, length: 0.25 };
    case "paint": return { type, colors: {} };
    case "ambient": return { type, ...defaultAmbient() };
    case "keyframes": return { type, ...defaultKeyframes() };
    case "audio": return { type, ...defaultAudio() };
    // Community effects are added from their package (community/effects.ts), never blank.
    case "script": return { type, name: "Community effect", source: "color = gray(0.5);", params: {} };
  }
}

/** Chroma Studio's ADD EFFECT list (Razer's names where the effect matches), plus our extras.
 *  `keys`: reacts to key presses. `animated`: changes over time (false = can be stored in the keyboard). */
export const EFFECT_TYPES: { type: EffectType; label: string; keys?: boolean; animated: boolean }[] = [
  { type: "breathing", label: "Breathing", animated: true },
  { type: "fire", label: "Fire", animated: true },
  { type: "reactive", label: "Reactive", keys: true, animated: true },
  { type: "ripple", label: "Ripple", keys: true, animated: true },
  { type: "spectrum", label: "Spectrum Cycling", animated: true },
  { type: "starlight", label: "Starlight", animated: true },
  { type: "static", label: "Static", animated: false },
  { type: "wave", label: "Wave", animated: true },
  { type: "wheel", label: "Wheel", animated: true },
  { type: "gradient", label: "Gradient", animated: false },
  { type: "rain", label: "Rain", animated: true },
  { type: "snake", label: "Snake", animated: true },
  { type: "paint", label: "Paint", animated: false },
  { type: "ambient", label: "Ambient Awareness", animated: true },
  { type: "keyframes", label: "Custom brightness", animated: true },
  { type: "audio", label: "Audio Meter", animated: true },
];

/** Effects offered by a device's lighting model. */
export function effectTypesFor(model: LightingModel | null | undefined) {
  if (model?.kind === "monochrome") return EFFECT_TYPES.filter((e) => monoSupport(e.type).ok);
  // Zone devices have no per-key painting.
  if (model?.kind === "zone_rgb") return EFFECT_TYPES.filter((e) => e.type !== "paint");
  return EFFECT_TYPES;
}

// ---- unified Chroma Studio: desk configurations ----
export interface DeskDevice {
  /** Device id. */
  device: string;
  adapter: string;
  name: string;
  /** Desk position in desk units. */
  x: number;
  y: number;
  w: number;
  h: number;
  /** Takes the shared layers. */
  shared: boolean;
  /** Layers only this device shows (on top of the shared ones). */
  layers: Layer[];
  visible: boolean;
}
export interface Desk {
  id: string;
  name: string;
  /** Desk size in desk units. */
  width: number;
  height: number;
  layers: Layer[];
  brightness: number;
  /** Shared clock and desk coordinates (true) or each device on its own (false). */
  synchronised: boolean;
  devices: DeskDevice[];
  modified?: number;
}

export const effectLabel = (t: EffectType) => (t === "script" ? "Community effect" : EFFECT_TYPES.find((e) => e.type === t)?.label ?? t);

let counter = 0;
export const newId = () => `${Date.now().toString(36)}-${(counter++).toString(36)}`;

export function newLayer(type: EffectType, name?: string): Layer {
  return {
    id: newId(),
    name: name ?? EFFECT_TYPES.find((e) => e.type === type)?.label ?? type,
    visible: true,
    opacity: 1,
    blend: "normal",
    effect: defaultEffect(type),
    mask: null,
    group: null,
  };
}

export const defaultScene = (): Scene => ({ layers: [newLayer("wave")], brightness: 1, groups: [] });

/** Scenes saved before groups existed. */
export const normScene = (s: Scene): Scene => ({ ...s, groups: s.groups ?? [], layers: s.layers.map((l) => ({ ...l, group: l.group ?? null })) });

/** A scene whose look never changes over time (it can be stored in the keyboard's per-key memory). */
export const isStaticScene = (s: Scene) =>
  s.layers.every((l) => !l.visible || l.opacity === 0 || (l.effect.type !== "script" && !EFFECT_TYPES.find((t) => t.type === l.effect.type)?.animated));
