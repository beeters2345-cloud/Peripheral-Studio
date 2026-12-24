// The application shell: start-up, tray and first-run preferences (shell.rs).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { hasBackend } from "./backend";

export interface ShellPrefs {
  close_to_tray: boolean;
  restore_lighting: boolean;
  start_silently: boolean;
  onboarded: boolean;
  installer_answered: boolean;
}
export interface ShellState { prefs: ShellPrefs; login: boolean | null; paused: boolean; portable: boolean }

export const shell = {
  state: () => invoke<ShellState>("shell_state"),
  setPrefs: (prefs: ShellPrefs) => invoke<ShellState>("shell_prefs_set", { prefs }),
  setLogin: (on: boolean) => invoke<boolean>("autostart_set", { on }),
  takeNav: () => invoke<string | null>("take_pending_nav"),
};

/** One global shortcut (shortcuts.rs). */
export interface Shortcut { id: string; label: string; keys: string | null; error: string | null }
export interface Shortcuts { available: boolean; actions: Shortcut[] }
export const shortcuts = {
  get: () => invoke<Shortcuts>("shortcuts_get"),
  set: (id: string, keys: string | null) => invoke<Shortcuts>("shortcuts_set", { id, keys }),
};

/** Pages the tray (or a second start) asks the window to show. */
export function onNavigate(cb: (page: string) => void): () => void {
  if (!hasBackend()) return () => {};
  let un: (() => void) | undefined;
  let live = true;
  shell.takeNav().then((p) => live && p && cb(p)).catch(() => {});
  listen<string>("navigate", (e) => { shell.takeNav().catch(() => {}); cb(e.payload); }).then((u) => (live ? (un = u) : u()));
  return () => { live = false; un?.(); };
}
