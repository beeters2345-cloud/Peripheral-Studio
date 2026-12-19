// Bridge to the update service (app/src-tauri/src/updates.rs). Outside Tauri there is no updater:
// every call resolves to null and the UI says so instead of inventing a state.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { hasBackend } from "../backend";

/** What the user receives: Stable releases only, or the newest of all (alpha, beta, stable). */
export type Channel = "stable" | "latest";
/** The release line a version is published on (shown as a badge). */
export type Track = "stable" | "beta" | "alpha";
export type InstallKind = "installer" | "appimage" | "macapp" | "deb" | "rpm" | "portable" | "development";
export type Phase = "idle" | "checking" | "up_to_date" | "available" | "downloading" | "verifying" | "ready" | "installing" | "error" | "disabled";

export interface Prefs { channel: Channel; auto_check: boolean; auto_download: boolean; install_on_quit: boolean; notify_ready: boolean; show_notes: boolean }
export interface HistoryEntry { from: string; to: string; at: number; outcome: "installed" | "failed"; detail: string }
export interface Updated { from: string; to: string; notes: string }
export interface Status {
  phase: Phase;
  version: string | null;
  notes: string | null;
  received: number;
  total: number | null;
  since: number;
  error: string | null;
  retry_at: number | null;
  message: string | null;
}
export interface Snapshot {
  current: string;
  platform: string;
  arch: string;
  kind: InstallKind;
  portable: boolean;
  release_page: string;
  status: Status;
  stored: {
    prefs: Prefs;
    last_check: number | null;
    last_success: number | null;
    latest: string | null;
    latest_notes: string | null;
    staged: { version: string; notes: string; size: number } | null;
    history: HistoryEntry[];
    paused_version: string | null;
    dismissed: string | null;
    /** A Beta user moved to Latest Release who has not yet been told that alphas are included. */
    beta_notice: boolean;
  };
}

const call = <T,>(cmd: string, args?: Record<string, unknown>) => (hasBackend() ? invoke<T>(cmd, args) : Promise.resolve(null as T));

export const updates = {
  state: () => call<Snapshot | null>("update_state"),
  check: () => call<Snapshot | null>("update_check"),
  setPrefs: (prefs: Prefs) => call<Snapshot | null>("update_set_prefs", { prefs }),
  restart: () => call<void>("update_restart"),
  later: () => call<void>("update_later"),
  /** The latest Stable version when it is older than this pre-release build, else null. */
  stableOffer: () => call<string | null>("update_stable_offer"),
  /** Installs that older Stable version (after the user chose Stable and confirmed). */
  installStable: () => call<void>("update_install_stable"),
  /** The migrated Beta user's answer: keep Latest Release, or go back to Stable. */
  betaNotice: (stable: boolean) => call<Snapshot | null>("update_beta_notice", { stable }),
  startupOk: () => call<Updated | null>("update_startup_ok"),
  ack: () => call<void>("update_ack"),
  changelog: () => call<string | null>("changelog_text"),
  open: (url: string) => call<void>("open_project_page", { url }),
};

/** The live updater status, kept current from `update-status` events. */
export function useUpdateStatus(): [Snapshot | null, (s: Snapshot | null) => void] {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  useEffect(() => {
    if (!hasBackend()) return;
    let live = true;
    let un: (() => void) | undefined;
    updates.state().then((s) => live && setSnap(s));
    // A window that was hidden (its page asleep) catches up when it is shown again.
    const onShow = () => document.visibilityState === "visible" && updates.state().then((s) => live && s && setSnap(s));
    document.addEventListener("visibilitychange", onShow);
    listen<Status>("update-status", (e) => {
      if (!live) return;
      setSnap((prev) => (prev ? { ...prev, status: e.payload } : prev));
      // Stored fields (latest, staged, history) change with the phase: refresh them on transitions.
      if (["ready", "up_to_date", "error", "available", "idle"].includes(e.payload.phase)) updates.state().then((s) => live && s && setSnap(s));
    }).then((u) => (live ? (un = u) : u()));
    return () => { live = false; un?.(); document.removeEventListener("visibilitychange", onShow); };
  }, []);
  return [snap, setSnap];
}

// ---- formatting ------------------------------------------------------------------------------

export const mb = (b: number) => `${(b / 1e6).toFixed(b >= 1e8 ? 0 : 1)} MB`;

export function clock(ms: number) {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), r = s % 60;
  const two = (n: number) => String(n).padStart(2, "0");
  return h ? `${h}:${two(m)}:${two(r)}` : `${two(m)}:${two(r)}`;
}

/** Transfer figures from real byte counts. Speed and time left only once they mean something. */
export function transfer(s: Status, now: number) {
  const elapsed = Math.max(0, now - s.since);
  const pct = s.total ? Math.min(100, Math.floor((s.received / s.total) * 100)) : null;
  const speed = elapsed > 1500 && s.received > 0 ? s.received / (elapsed / 1000) : null;
  const left = speed && s.total && elapsed > 3000 ? (s.total - s.received) / speed : null;
  return { elapsed, pct, speed, left };
}

export function ago(unix: number | null, now = Date.now()) {
  if (!unix) return "Never";
  const d = Math.max(0, Math.round(now / 1000 - unix));
  if (d < 60) return "Just now";
  if (d < 3600) return `${Math.round(d / 60)} min ago`;
  if (d < 86400) return `${Math.round(d / 3600)} h ago`;
  return new Date(unix * 1000).toLocaleDateString();
}

export const KIND_LABEL: Record<InstallKind, string> = {
  installer: "Installed (Windows installer)",
  appimage: "AppImage",
  deb: "DEB package",
  rpm: "RPM package",
  macapp: "macOS app",
  portable: "Portable",
  development: "Development build",
};
