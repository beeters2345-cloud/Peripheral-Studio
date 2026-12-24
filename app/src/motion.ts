// Interface motion: one place for the settings, the timings and the script-driven animations.
// It never affects lighting: effects, Ambient Awareness and Chroma Studio run in the Rust core at
// their own rate, and the previews on screen show what the core sends.
//
// Settings › Appearance stores { enabled, intensity, followSystem } on this computer. The level in
// effect is written to <html data-motion>, where styles/motion.css reads it:
//   off       nothing moves or fades
//   minimal   colour and opacity feedback only (also used when Windows asks for reduced motion)
//   standard  the default
//   enhanced  standard with longer travel and a stagger on more lists
import { useSyncExternalStore } from "react";

export type MotionLevel = "off" | "minimal" | "standard" | "enhanced";
export type MotionIntensity = Exclude<MotionLevel, "off">;
export interface MotionSettings { enabled: boolean; intensity: MotionIntensity; followSystem: boolean }

const KEY = "ps.motion";
const DEFAULTS: MotionSettings = { enabled: true, intensity: "standard", followSystem: true };
const listeners = new Set<() => void>();
const query = typeof matchMedia === "function" ? matchMedia("(prefers-reduced-motion: reduce)") : null;

/** What is stored, including the single word earlier versions stored. */
export function parseMotion(v: string | null): MotionSettings {
  if (v === "off") return { ...DEFAULTS, enabled: false };
  if (v === "full") return { ...DEFAULTS, followSystem: false };
  if (v === "reduced") return { ...DEFAULTS, intensity: "minimal" };
  try {
    const s = JSON.parse(v ?? "null") as Partial<MotionSettings> | null;
    if (!s || typeof s !== "object") return DEFAULTS;
    return {
      enabled: typeof s.enabled === "boolean" ? s.enabled : DEFAULTS.enabled,
      intensity: s.intensity === "minimal" || s.intensity === "enhanced" ? s.intensity : "standard",
      followSystem: typeof s.followSystem === "boolean" ? s.followSystem : DEFAULTS.followSystem,
    };
  } catch { return DEFAULTS; }
}

export function levelOf(s: MotionSettings, systemReduced: boolean): MotionLevel {
  if (!s.enabled) return "off";
  return s.followSystem && systemReduced ? "minimal" : s.intensity;
}

let settings = DEFAULTS;
try { settings = parseMotion(localStorage.getItem(KEY)); } catch { /* storage unavailable */ }

export const systemReduced = () => !!query?.matches;
export const motionLevel = (): MotionLevel => levelOf(settings, systemReduced());

function apply() {
  const l = motionLevel();
  document.documentElement.dataset.motion = l;
  // Switched off while something moves: it lands at once.
  if (l === "off") for (const a of document.getAnimations?.() ?? []) { try { a.finish(); } catch { /* endless: the style sheet stops it */ } }
  listeners.forEach((f) => f());
}

export function setMotion(patch: Partial<MotionSettings>) {
  settings = { ...settings, ...patch };
  try { localStorage.setItem(KEY, JSON.stringify(settings)); } catch { /* not persisted */ }
  apply();
}

export function useMotionSettings(): MotionSettings {
  return useSyncExternalStore((f) => { listeners.add(f); return () => listeners.delete(f); }, () => settings);
}

// ---- script-driven animations --------------------------------------------------------------

export const EASE_OUT = "cubic-bezier(0.22, 1, 0.36, 1)";
export const EASE_IN = "cubic-bezier(0.4, 0, 1, 1)";
const MS = { exit: 140, panel: 240, reorder: 220 };
const running = new WeakMap<Element, Map<string, Animation>>();

/** Whether things may travel (minimal only fades; nothing runs in a window nobody sees). */
export const moves = () => (motionLevel() === "standard" || motionLevel() === "enhanced") && document.visibilityState === "visible";

/** Runs an animation, replacing the one with the same name on this element. Null when motion is off. */
export function play(el: Element, name: string, frames: Keyframe[], kind: keyof typeof MS, easing = EASE_OUT): Animation | null {
  const mine = running.get(el) ?? new Map<string, Animation>();
  running.set(el, mine);
  mine.get(name)?.cancel();
  mine.delete(name);
  if (motionLevel() === "off" || document.visibilityState !== "visible") return null;
  const a = el.animate(frames, { duration: motionLevel() === "minimal" ? Math.min(MS[kind], 100) : MS[kind], easing });
  mine.set(name, a);
  a.onfinish = () => { if (mine.get(name) === a) mine.delete(name); };
  return a;
}

// ---- things that leave ---------------------------------------------------------------------
// React removes a closed dialog or menu at once, and so it should: focus and input are free
// immediately. The removed element itself, which nobody uses any more, is put back above the page
// for a moment, without input or focus, and fades from the opacity it had reached.

const LEAVES = ".modal-back, .popover, .upd-toast";
const shownAt = new WeakMap<Element, number>();
let layer: HTMLElement | null = null;

function leave(el: HTMLElement) {
  if (motionLevel() === "off" || document.visibilityState !== "visible") return;
  if (!layer) {
    layer = document.createElement("div");
    layer.className = "leaving";
    layer.inert = true;
    layer.setAttribute("aria-hidden", "true");
    document.body.append(layer);
  }
  // Opening and closing quickly never piles up copies.
  layer.replaceChildren(el);
  const from = Math.min(1, (performance.now() - (shownAt.get(el) ?? 0)) / 160);
  const travel = moves() && !el.matches(".modal-back") ? "translateY(-3px) scale(0.99)" : "none";
  const done = () => { if (el.parentElement === layer) el.remove(); };
  const a = play(el, "leave", [{ opacity: from, transform: "none" }, { opacity: 0, transform: travel }], "exit", EASE_IN);
  if (!a) return done();
  a.addEventListener("finish", done);
  a.addEventListener("cancel", done);
}

function watchLeaving() {
  new MutationObserver((records) => {
    for (const r of records) {
      if (r.target === layer) continue;
      r.addedNodes.forEach((n) => { if (n instanceof HTMLElement && n.matches(LEAVES)) shownAt.set(n, performance.now()); });
      r.removedNodes.forEach((n) => { if (n instanceof HTMLElement && n.matches(LEAVES) && !n.isConnected) leave(n); });
    }
  }).observe(document.body, { childList: true, subtree: true });
}

query?.addEventListener("change", apply);
if (typeof document !== "undefined") {
  apply();
  if (document.body) watchLeaving();
}
