// Per-device lighting state shared by the profile bar, the Lighting page and the Studio page.
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { hasBackend } from "../backend";
import type { DeviceInfo } from "../types";
import {
  api, defaultScene, DEFAULT_COLORS, onFrame, onLiveStatus,
  type EffectInfo, type HardwareLighting, type Hex, type LightingProfile, type Scene,
} from "./api";

/** Mirror of aula_f75::protocol::EFFECTS, used until the backend answers (and in browser dev mode). */
const FALLBACK_EFFECTS: EffectInfo[] = [
  [1, "Static", "Fixed_on", false, true], [2, "Breathing", "Respire", true, true], [3, "Spectrum cycling", "Rainbow", true, false],
  [4, "Flash away", "Flash_away", true, true], [5, "Raindrops", "Raindrops", true, true], [7, "Ripples", "Ripples_shining", true, true],
  [8, "Starlight", "Stars_twinkle", true, true], [10, "Retro snake", "Retro_snake", true, true], [11, "Neon stream", "Neon_stream", true, true],
  [12, "Reactive", "Reaction", true, true], [13, "Wave", "Sine_wave", true, true], [15, "Rotating windmill", "Rotating windmill", true, false],
  [16, "Colourful waterfall", "Colorful waterfall", true, false], [17, "Blossoming", "Blossoming", true, false],
].map(([id, label, app_name, speed, colour]) => ({ id, label, app_name, speed, colour, brightness: true }) as EffectInfo)
  .concat([
    { id: 21, label: "Per-key colours", app_name: "Self-define", speed: false, colour: false, brightness: false },
    { id: 0, label: "Off", app_name: "OFF", speed: false, colour: false, brightness: false },
  ]);

export const defaultHardware = (): HardwareLighting => ({ mode: "effect", effect: 11, brightness: 9, speed: 2, colour: 7, palette: [...DEFAULT_COLORS] });

export type Source = "hardware" | "studio";
export type Message = { tone: "info" | "warn" | "ok"; text: string } | null;

/** Studio scene with undo history. `base` is the state before an uncommitted continuous edit. */
interface Editor { scene: Scene; past: Scene[]; future: Scene[]; base: Scene | null }
const LIMIT = 100;

export interface LightingState {
  device: DeviceInfo;
  adapter: string;
  backend: boolean;
  effects: EffectInfo[];

  hw: HardwareLighting;
  setHw: (h: HardwareLighting) => void;
  scene: Scene;
  /** `commit = false` for continuous edits (slider drags) that should merge into one undo step. */
  setScene: (s: Scene, commit?: boolean) => void;
  undo: () => void;
  redo: () => void;
  canUndo: boolean;
  canRedo: boolean;
  source: Source;
  setSource: (s: Source) => void;

  profiles: LightingProfile[];
  activeId: string | null;
  profileName: string;
  dirty: boolean;
  selectProfile: (id: string | null) => void;
  saveProfile: (asNewName?: string) => Promise<void>;
  renameProfile: (name: string) => Promise<void>;
  duplicateProfile: () => Promise<void>;
  deleteProfile: () => Promise<void>;
  exportProfile: () => Promise<void>;
  importProfile: () => Promise<void>;

  hardwareOutput: boolean;
  setHardwareOutput: (on: boolean) => Promise<void>;
  canSend: { ok: boolean; reason: string };
  busy: boolean;
  readFromKeyboard: () => Promise<void>;
  applyToKeyboard: () => Promise<void>;
  live: boolean;
  setLive: (on: boolean) => Promise<void>;

  message: Message;
  setMessage: (m: Message) => void;
}

const Ctx = createContext<LightingState | null>(null);

/** Drafts survive switching tabs (the provider unmounts with its tab). */
interface Draft { hw: HardwareLighting; ed: Editor; source: Source; activeId: string | null; dirty: boolean; live: boolean }
const drafts = new Map<string, Draft>();

export function useLighting(): LightingState {
  const v = useContext(Ctx);
  if (!v) throw new Error("useLighting outside LightingProvider");
  return v;
}

