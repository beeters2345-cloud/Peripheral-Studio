// The installer's backend calls. In a plain browser (development previews only) a scripted
// stand-in answers instead; it is never part of a built installer.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type MethodId = "standard" | "custom" | "portable" | "appimage" | "deb" | "rpm" | "app";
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
  udev_rules: boolean;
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
// Query flags: ?os=linux|macos, ?existing, ?fail. Clearly not a real installation.
const q = new URLSearchParams(typeof location !== "undefined" ? location.search : "");
const preview = {
  snap: null as Snapshot | null,
  log: [] as string[],
  listeners: [] as ((s: Snapshot) => void)[],
  async environment(): Promise<Env> {
    if (!import.meta.env.DEV) throw new Error("Not running inside the installer.");
    const os = (q.get("os") as SysInfo["os"]) ?? "windows";
    const prefs: Prefs = { desktop_shortcut: true, menu_shortcut: true, launch_at_login: true, start_silently: true, close_to_tray: true, restore_lighting: true, auto_check: true, auto_download: true, notify_ready: true, show_notes: true, prereleases: false, udev_rules: true };
    const m = (id: MethodId, label: string, description: string, extra: Partial<Method> = {}): Method => ({ id, label, description, recommended: false, available: true, reason: null, default_dir: null, choose_dir: false, installed_size: 21_400_000, needs_admin: false, groups: ["startup", "updates"], ...extra });
    const methods: Method[] = os === "windows"
      ? [
          m("standard", "Standard installation", "For you only, without administrator rights. Shortcuts, start at sign-in in the background, automatic updates and an entry in Windows Settings › Apps.", { recommended: true, default_dir: "C:\\Users\\you\\AppData\\Local\\Peripheral Studio", groups: ["shortcuts", "startup", "updates"] }),
          m("custom", "Custom installation", "The same installation, with the folder, shortcuts, start-up and updates chosen by you.", { default_dir: "C:\\Users\\you\\AppData\\Local\\Peripheral Studio", choose_dir: true, groups: ["shortcuts", "startup", "updates"] }),
          m("portable", "Portable", "A folder you can move or keep on a USB drive. Settings stay inside it, Windows is not changed, and it never updates itself: it tells you when a new version is out.", { default_dir: "C:\\Users\\you\\Downloads\\Peripheral Studio", choose_dir: true, groups: ["updates-check"] }),
        ]
      : os === "linux"
        ? [
            m("deb", "DEB package", "Installed with APT for all users (Debian, Ubuntu, Linux Mint). The device-access rule comes with it; APT can remove it later. Asks for your password.", { recommended: true, needs_admin: true }),
            m("appimage", "AppImage", "One file for your user, on any distribution. Updates itself, adds an application menu entry, and needs no password except for the device-access rule.", { default_dir: "/home/you/.local/share/PeripheralStudio", choose_dir: true, groups: ["menu", "startup", "updates", "udev"] }),
            m("rpm", "RPM package", "Installed with DNF or Zypper for all users (Fedora, openSUSE). Asks for your password.", { available: false, reason: "Needs DNF or Zypper (Fedora, openSUSE and their relatives).", needs_admin: true }),
          ]
        : [m("app", "Install in Applications", "One app for Apple silicon and Intel Macs, in Applications. Starts at login in the menu bar if you want, and updates itself.", { recommended: true, default_dir: "/Applications" })];
    const existing: Existing | null = q.has("existing") ? { version: "0.1.0", location: methods[0].default_dir ?? "/usr/bin/peripheral-studio", method: methods[0].id, has_settings: true, data_dir: "", desktop_shortcut: true, menu_shortcut: true } : null;
    return {
      version: "0.2.0",
      payload_error: null,
      system: {
        os,
        os_label: os === "windows" ? "Windows 11 24H2 (build 26100)" : os === "linux" ? "Linux Mint 22.1 · X-Cinnamon (X11)" : "macOS 15.2",
        arch: os === "macos" ? "aarch64" : "x86_64",
        arch_label: os === "macos" ? "Apple silicon" : "x64",
        beta: os !== "windows",
        supported: true,
        reason: null,
        note: os === "linux" ? "Linux support is a beta: Ambient Awareness and audio-reactive effects are not available on Linux yet." : os === "macos" ? "macOS support is a beta: no peripheral has been tested on a Mac yet." : null,
        data_dir: "",
      },
      methods,
      existing,
      actions: existing ? ["update", "modify", "reinstall", "uninstall"] : ["install"],
      defaults: prefs,
    };
  },
  async start(req: Request) {
    const stages = ["Checking system compatibility", "Checking available storage", "Verifying installation files", "Installing Peripheral Studio", "Registering application shortcuts", "Configuring background startup", "Verifying installation", "Finalising installation"];
    const t0 = Date.now();
    const total = 21_400_000;
    let i = 0;
    let done = 0;
    const tick = () => {
      if (i >= stages.length || (q.has("fail") && i === 3)) {
        const ok = !q.has("fail");
        preview.snap = { ...preview.snap!, outcome: { ok, message: ok ? "Peripheral Studio is ready." : "The package installation failed (code 1). Your previous installation and settings were restored.", version: "0.2.0", location: req.dir, launch: "preview" } };
        preview.listeners.forEach((l) => l(preview.snap!));
        return;
      }
      const measured = i === 2 || i === 3;
      if (measured) done = Math.min(total, done + 1_900_000);
      preview.log.push(`[${((Date.now() - t0) / 1000).toFixed(1)} s] ${stages[i]}`);
      preview.snap = { stages, stage: i, op: `${stages[i]} (preview)`, done: measured ? done : null, total: measured ? total : null, unit: measured ? "bytes" : null, started: t0, stage_started: Date.now(), cancellable: i < 3, cancelled: false, log_len: preview.log.length, outcome: null };
      preview.listeners.forEach((l) => l(preview.snap!));
      if (!measured || done >= total) { i++; done = 0; }
      setTimeout(tick, 220);
    };
    tick();
  },
};
