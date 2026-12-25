// Button assignments and on-board settings of one physical mouse (src-tauri/src/peripherals.rs).
import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Layer = "standard" | "secondary";
export type Panel = "two" | "six" | "twelve";
export type Evidence = "hardware_verified" | "protocol_verified" | "simulation_tested" | "experimental" | "unsupported";
export type MouseKey = "left" | "right" | "middle" | "back" | "forward" | "scroll_up" | "scroll_down" | "tilt_left" | "tilt_right" | "double_click";

export type Action =
  | { type: "default" } | { type: "disabled" } | { type: "secondary_layer" } | { type: "scroll_mode" }
  | { type: "mouse"; button: MouseKey }
  | { type: "key"; mods: number; usage: number }
  | { type: "media"; key: string }
  | { type: "dpi"; op: string; stage?: number; dpi?: number }
  | { type: "profile"; op: string; profile?: number }
  | { type: "system"; key: string }
  | { type: "launch"; path: string; args: string }
  | { type: "raw"; class: number; data: number[] };

export type Assignments = Partial<Record<Layer, Record<string, Action>>>;
export interface ButtonProfile { id: string; name: string; modified?: number; layers: Assignments; apps: string[] }
export interface Control { id: number; key: string; label: string; place: "top" | "wheel" | "side" | "bottom"; panel: Panel | null; factory: Action | null }
export type SettingId = "dpi_stages" | "polling" | "sleep" | "low_battery";
export interface Stages { active: number; dpi: [number, number][] }
export interface OnBoard { stages?: Stages; polling?: number; sleep?: number; low_battery?: number }
export type Wanted = OnBoard & { only?: Record<string, OnBoard> };

export interface Peripheral {
  uuid: string;
  model: string;
  controls: Control[];
  panels: boolean;
  live_only: boolean;
  note: string;
  sources: string[];
  evidence: Evidence;
  best: Evidence;
  experimental: boolean;
  blocked: string | null;
  max_dpi: number;
  rates: number[];
  profiles: ButtonProfile[];
  active: string | null;
  applied: string | null;
  is_applied: boolean;
  onboard: boolean;
  base: Assignments;
  base_read: boolean;
  panel_detected: Panel | null;
  panel_chosen: Panel | null;
  trial: { seconds: number; profile: string | null } | null;
  error: string | null;
  settings: Partial<Record<SettingId, Evidence>>;
  settings_now: OnBoard | null;
  wanted: Wanted;
  waiting: SettingId[];
  settings_error: string | null;
}

export interface Applied { report: { written: number; unchanged: number; missing: number[] } | null; cautions: { code: string; text: string }[]; trial: boolean }

export const buttons = {
  state: (device: string) => invoke<Peripheral>("peripheral_state", { device }),
  read: (device: string) => invoke<void>("peripheral_read", { device }),
  plate: (device: string) => invoke<Panel | null>("peripheral_plate", { device }),
  save: (device: string, profile: ButtonProfile) => invoke<ButtonProfile>("buttons_save", { device, profile }),
  duplicate: (device: string, id: string) => invoke<ButtonProfile>("buttons_duplicate", { device, id }),
  remove: (device: string, id: string) => invoke<void>("buttons_delete", { device, id }),
  activate: (device: string, id: string | null) => invoke<Applied>("buttons_activate", { device, id }),
  keep: (device: string) => invoke<void>("buttons_keep", { device }),
  revert: (device: string) => invoke<void>("buttons_revert", { device }),
  restore: (device: string) => invoke<void>("buttons_restore", { device }),
  panel: (device: string, panel: Panel | null) => invoke<void>("buttons_panel", { device, panel }),
  onboard: (device: string, on: boolean) => invoke<void>("buttons_onboard", { device, on }),
  experimental: (model: string, on: boolean) => invoke<void>("buttons_experimental", { model, on }),
  exportTo: (device: string, id: string, path: string) => invoke<void>("buttons_export", { device, id, path }),
  importFrom: (device: string, path: string) => invoke<[ButtonProfile, number]>("buttons_import", { device, path }),
  saveSettings: (device: string, wanted: Wanted) => invoke<void>("peripheral_settings_save", { device, wanted }),
};

/** Runs `f` now and whenever the core says something about the devices changed. */
export function useOnPeripherals(f: () => void) {
  useEffect(() => {
    f();
    let off: (() => void) | undefined, gone = false;
    listen("peripherals", f).then((u) => { if (gone) u(); else off = u; }).catch(() => {});
    return () => { gone = true; off?.(); };
  }, [f]);
}

/** The live state of one device; asks again whenever the core says something changed. */
export function usePeripheral(device: string, connection: string) {
  const [state, setState] = useState<Peripheral | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = useCallback(() => {
    buttons.state(device).then((s) => { setState(s); setError(null); }).catch((e) => setError(String(e?.message ?? e)));
    // A new connection of the same device has other possibilities.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [device, connection]);
  useOnPeripherals(load);
  return { state, error, reload: load };
}

export const EVIDENCE: Record<Evidence, { label: string; text: string }> = {
  hardware_verified: { label: "Tested on this model", text: "Tested on a real mouse of this model by this project." },
  protocol_verified: { label: "Protocol verified", text: "The commands are documented or captured on this model. This project has not tested writing them on a real mouse yet." },
  simulation_tested: { label: "Simulation tested", text: "Tested against a simulated mouse only." },
  experimental: { label: "Experimental", text: "Worked out from related models. Not confirmed on this one, so it stays off until you allow it." },
  unsupported: { label: "Not available", text: "No confirmed description of the commands is known." },
};
