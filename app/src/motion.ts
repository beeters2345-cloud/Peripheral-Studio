// Interface animation preference: Full, Reduced or Off. Stored on this computer only.
// It never affects lighting: the lighting engine runs in Rust at its own rate.
import { useSyncExternalStore } from "react";

export type MotionMode = "full" | "reduced" | "off";
export type MotionSetting = MotionMode | "system";
const KEY = "ps.motion";
const listeners = new Set<() => void>();
const query = typeof matchMedia === "function" ? matchMedia("(prefers-reduced-motion: reduce)") : null;

export function motionSetting(): MotionSetting {
  try {
    const v = localStorage.getItem(KEY);
    if (v === "full" || v === "reduced" || v === "off" || v === "system") return v;
  } catch { /* storage unavailable */ }
  return "system";
}

/** The mode in effect: "system" follows Windows' "Animation effects" setting. */
export function motionMode(s: MotionSetting = motionSetting()): MotionMode {
  if (s !== "system") return s;
  return query?.matches ? "reduced" : "full";
}

function apply() {
  const m = motionMode();
  if (m === "full") delete document.documentElement.dataset.motion;
  else document.documentElement.dataset.motion = m;
  listeners.forEach((f) => f());
}

export function setMotion(s: MotionSetting) {
  try { localStorage.setItem(KEY, s); } catch { /* not persisted */ }
  apply();
}

export function useMotionSetting(): MotionSetting {
  return useSyncExternalStore((f) => { listeners.add(f); return () => listeners.delete(f); }, motionSetting);
}

query?.addEventListener("change", apply);
apply();
