// The installer's backend calls. In a plain browser (development previews only) a scripted
// stand-in answers instead; it is never part of a built installer.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type MethodId = "standard";
export type Action = "install" | "update" | "repair" | "modify" | "reinstall" | "uninstall";

export interface SysInfo {
  os: "windows" | "linux" | "macos";
  os_label: string;
  arch: string;
  arch_label: string;
  beta: boolean;
  supported: boolean;
  reason: string | null;
  note: string | null;
  data_dir: string;
}
export interface Method {
  id: MethodId;
  label: string;
  description: string;
  recommended: boolean;
  available: boolean;
  reason: string | null;
  default_dir: string | null;
  choose_dir: boolean;
  installed_size: number;
  needs_admin: boolean;
  groups: string[];
}
export interface Prefs {
  desktop_shortcut: boolean;
  menu_shortcut: boolean;
  launch_at_login: boolean;
  start_silently: boolean;
  close_to_tray: boolean;
  restore_lighting: boolean;
  auto_check: boolean;
  auto_download: boolean;
  notify_ready: boolean;
  show_notes: boolean;
  prereleases: boolean;
}
export interface Existing {
  version: string;
  location: string;
  method: MethodId;
  has_settings: boolean;
  data_dir: string;
  desktop_shortcut: boolean;
  menu_shortcut: boolean;
}
export interface Env {
  version: string;
  payload_error: string | null;
  system: SysInfo;
  methods: Method[];
  existing: Existing | null;
  actions: Action[];
  defaults: Prefs;
  /** "install", "uninstall" (the uninstaller) or "update" (started by the app's updater). */
  mode: "install" | "uninstall" | "update";
}
export interface Outcome { ok: boolean; message: string; version: string; location: string | null; launch: string | null }
export interface Snapshot {
  stages: string[];
  stage: number;
  op: string;
  done: number | null;
  total: number | null;
  unit: string | null;
  started: number;
  stage_started: number;
  cancellable: boolean;
  cancelled: boolean;
  log_len: number;
  outcome: Outcome | null;
}
export interface Request { action: Action; method: MethodId; dir: string | null; prefs: Prefs; remove_data: boolean }

const real = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const api = {
  environment: (): Promise<Env> => (real ? invoke("environment") : preview.environment()),
  freeSpace: (path: string): Promise<number | null> => (real ? invoke("free_space", { path }) : Promise.resolve(48e9)),
  start: (req: Request): Promise<void> => (real ? invoke("start", { req }) : preview.start(req)),
  updateRequest: (): Promise<Request> => (real ? invoke("update_request_now") : Promise.resolve({ action: "update", method: "standard", dir: "C:\\Users\\you\\AppData\\Local\\Peripheral Studio", prefs: preview.prefs, remove_data: false })),
  progress: (): Promise<Snapshot | null> => (real ? invoke("progress") : Promise.resolve(preview.snap)),
  log: (): Promise<string> => (real ? invoke("log_text") : Promise.resolve(preview.log.join("\n"))),
  cancel: (): Promise<boolean> => (real ? invoke("cancel") : Promise.resolve(false)),
  launch: (target: string, background: boolean): Promise<void> => (real ? invoke("launch", { target, background }) : Promise.resolve()),
  close: (): Promise<void> => (real ? invoke("close") : Promise.resolve()),
  onProgress(cb: (s: Snapshot) => void): () => void {
    if (!real) {
      preview.listeners.push(cb);
      return () => { preview.listeners = preview.listeners.filter((l) => l !== cb); };
    }
    let off: (() => void) | undefined;
    let gone = false;
    listen<Snapshot>("install-progress", (e) => cb(e.payload)).then((f) => (gone ? f() : (off = f)));
    return () => { gone = true; off?.(); };
  },
  async browse(start: string): Promise<string | null> {
    if (!real) return null;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const r = await open({ directory: true, multiple: false, defaultPath: start });
    return typeof r === "string" ? r : null;
  },
  minimize: () => real && import("@tauri-apps/api/window").then((w) => w.getCurrentWindow().minimize()),
  show: () => real && import("@tauri-apps/api/window").then((w) => w.getCurrentWindow().show()),
};

