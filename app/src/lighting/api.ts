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
  | { type: "paint"; colors: Record<string, Hex> };

export type EffectType = Effect["type"];

export interface Layer {
  id: string;
  name: string;
  visible: boolean;
  opacity: number;
  blend: BlendMode;
  effect: Effect;
  mask: number[] | null;
}

export interface Scene {
  layers: Layer[];
  brightness: number;
}

export type HardwareLighting =
  | { mode: "effect"; effect: number; brightness: number; speed: number; colour: number; palette: Hex[] }
  | { mode: "per_key"; colors: Record<string, Hex> }
  | { mode: "off" };

export interface EffectInfo {
  id: number;
  label: string;
  app_name: string;
  speed: boolean;
  colour: boolean;
  brightness: boolean;
}

export interface ProfileLighting {
  source: "hardware" | "studio";
  hardware: HardwareLighting | null;
  studio: Scene | null;
}

export interface LightingProfile {
  id: string;
  name: string;
  adapter: string;
  modified: number;
  lighting: ProfileLighting;
}

export type Source = { kind: "studio"; scene: Scene } | { kind: "hardware"; lighting: HardwareLighting };

export interface FramePayload {
  device: string;
  colors: Hex[];
  approximate: boolean;
  live: boolean;
}

export interface LiveStatus {
  device: string;
  on: boolean;
  message: string;
}

export interface Settings {
  hardware_output: Record<string, boolean>;
}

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
  apply: (device: string, lighting: HardwareLighting) => call<string>("lighting_apply", { device, lighting }),
  preview: (device: string, source: Source) => call<void>("preview_set", { device, source }),
  liveScene: (device: string, scene: Scene) => call<void>("live_scene", { device, scene }),
  previewStop: (device: string) => (hasBackend() ? call<void>("preview_stop", { device }) : Promise.resolve()),
  previewKey: (device: string, slot: number) => call<void>("preview_key", { device, slot }),
  live: (device: string, on: boolean) => call<void>("live_set", { device, on }),
  settings: () => call<Settings>("settings_get"),
  setHardwareOutput: (adapter: string, on: boolean) => call<Settings>("hardware_output_set", { adapter, on }),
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

export function onLiveStatus(device: string, cb: (s: LiveStatus) => void): () => void {
  return subscribe<LiveStatus>("live-status", (s) => s.device === device && cb(s));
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
  }
}

export const EFFECT_TYPES: { type: EffectType; label: string; keys?: boolean }[] = [
  { type: "static", label: "Static" },
  { type: "breathing", label: "Breathing" },
  { type: "spectrum", label: "Spectrum cycling" },
  { type: "wave", label: "Wave" },
  { type: "gradient", label: "Gradient" },
  { type: "reactive", label: "Reactive", keys: true },
  { type: "ripple", label: "Ripple", keys: true },
  { type: "starlight", label: "Starlight" },
  { type: "fire", label: "Fire" },
  { type: "wheel", label: "Wheel" },
  { type: "rain", label: "Rain" },
  { type: "snake", label: "Snake" },
  { type: "paint", label: "Paint (per key)" },
];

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
  };
}

export const defaultScene = (): Scene => ({ layers: [newLayer("wave", "Base wave")], brightness: 1 });