export function LightingProvider({ device, children }: { device: DeviceInfo; children: ReactNode }) {
  const backend = hasBackend();
  const adapter = device.adapter ?? "unknown";
  const draft = drafts.get(device.id);
  const [effects, setEffects] = useState<EffectInfo[]>(FALLBACK_EFFECTS);
  const [hw, setHwRaw] = useState<HardwareLighting>(() => draft?.hw ?? defaultHardware());
  const [ed, setEd] = useState<Editor>(() => draft?.ed ?? { scene: defaultScene(), past: [], future: [], base: null });
  const scene = ed.scene;
  const [source, setSourceRaw] = useState<Source>(draft?.source ?? "hardware");
  const [profiles, setProfiles] = useState<LightingProfile[]>([]);
  const [activeId, setActiveId] = useState<string | null>(draft?.activeId ?? null);
  const [dirty, setDirty] = useState(draft?.dirty ?? false);
  const [hardwareOutput, setHwOut] = useState(false);
  const [busy, setBusy] = useState(false);
  const [live, setLiveRaw] = useState(draft?.live ?? false);
  const [message, setMessage] = useState<Message>(null);

  const fail = useCallback((e: unknown) => setMessage({ tone: "warn", text: e instanceof Error ? e.message : String(e) }), []);

  const load = useCallback((p: LightingProfile | null) => {
    setHwRaw(p?.lighting.hardware ?? defaultHardware());
    setEd({ scene: p?.lighting.studio ?? defaultScene(), past: [], future: [], base: null });
    setSourceRaw(p?.lighting.source ?? "hardware");
    setDirty(false);
  }, []);

  // Initial load: effects, settings, profiles (all local; nothing is read from the keyboard here).
  useEffect(() => {
    if (!backend) return;
    api.effects().then(setEffects).catch(() => {});
    api.settings().then((s) => setHwOut(!!s.hardware_output[adapter])).catch(() => {});
    const restored = drafts.has(device.id);
    api.profiles(adapter).then(({ profiles, active }) => {
      setProfiles(profiles);
      if (restored) return;
      setActiveId(active);
      load(profiles.find((p) => p.id === active) ?? null);
    }).catch(fail);
  }, [backend, adapter, device.id, load, fail]);

  const snapshot = useRef<Draft | null>(null);
  snapshot.current = { hw, ed: { ...ed, base: null, past: ed.base ? [...ed.past, ed.base] : ed.past }, source, activeId, dirty, live };
  useEffect(() => () => { if (snapshot.current) drafts.set(device.id, snapshot.current); }, [device.id]);

  useEffect(() => onLiveStatus(device.id, (s) => {
    setLiveRaw(s.on);
    setMessage({ tone: s.on ? "ok" : "info", text: s.message });
  }), [device.id]);

  // Keep the live output's scene current wherever it is edited from.
  useEffect(() => {
    if (live) api.liveScene(device.id, scene).catch(() => {});
  }, [live, scene, device.id]);

  const setHw = useCallback((h: HardwareLighting) => { setHwRaw(h); setDirty(true); }, []);
  const setSource = useCallback((s: Source) => { setSourceRaw(s); setDirty(true); }, []);

  const setScene = useCallback((s: Scene, commit = true) => {
    setEd((e) => commit
      ? { scene: s, past: [...e.past, e.base ?? e.scene].slice(-LIMIT), future: [], base: null }
      : { scene: s, past: e.past, future: [], base: e.base ?? e.scene });
    setDirty(true);
  }, []);

  // A continuous edit with no closing commit becomes one undo step after a short pause.
  useEffect(() => {
    if (!ed.base) return;
    const t = setTimeout(() => setEd((e) => (e.base ? { ...e, past: [...e.past, e.base].slice(-LIMIT), base: null } : e)), 500);
    return () => clearTimeout(t);
  }, [ed.base, ed.scene]);

  const undo = useCallback(() => {
    setEd((e) => {
      const past = e.base ? [...e.past, e.base] : e.past;
      if (!past.length) return e;
      return { scene: past[past.length - 1], past: past.slice(0, -1), future: [e.scene, ...e.future], base: null };
    });
    setDirty(true);
  }, []);

  const redo = useCallback(() => {
    setEd((e) => (e.future.length ? { scene: e.future[0], past: [...e.past, e.scene], future: e.future.slice(1), base: null } : e));
    setDirty(true);
  }, []);

  const current = profiles.find((p) => p.id === activeId) ?? null;

  const reloadProfiles = useCallback(async (active: string | null) => {
    const { profiles } = await api.profiles(adapter);
    setProfiles(profiles);
    setActiveId(active);
    await api.activateProfile(adapter, active);
  }, [adapter]);

  const lightingOf = useCallback(() => ({ source, hardware: hw, studio: scene }), [source, hw, scene]);

  const selectProfile = useCallback((id: string | null) => {
    const p = profiles.find((x) => x.id === id) ?? null;
    load(p);
    setActiveId(p?.id ?? null);
    if (backend) api.activateProfile(adapter, p?.id ?? null).catch(fail);
    setMessage(p ? { tone: "info", text: `Loaded “${p.name}”. Use Save to keyboard or Live output to send it to the device.` } : null);
  }, [profiles, load, backend, adapter, fail]);

  const saveProfile = useCallback(async (asNewName?: string) => {
    try {
      const saved = await api.saveProfile({
        id: asNewName !== undefined || !current ? "" : current.id,
        name: asNewName ?? current?.name ?? "New profile",
        adapter,
        modified: 0,
        lighting: lightingOf(),
      });
      await reloadProfiles(saved.id);
      setDirty(false);
      setMessage({ tone: "ok", text: `Profile “${saved.name}” saved on this computer.` });
    } catch (e) { fail(e); }
  }, [current, adapter, lightingOf, reloadProfiles, fail]);

  const renameProfile = useCallback(async (name: string) => {
    if (!current) return saveProfile(name);
    try {
      await api.renameProfile(adapter, current.id, name);
      await reloadProfiles(current.id);
    } catch (e) { fail(e); }
  }, [current, adapter, reloadProfiles, saveProfile, fail]);

  const duplicateProfile = useCallback(async () => {
    if (!current) return;
    try {
      const p = await api.duplicateProfile(adapter, current.id);
      await reloadProfiles(p.id);
      load(p);
    } catch (e) { fail(e); }
  }, [current, adapter, reloadProfiles, load, fail]);

  const deleteProfile = useCallback(async () => {
    if (!current) return;
    try {
      await api.deleteProfile(adapter, current.id);
      await reloadProfiles(null);
      load(null);
      setMessage({ tone: "info", text: `Profile “${current.name}” deleted.` });
    } catch (e) { fail(e); }
  }, [current, adapter, reloadProfiles, load, fail]);

  const exportProfile = useCallback(async () => {
    if (!current) return;
    try {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const path = await save({ defaultPath: `${current.name}.psprofile.json`, filters: [{ name: "Peripheral Studio profile", extensions: ["json"] }] });
      if (!path) return;
      await api.exportProfile(adapter, current.id, path);
      setMessage({ tone: "ok", text: `Exported to ${path}` });
    } catch (e) { fail(e); }
  }, [current, adapter, fail]);

  const importProfile = useCallback(async () => {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const path = await open({ multiple: false, filters: [{ name: "Peripheral Studio profile", extensions: ["json"] }] });
      if (!path || Array.isArray(path)) return;
      const p = await api.importProfile(adapter, path);
      await reloadProfiles(p.id);
      load(p);
      setMessage({ tone: "ok", text: `Imported “${p.name}”.` });
    } catch (e) { fail(e); }
  }, [adapter, reloadProfiles, load, fail]);

  const canSend = useMemo(() => {
    if (!backend) return { ok: false, reason: "The Peripheral Studio core is not running." };
    if (device.connection !== "wired") return { ok: false, reason: "Connect the keyboard with the cable. Lighting over the receiver or Bluetooth is not verified." };
    if (device.conflicts.length) return { ok: false, reason: `${device.conflicts.join(", ")} is running and shares the keyboard. Close it first.` };
    if (device.identity.state !== "confirmed") return { ok: false, reason: "The keyboard's identity is not verified." };
    if (!hardwareOutput) return { ok: false, reason: "Hardware output is off." };
    return { ok: true, reason: "" };
  }, [backend, device, hardwareOutput]);

  const setHardwareOutput = useCallback(async (on: boolean) => {
    try {
      const s = await api.setHardwareOutput(adapter, on);
      setHwOut(!!s.hardware_output[adapter]);
      if (!on && live) await api.live(device.id, false);
    } catch (e) { fail(e); }
  }, [adapter, live, device.id, fail]);

  const readFromKeyboard = useCallback(async () => {
    setBusy(true);
    try {
      const h = await api.read(device.id);
      setHw(h);
      setMessage({ tone: "ok", text: "Read the keyboard's current lighting. Nothing was changed on the keyboard." });
    } catch (e) { fail(e); } finally { setBusy(false); }
  }, [device.id, setHw, fail]);

  const applyToKeyboard = useCallback(async () => {
    setBusy(true);
    try {
      setMessage({ tone: "ok", text: await api.apply(device.id, hw) });
    } catch (e) { fail(e); } finally { setBusy(false); }
  }, [device.id, hw, fail]);

  const setLive = useCallback(async (on: boolean) => {
    try {
      if (on) await api.liveScene(device.id, scene);
      await api.live(device.id, on);
      if (on) setMessage({ tone: "info", text: "Starting live output…" });
    } catch (e) { fail(e); }
  }, [device.id, scene, fail]);

  const value: LightingState = {
    device, adapter, backend, effects,
    hw, setHw, scene, setScene, undo, redo, canUndo: ed.past.length > 0 || !!ed.base, canRedo: ed.future.length > 0, source, setSource,
    profiles, activeId, profileName: current?.name ?? "Unsaved profile", dirty,
    selectProfile, saveProfile, renameProfile, duplicateProfile, deleteProfile, exportProfile, importProfile,
    hardwareOutput, setHardwareOutput, canSend, busy, readFromKeyboard, applyToKeyboard, live, setLive,
    message, setMessage,
  };
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

/** Subscribes the preview to rendered frames while the calling page is shown. */
export function usePreviewFrames(deviceId: string, src: { kind: "studio"; scene: Scene } | { kind: "hardware"; lighting: HardwareLighting }) {
  const [frame, setFrame] = useState<{ colors: Hex[]; approximate: boolean; live: boolean } | null>(null);
  const json = JSON.stringify(src);
  useEffect(() => onFrame(deviceId, (f) => setFrame({ colors: f.colors, approximate: f.approximate, live: f.live })), [deviceId]);
  useEffect(() => {
    if (!hasBackend()) return;
    const t = setTimeout(() => api.preview(deviceId, JSON.parse(json)).catch(() => {}), 30);
    return () => clearTimeout(t);
  }, [deviceId, json]);
  useEffect(() => () => { api.previewStop(deviceId).catch(() => {}); }, [deviceId]);
  return frame;
}