// ---- Development preview (vite dev server in a browser) -------------------------------------
// Query flags: ?existing, ?uninstall, ?update, ?fail. Clearly not a real installation.
const q = new URLSearchParams(typeof location !== "undefined" ? location.search : "");
const preview = {
  snap: null as Snapshot | null,
  log: [] as string[],
  listeners: [] as ((s: Snapshot) => void)[],
  prefs: { desktop_shortcut: true, menu_shortcut: true, launch_at_login: true, start_silently: true, close_to_tray: true, restore_lighting: true, auto_check: true, auto_download: true, notify_ready: true, show_notes: true, prereleases: false } as Prefs,
  async environment(): Promise<Env> {
    if (!import.meta.env.DEV) throw new Error("Not running inside the installer.");
    const dir = "C:\\Users\\you\\AppData\\Local\\Peripheral Studio";
    const installed = q.has("existing") || q.has("uninstall") || q.has("update");
    const existing: Existing | null = installed ? { version: "0.1.0", location: dir, method: "standard", has_settings: true, data_dir: "", desktop_shortcut: true, menu_shortcut: true } : null;
    return {
      version: q.has("uninstall") ? "" : "0.2.0",
      payload_error: null,
      system: { os: "windows", os_label: "Windows 11 24H2 (build 26100)", arch: "x86_64", arch_label: "x64", beta: false, supported: true, reason: null, note: null, data_dir: "C:\\Users\\you\\AppData\\Roaming\\PeripheralStudio" },
      methods: [{ id: "standard", label: "Peripheral Studio", description: "Installed for you only, without administrator rights.", recommended: true, available: !q.has("uninstall"), reason: null, default_dir: dir, choose_dir: true, installed_size: 21_400_000, needs_admin: false, groups: ["shortcuts", "startup"] }],
      existing,
      actions: !existing ? ["install"] : q.has("uninstall") ? ["modify", "uninstall"] : ["update", "modify", "uninstall"],
      defaults: preview.prefs,
      mode: q.has("update") ? "update" : q.has("uninstall") ? "uninstall" : "install",
    };
  },
  async start(req: Request) {
    const stages = req.action === "uninstall"
      ? ["Preparing", "Removing program files", "Removing shortcuts and start-up entry", "Removing the Windows registration", "Finishing"]
      : ["Checking system compatibility", "Detecting existing installations", "Checking available storage", "Unpacking and verifying files", "Installing Peripheral Studio", "Creating shortcuts", "Registering with Windows", "Configuring start-up", "Verifying installation", "Finishing"];
    const t0 = Date.now();
    let i = 0;
    let done = 0;
    const tick = () => {
      if (i >= stages.length || (q.has("fail") && i === 4)) {
        const ok = !q.has("fail");
        preview.snap = { ...preview.snap!, outcome: { ok, message: ok ? "Peripheral Studio is ready." : "Could not replace peripheral-studio.exe (Access is denied). The previous files were put back, so nothing changed.", version: "0.2.0", location: req.dir, launch: req.action === "uninstall" ? null : "preview" } };
        preview.listeners.forEach((l) => l(preview.snap!));
        return;
      }
      const unit = req.action !== "uninstall" && i === 3 ? "bytes" : req.action !== "uninstall" && i === 4 ? "files" : null;
      const total = unit === "bytes" ? 21_400_000 : unit === "files" ? 6 : 0;
      if (unit) done = Math.min(total, done + (unit === "bytes" ? 1_900_000 : 1));
      preview.log.push(`[${((Date.now() - t0) / 1000).toFixed(1)} s] ${stages[i]}`);
      preview.snap = { stages, stage: i, op: `${stages[i]} (preview)`, done: unit ? done : null, total: unit ? total : null, unit, started: t0, stage_started: Date.now(), cancellable: req.action !== "uninstall" && i < 4, cancelled: false, log_len: preview.log.length, outcome: null };
      preview.listeners.forEach((l) => l(preview.snap!));
      if (!unit || done >= total) { i++; done = 0; }
      setTimeout(tick, 220);
    };
    tick();
  },
};
