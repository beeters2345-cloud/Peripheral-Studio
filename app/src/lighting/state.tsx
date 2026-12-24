// Per-device lighting state shared by the profile bar, the Lighting page and Chroma Studio.
//
// There is no Save button. Every change becomes the device's new target at once (the backend
// shows it in the preview and, when sync is on, on the keyboard: firmware effects are written
// after a short debounce, Studio scenes are streamed), and the active profile is saved on this
// computer shortly after the last change.
import { deviceNoun } from "../devices/DeviceCanvas";
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { hasBackend } from "../backend";
import type { DeviceInfo } from "../types";
import {
  api, defaultScene, DEFAULT_COLORS, normScene, onFrame, onOutputStatus,
  type EffectInfo, type HardwareLighting, type Hex, type LightingModel, type LightingProfile, type OutputStatus, type Power, type Scene,
  type CapsIndicator, type Settings, type SidePlate, type Target,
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

export const defaultHardware = (): HardwareLighting => ({ mode: "effect", effect: 1, brightness: 9, speed: 2, colour: 0, palette: ["#ffffff", ...DEFAULT_COLORS.slice(1)] });
/** Quick Effect of a device without firmware effects (Naga Pro, ASUS keyboard). */
export const defaultQuick = (): HardwareLighting => ({ mode: "quick", effect: { type: "static", color: "#ffffff" }, brightness: 1 });
export const defaultPower = (): Power => ({
  lights_on: true,
  switch_off: { display_off: false, idle: false, idle_minutes: 5, battery: false, battery_brightness: 50, battery_idle_minutes: 1 },
});

/** Devices whose effects are all rendered by Peripheral Studio (no firmware effects). */
export const isSoftware = (adapter: string) => adapter !== "aula-f75";

/** A Quick Effect as the scene the backend renders. */
export function quickScene(hw: HardwareLighting): Scene {
  if (hw.mode !== "quick") return { layers: [], brightness: 1, groups: [] };
  return {
    layers: [{ id: "quick", name: "Quick effect", visible: true, opacity: 1, blend: "normal", effect: hw.effect, mask: null, group: null }],
    brightness: hw.brightness, groups: [],
  };
}

/** Quick Effects = the keyboard's own effects; Advanced Effects = the Chroma Studio scene. */
export type Source = "hardware" | "studio";
export type Message = { tone: "info" | "warn" | "ok"; text: string } | null;

/** Studio scene with undo history. `base` is the state before an uncommitted continuous edit. */
interface Editor { scene: Scene; past: Scene[]; future: Scene[]; base: Scene | null }
const LIMIT = 100;
const AUTOSAVE_MS = 800;

export interface LightingState {
  device: DeviceInfo;
  adapter: string;
  backend: boolean;
  effects: EffectInfo[];
  /** All effects rendered by Peripheral Studio (Quick Effects are software effects). */
  software: boolean;
  model: LightingModel | null;
  settings: Settings | null;
  setPermission: (on: boolean) => Promise<void>;
  setSidePlate: (p: SidePlate) => Promise<void>;
  setCapsIndicator: (c: CapsIndicator) => Promise<void>;

  hw: HardwareLighting;
  setHw: (h: HardwareLighting) => void;
  scene: Scene;
  /** `commit = false` for continuous edits (slider drags, brush strokes) merged into one undo step. */
  setScene: (s: Scene, commit?: boolean) => void;
  undo: () => void;
  redo: () => void;
  canUndo: boolean;
  canRedo: boolean;
  source: Source;
  setSource: (s: Source) => void;
  power: Power;
  setPower: (p: Power) => void;

  profiles: LightingProfile[];
  activeId: string | null;
  profileName: string;
  /** Changes not yet written to the profile file. */
  pendingSave: boolean;
  selectProfile: (id: string) => void;
  newProfile: (name: string) => Promise<void>;
  renameProfile: (name: string) => Promise<void>;
  duplicateProfile: () => Promise<void>;
  deleteProfile: () => Promise<void>;
  exportProfile: () => Promise<void>;
  importProfile: () => Promise<void>;

  hardwareOutput: boolean;
  setHardwareOutput: (on: boolean) => Promise<void>;
  status: OutputStatus | null;
  canSend: { ok: boolean; reason: string };
  busy: boolean;
  readFromKeyboard: () => Promise<void>;
  storeInKeyboard: (colors: Record<string, Hex>) => Promise<void>;
  paused: boolean;
  setPaused: (p: boolean) => void;

  message: Message;
  setMessage: (m: Message) => void;
}

const Ctx = createContext<LightingState | null>(null);

export function useLighting(): LightingState {
  const v = useContext(Ctx);
  if (!v) throw new Error("useLighting outside LightingProvider");
  return v;
}

/** Undo history survives switching device tabs (the provider unmounts with its tab). */
const histories = new Map<string, { profile: string | null; ed: Editor }>();

export function LightingProvider({ device, children }: { device: DeviceInfo; children: ReactNode }) {
  const backend = hasBackend();
  const adapter = device.adapter ?? "unknown";
  const software = isSoftware(adapter);
  const model = device.lighting ?? (software ? null : { kind: "per_key_rgb" as const });
  const baseHw = software ? defaultQuick : defaultHardware;
  const [effects, setEffects] = useState<EffectInfo[]>(FALLBACK_EFFECTS);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [hw, setHwRaw] = useState<HardwareLighting>(baseHw);
  const [ed, setEd] = useState<Editor>(() => ({ scene: defaultScene(), past: [], future: [], base: null }));
  const scene = ed.scene;
  const [source, setSourceRaw] = useState<Source>("hardware");
  const [power, setPowerRaw] = useState<Power>(defaultPower);
  const [profiles, setProfiles] = useState<LightingProfile[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [hardwareOutput, setHwOut] = useState(false);
  const [status, setStatus] = useState<OutputStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [paused, setPausedRaw] = useState(false);
  const [message, setMessage] = useState<Message>(null);
  /** Set once the state reflects a profile or a user edit: only then is it sent to the device. */
  const [ready, setReady] = useState(false);
  /** Bumped by every user edit; the autosave follows it. */
  const [edits, setEdits] = useState(0);
  const [savedEdits, setSavedEdits] = useState(0);

  const fail = useCallback((e: unknown) => setMessage({ tone: "warn", text: e instanceof Error ? e.message : String(e) }), []);
  const touch = useCallback(() => { setEdits((n) => n + 1); setReady(true); }, []);

  const load = useCallback((p: LightingProfile | null) => {
    const l = p?.lighting;
    const stored = l?.hardware ?? null;
    // A device without firmware effects only keeps Quick Effects; F75 blocks never apply to it.
    setHwRaw(stored && (stored.mode === "quick") === software ? stored : baseHw());
    const kept = histories.get(device.id);
    const studio = l?.studio ? normScene(l.studio) : defaultScene();
    setEd(kept && kept.profile === (p?.id ?? null) && JSON.stringify(kept.ed.scene) === JSON.stringify(studio)
      ? kept.ed
      : { scene: studio, past: [], future: [], base: null });
    setSourceRaw(l?.source ?? "hardware");
    setPowerRaw({ lights_on: l?.lights_on ?? true, switch_off: l?.switch_off ?? defaultPower().switch_off });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [device.id, software]);

  // ---- initial load: effects, settings, profiles, status (nothing is written here) ----------
  useEffect(() => {
    if (!backend) return;
    api.effects().then(setEffects).catch(() => {});
    api.settings().then((s) => { setSettings(s); setHwOut(!!s.hardware_output[adapter]); }).catch(() => {});
    api.status(device.id).then((s) => s && setStatus(s)).catch(() => {});
    api.profiles(adapter).then(async ({ profiles, active }) => {
      setProfiles(profiles);
      const p = profiles.find((x) => x.id === active) ?? profiles[0] ?? null;
      if (p) {
        load(p);
        setActiveId(p.id);
        if (p.id !== active) await api.activateProfile(adapter, p.id);
        setReady(true);
        return;
      }
      // First run: start a "Default" profile from what the keyboard shows now (read-only), so
      // opening the app changes nothing on the keyboard.
      let lighting: HardwareLighting | null = null;
      if (!software) {
        try { lighting = await api.read(device.id); } catch { /* keyboard busy or not readable */ }
      }
      const created = await api.saveProfile({
        id: "", name: "Default", adapter, modified: 0,
        lighting: { source: "hardware", hardware: lighting ?? baseHw(), studio: defaultScene(), ...defaultPower() },
      });
      await api.activateProfile(adapter, created.id);
      setProfiles([created]);
      setActiveId(created.id);
      load(created);
      // Only a profile read from the keyboard is sent: it matches the keyboard, so nothing is written.
      // Software devices start with the default (static white) and nothing stored on the device.
      if (lighting || software) setReady(true);
    }).catch(fail);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [backend, adapter, device.id, load, fail]);

  useEffect(() => onOutputStatus(device.id, setStatus), [device.id]);

  // Keep the undo history when the tab closes.
  const edRef = useRef(ed);
  edRef.current = ed;
  const activeRef = useRef(activeId);
  activeRef.current = activeId;
  useEffect(() => () => { histories.set(device.id, { profile: activeRef.current, ed: { ...edRef.current, base: null } }); }, [device.id]);

  // ---- the device target follows every change -----------------------------------------------
  const target: Target = useMemo(
    () => (source === "studio" ? { kind: "scene", scene }
      : hw.mode === "quick" ? { kind: "scene", scene: quickScene(hw) }
      : { kind: "native", lighting: hw }),
    [source, scene, hw],
  );
  const targetJson = JSON.stringify(target);
  const powerJson = JSON.stringify(power);
  useEffect(() => {
    if (!backend || !ready) return;
    // Coalesce bursts (a slider drag) into one message per frame; the backend debounces writes.
    const t = setTimeout(() => api.set(device.id, JSON.parse(targetJson), JSON.parse(powerJson)).catch(fail), 16);
    return () => clearTimeout(t);
  }, [backend, ready, device.id, targetJson, powerJson, fail]);

  // ---- autosave -----------------------------------------------------------------------------
  const current = profiles.find((p) => p.id === activeId) ?? null;
  const lightingJson = JSON.stringify({ source, hardware: hw, studio: scene, ...power });
  const saveNow = useCallback(async () => {
    if (!backend || !current) return;
    const upTo = edits;
    try {
      const saved = await api.saveProfile({ ...current, lighting: JSON.parse(lightingJson) });
      setProfiles((ps) => ps.map((p) => (p.id === saved.id ? saved : p)));
      setSavedEdits((n) => Math.max(n, upTo));
    } catch (e) { fail(e); }
  }, [backend, current, lightingJson, edits, fail]);
  const saveRef = useRef(saveNow);
  saveRef.current = saveNow;
  useEffect(() => {
    if (edits === savedEdits) return;
    const t = setTimeout(() => saveRef.current(), AUTOSAVE_MS);
    return () => clearTimeout(t);
  }, [edits, savedEdits, lightingJson]);
  // Flush on unmount (tab closed).
  const pending = useRef(false);
  pending.current = edits !== savedEdits;
  useEffect(() => () => { if (pending.current) saveRef.current(); }, []);

  // ---- edits --------------------------------------------------------------------------------
  const setHw = useCallback((h: HardwareLighting) => { setHwRaw(h); touch(); }, [touch]);
  const setSource = useCallback((s: Source) => { setSourceRaw(s); touch(); }, [touch]);
  const setPower = useCallback((p: Power) => { setPowerRaw(p); touch(); }, [touch]);

  const setScene = useCallback((s: Scene, commit = true) => {
    setEd((e) => commit
      ? { scene: s, past: [...e.past, e.base ?? e.scene].slice(-LIMIT), future: [], base: null }
      : { scene: s, past: e.past, future: [], base: e.base ?? e.scene });
    touch();
  }, [touch]);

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
    touch();
  }, [touch]);

  const redo = useCallback(() => {
    setEd((e) => (e.future.length ? { scene: e.future[0], past: [...e.past, e.scene], future: e.future.slice(1), base: null } : e));
    touch();
  }, [touch]);

  // ---- profiles -----------------------------------------------------------------------------
  const reloadProfiles = useCallback(async (active: string | null) => {
    const { profiles } = await api.profiles(adapter);
    setProfiles(profiles);
    setActiveId(active);
    await api.activateProfile(adapter, active);
    return profiles;
  }, [adapter]);

  const selectProfile = useCallback(async (id: string) => {
    if (id === activeId) return;
    try {
      if (pending.current) await saveRef.current();
      const list = await reloadProfiles(id);
      const p = list.find((x) => x.id === id) ?? null;
      load(p);
      setSavedEdits(edits);
      setReady(true);
      if (p) setMessage({ tone: "info", text: `Switched to “${p.name}”.` });
    } catch (e) { fail(e); }
  }, [activeId, reloadProfiles, load, edits, fail]);

  // The tray and global shortcuts switch profiles too: an open page follows them.
  const follow = useRef(async () => {});
  follow.current = async () => {
    if (pending.current) await saveRef.current();
    const { profiles, active } = await api.profiles(adapter);
    const p = profiles.find((x) => x.id === active);
    if (!p || active === activeId) return;
    setProfiles(profiles);
    setActiveId(active);
    load(p);
    setSavedEdits(edits);
  };
  useEffect(() => {
    if (!backend) return;
    const un = listen<string>("profiles-changed", (e) => { if (e.payload === adapter) follow.current().catch(fail); });
    return () => { un.then((f) => f()); };
  }, [backend, adapter, fail]);

  const newProfile = useCallback(async (name: string) => {
    try {
      if (pending.current) await saveRef.current();
      const saved = await api.saveProfile({ id: "", name, adapter, modified: 0, lighting: JSON.parse(lightingJson) });
      await reloadProfiles(saved.id);
      setMessage({ tone: "ok", text: `Created “${saved.name}” from the current lighting.` });
    } catch (e) { fail(e); }
  }, [adapter, lightingJson, reloadProfiles, fail]);

  const renameProfile = useCallback(async (name: string) => {
    if (!current) return;
    try {
      await api.renameProfile(adapter, current.id, name);
      await reloadProfiles(current.id);
    } catch (e) { fail(e); }
  }, [current, adapter, reloadProfiles, fail]);

  const duplicateProfile = useCallback(async () => {
    if (!current) return;
    try {
      if (pending.current) await saveRef.current();
      const p = await api.duplicateProfile(adapter, current.id);
      await reloadProfiles(p.id);
      load(p);
    } catch (e) { fail(e); }
  }, [current, adapter, reloadProfiles, load, fail]);

  const deleteProfile = useCallback(async () => {
    if (!current) return;
    try {
      await api.deleteProfile(adapter, current.id);
      setSavedEdits(edits);
      const rest = profiles.filter((p) => p.id !== current.id);
      if (rest.length) {
        await reloadProfiles(rest[0].id);
        load(rest[0]);
      } else {
        // Always keep one profile: the current lighting stays as a new Default.
        const p = await api.saveProfile({ id: "", name: "Default", adapter, modified: 0, lighting: JSON.parse(lightingJson) });
        await reloadProfiles(p.id);
      }
      setMessage({ tone: "info", text: `Profile “${current.name}” deleted.` });
    } catch (e) { fail(e); }
  }, [current, adapter, profiles, edits, lightingJson, reloadProfiles, load, fail]);

  const exportProfile = useCallback(async () => {
    if (!current) return;
    try {
      if (pending.current) await saveRef.current();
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
      if (pending.current) await saveRef.current();
      const p = await api.importProfile(adapter, path);
      await reloadProfiles(p.id);
      load(p);
      setReady(true);
      setMessage({ tone: "ok", text: `Imported “${p.name}”.` });
    } catch (e) { fail(e); }
  }, [adapter, reloadProfiles, load, fail]);

  // ---- device -------------------------------------------------------------------------------
  const noun = deviceNoun(device);
  const canSend = useMemo(() => {
    if (!backend) return { ok: false, reason: "The Peripheral Studio core is not running." };
    if (!software && device.connection !== "wired") return { ok: false, reason: "Connect the keyboard with the cable. Lighting over the receiver or Bluetooth is not verified." };
    if (device.connection === "bluetooth") return { ok: false, reason: `Lighting over Bluetooth is not supported on this ${noun}.` };
    if (software && !(settings?.permitted ?? []).includes(adapter))
      return { ok: false, reason: `Turn on Sync with ${noun} to let Peripheral Studio control it. Until then changes show in the preview only.` };
    if (device.conflicts.length) return { ok: false, reason: `${device.conflicts.join(", ")} is running and shares the ${noun}. Close it first.` };
    if (device.identity.state !== "confirmed") return { ok: false, reason: `The ${noun}'s identity is not verified.` };
    if (!hardwareOutput) return { ok: false, reason: `Sync with ${noun} is off: changes show in the preview only.` };
    return { ok: true, reason: "" };
  }, [backend, device, hardwareOutput, software, settings, adapter, noun]);

  const setPermission = useCallback(async (on: boolean) => {
    try {
      const s = await api.setPermission(adapter, on);
      setSettings(s);
      setHwOut(!!s.hardware_output[adapter]);
    } catch (e) { fail(e); }
  }, [adapter, fail]);
  // Shown at once; saved (one settings write) once the slider or picker settles.
  const capsTimer = useRef<number | undefined>(undefined);
  const setCapsIndicator = useCallback(async (c: CapsIndicator) => {
    setSettings((s) => (s ? { ...s, caps_indicator: c } : s));
    window.clearTimeout(capsTimer.current);
    capsTimer.current = window.setTimeout(() => {
      api.setCapsIndicator(c).then(setSettings).catch(fail);
    }, 200);
  }, [fail]);
  const setSidePlate = useCallback(async (p: SidePlate) => {
    try { setSettings(await api.setSidePlate(p)); } catch (e) { fail(e); }
  }, [fail]);

  const setHardwareOutput = useCallback(async (on: boolean) => {
    try {
      const s = await api.setHardwareOutput(adapter, on);
      setSettings(s);
      setHwOut(!!s.hardware_output[adapter]);
      setReady(true);
    } catch (e) { fail(e); }
  }, [adapter, fail]);

  const readFromKeyboard = useCallback(async () => {
    setBusy(true);
    try {
      const h = await api.read(device.id);
      setHw(h);
      setSource("hardware");
      setMessage({ tone: "ok", text: "Loaded the keyboard's stored lighting into this profile." });
    } catch (e) { fail(e); } finally { setBusy(false); }
  }, [device.id, setHw, setSource, fail]);

  const storeInKeyboard = useCallback(async (colors: Record<string, Hex>) => {
    setBusy(true);
    try {
      setMessage({ tone: "ok", text: await api.storePerKey(device.id, colors) });
    } catch (e) { fail(e); } finally { setBusy(false); }
  }, [device.id, fail]);

  const setPaused = useCallback((p: boolean) => {
    setPausedRaw(p);
    if (backend) api.pause(device.id, p).catch(fail);
  }, [backend, device.id, fail]);

  // Pause belongs to the open page: leaving it lets the effect run on, so it can never stay
  // frozen with no control that says so.
  const pausedRef = useRef(false);
  pausedRef.current = paused;
  useEffect(() => () => { if (pausedRef.current && hasBackend()) api.pause(device.id, false).catch(() => {}); }, [device.id]);

  const value: LightingState = {
    device, adapter, backend, effects, software, model, settings, setPermission, setSidePlate, setCapsIndicator,
    hw, setHw, scene, setScene, undo, redo, canUndo: ed.past.length > 0 || !!ed.base, canRedo: ed.future.length > 0,
    source, setSource, power, setPower,
    profiles, activeId, profileName: current?.name ?? "Default", pendingSave: edits !== savedEdits,
    selectProfile, newProfile, renameProfile, duplicateProfile, deleteProfile, exportProfile, importProfile,
    hardwareOutput, setHardwareOutput, status, canSend, busy, readFromKeyboard, storeInKeyboard, paused, setPaused,
    message, setMessage,
  };
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

/** Preview frames for the page that calls it; `scene` shows that scene instead of the device's
 *  target (Chroma Studio while the profile uses a Quick Effect). */
export function usePreviewFrames(deviceId: string, scene?: Scene | null) {
  const [frame, setFrame] = useState<{ colors: Hex[]; approximate: boolean } | null>(null);
  const visible = useDocumentVisible();
  useEffect(() => onFrame(deviceId, (f) => setFrame({ colors: f.colors, approximate: f.approximate })), [deviceId]);
  // Preview frames only while the window can be seen: hidden to the tray or minimised, the core
  // stops sending them (the lighting itself keeps running at its own rate).
  useEffect(() => {
    if (!visible) return;
    api.previewEnable(deviceId, true).catch(() => {});
    return () => { api.previewEnable(deviceId, false).catch(() => {}); };
  }, [deviceId, visible]);
  const json = scene ? JSON.stringify(scene) : null;
  useEffect(() => {
    if (!hasBackend()) return;
    const t = setTimeout(() => api.previewScene(deviceId, json ? JSON.parse(json) : null).catch(() => {}), 16);
    return () => clearTimeout(t);
  }, [deviceId, json]);
  useEffect(() => () => { if (hasBackend()) api.previewScene(deviceId, null).catch(() => {}); }, [deviceId]);
  return frame;
}

/** Whether the window is visible (not minimised or hidden to the tray). */
export function useDocumentVisible() {
  const [v, setV] = useState(() => typeof document === "undefined" || document.visibilityState !== "hidden");
  useEffect(() => {
    const on = () => setV(document.visibilityState !== "hidden");
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);
  return v;
}
