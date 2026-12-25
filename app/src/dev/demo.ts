// Development only: `vite dev` with `?demo` in the URL mocks the Tauri core with a simulated
// AULA F75, Razer Naga Pro and ASUS TUF A14 keyboard so the interface can be reviewed in a browser.
// `?demo=f75` (or `naga`, `asus`, comma-separated) limits the simulated devices. Nothing here reaches a device, and the
// production build never includes it (main.tsx imports it only when import.meta.env.DEV).
import { emit } from "@tauri-apps/api/event";
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type { DeviceInfo, KeyPos, Layout } from "../types";
import asusLayout from "./asus-layout.json";
import { layoutProbe } from "./layoutProbe";
import generated from "./devices.generated.json";
import { installPeripherals } from "./demoPeripherals";

type Row = [string, string, number, number, number][];
const ROWS: Row[] = [
  [["Esc", "Esc", 1, 0, 0], ["F1", "F1", 1, 12, 0.9], ["F2", "F2", 1, 18, 0], ["F3", "F3", 1, 24, 0], ["F4", "F4", 1, 30, 0], ["F5", "F5", 1, 36, 0.35], ["F6", "F6", 1, 42, 0], ["F7", "F7", 1, 48, 0], ["F8", "F8", 1, 54, 0], ["F9", "F9", 1, 60, 0.35], ["F10", "F10", 1, 66, 0], ["F11", "F11", 1, 72, 0], ["F12", "F12", 1, 78, 0]],
  [["Grave", "`", 1, 1, 0], ["1", "1", 1, 7, 0], ["2", "2", 1, 13, 0], ["3", "3", 1, 19, 0], ["4", "4", 1, 25, 0], ["5", "5", 1, 31, 0], ["6", "6", 1, 37, 0], ["7", "7", 1, 43, 0], ["8", "8", 1, 49, 0], ["9", "9", 1, 55, 0], ["0", "0", 1, 61, 0], ["Minus", "-", 1, 67, 0], ["Equal", "=", 1, 73, 0], ["Backspace", "Backspace", 2, 79, 0], ["Delete", "Del", 1, 85, 0]],
  [["Tab", "Tab", 1.5, 2, 0], ["Q", "Q", 1, 8, 0], ["W", "W", 1, 14, 0], ["E", "E", 1, 20, 0], ["R", "R", 1, 26, 0], ["T", "T", 1, 32, 0], ["Y", "Y", 1, 38, 0], ["U", "U", 1, 44, 0], ["I", "I", 1, 50, 0], ["O", "O", 1, 56, 0], ["P", "P", 1, 62, 0], ["LBracket", "[", 1, 68, 0], ["RBracket", "]", 1, 74, 0], ["Backslash", "\\", 1.5, 80, 0], ["PgUp", "PgUp", 1, 86, 0]],
  [["CapsLock", "Caps", 1.75, 3, 0], ["A", "A", 1, 9, 0], ["S", "S", 1, 15, 0], ["D", "D", 1, 21, 0], ["F", "F", 1, 27, 0], ["G", "G", 1, 33, 0], ["H", "H", 1, 39, 0], ["J", "J", 1, 45, 0], ["K", "K", 1, 51, 0], ["L", "L", 1, 57, 0], ["Semicolon", ";", 1, 63, 0], ["Quote", "'", 1, 69, 0], ["Enter", "Enter", 2.25, 81, 0], ["PgDn", "PgDn", 1, 87, 0]],
  [["LShift", "Shift", 2.25, 4, 0], ["Z", "Z", 1, 10, 0], ["X", "X", 1, 16, 0], ["C", "C", 1, 22, 0], ["V", "V", 1, 28, 0], ["B", "B", 1, 34, 0], ["N", "N", 1, 40, 0], ["M", "M", 1, 46, 0], ["Comma", ",", 1, 52, 0], ["Period", ".", 1, 58, 0], ["Slash", "/", 1, 64, 0], ["RShift", "Shift", 1.75, 70, 0], ["Up", "↑", 1, 82, 0], ["End", "End", 1, 88, 0]],
  [["LCtrl", "Ctrl", 1.25, 5, 0], ["LWin", "Win", 1.25, 11, 0], ["LAlt", "Alt", 1.25, 17, 0], ["Space", "", 6.25, 35, 0], ["Fn", "Fn", 1, 53, 0.25], ["RCtrl", "Ctrl", 1.25, 59, 0], ["Left", "←", 1, 77, 0.5], ["Down", "↓", 1, 83, 0], ["Right", "→", 1, 89, 0]],
];

function layoutKeys(): KeyPos[] {
  const keys: KeyPos[] = [];
  ROWS.forEach((row, r) => {
    const y = r === 0 ? 0 : r + 0.25;
    let x = 0;
    for (const [id, label, w, led, gap] of row) {
      x += gap;
      keys.push({ id, label, x, y, w, h: 1, led, shape: "key" });
      x += w;
    }
  });
  keys.push({ id: "Knob", label: "", x: 15, y: 0, w: 1, h: 1, led: null, shape: "knob" });
  return keys;
}

const DEVICE: DeviceInfo = {
  id: "demo-f75", adapter: "aula-f75", name: "AULA F75", vendor: "AULA", kind: "keyboard", connection: "wired",
  vid: 0x258a, pid: 0x010c, firmware: null, identity: { state: "confirmed", detail: "Demo device" }, battery: null, interfaces: 4, conflicts: [],
  capabilities: {
    pages: [{ id: "customize", label: "CUSTOMIZE" }, { id: "lighting", label: "LIGHTING" }, { id: "studio", label: "CHROMA STUDIO" }, { id: "power", label: "POWER" }],
    features: [{ id: "lighting.effect", page: "lighting", label: "Built-in effects", support: "not_verified", note: "Demo" }],
  },
  layout: { width: 16, height: 6.25, led_slots: 126, keys: layoutKeys() },
  lighting: { kind: "per_key_rgb" }, support: "verified",
};

const zone = (id: string, label: string, x: number, y: number, w: number, h: number, led: number): KeyPos => ({ id, label, x, y, w, h, led, shape: "zone" });
const NAGA: DeviceInfo = {
  id: "demo-naga", adapter: "razer-naga-pro", name: "Razer Naga Pro", vendor: "Razer", kind: "mouse", connection: "receiver",
  vid: 0x1532, pid: 0x0090, firmware: "v1.01", identity: { state: "confirmed", detail: "Demo device" }, battery: 80, interfaces: 3, conflicts: [],
  capabilities: {
    pages: [{ id: "customize", label: "CUSTOMIZE" }, { id: "lighting", label: "LIGHTING" }, { id: "studio", label: "CHROMA STUDIO" }, { id: "calibration", label: "CALIBRATION" }],
    features: [{ id: "lighting.live", page: "lighting", label: "Live lighting", support: "not_verified", note: "Demo" }],
  },
  layout: { width: 150, height: 230, led_slots: 3, keys: [zone("wheel", "Scroll wheel", 66, 28, 18, 40, 0), zone("logo", "Logo", 57, 160, 36, 36, 1), zone("side", "Side panel (12-button plate)", 8, 94, 18, 72, 2)] },
  lighting: { kind: "zone_rgb" }, support: "verified",
};

const ASUS: DeviceInfo = {
  id: "platform:asus-tuf-a14-keyboard", adapter: "asus-tuf-a14", name: "ASUS TUF Gaming A14 keyboard", vendor: "ASUS", kind: "keyboard", connection: "wired",
  vid: 0x0b05, pid: 0, firmware: null, identity: { state: "confirmed", detail: "Demo device" }, battery: null, interfaces: 1, conflicts: [],
  capabilities: {
    pages: [{ id: "lighting", label: "LIGHTING" }, { id: "studio", label: "CHROMA STUDIO" }, { id: "power", label: "POWER" }],
    features: [{ id: "lighting.level", page: "lighting", label: "Backlight level", support: "not_verified", note: "Demo" }],
  },
  // The FA401 layout exactly as the asus-tuf-a14 crate defines it
  // (`cargo run -p asus-tuf-a14 --example layout_json > app/src/dev/asus-layout.json`).
  layout: asusLayout as Layout,
  lighting: { kind: "monochrome", levels: 4 }, support: "verified",
};

const hsv = (h: number) => {
  const f = (n: number) => { const k = (n + h * 6) % 6; return Math.round(255 * (1 - Math.max(0, Math.min(k, 4 - k, 1)))); };
  return `#${[f(5), f(3), f(1)].map((v) => v.toString(16).padStart(2, "0")).join("")}`;
};
const hexv = (c: string) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Any = any;

/** A simulated device built from a device-database entry (`?demo=db:razer-cobra-pro`, or
 *  `db:*` for every model). Development only: it is labelled as simulated and never reaches
 *  hardware. */
function fromDatabase(id: string, n: number): DeviceInfo | null {
  const g = (generated as Any[]).find((x) => x.id === id);
  if (!g || !g.layout) return null;
  const controllable = g.status !== "detection_only" && g.status !== "unsupported";
  const lit = controllable && g.features?.lighting?.status !== undefined && ["verified", "unverified"].includes(g.features.lighting.status) && g.layout.keys.length > 0;
  const pages = g.kind === "keyboard" && !lit ? [{ id: "about", label: "OVERVIEW" }]
    : [...(lit ? [{ id: "lighting", label: "LIGHTING" }, { id: "studio", label: "CHROMA STUDIO" }] : []),
      ...(g.features?.dpi || g.features?.polling ? [{ id: "performance", label: "PERFORMANCE" }] : []),
      ...(lit ? [{ id: "calibration", label: "CALIBRATION" }] : []), ...(!lit && !(g.features?.dpi || g.features?.polling) ? [{ id: "about", label: "OVERVIEW" }] : [])];
  return {
    id: `sim-${n}-${id}`, adapter: id, name: `${g.vendor} ${g.model}`, vendor: g.vendor, kind: g.kind, connection: g.connections?.[0] ?? "wired",
    vid: parseInt(g.vid ?? "0", 16), pid: parseInt(g.pid ?? "0", 16), firmware: null,
    identity: controllable ? { state: "confirmed", detail: "Simulated device (development only)" } : { state: "ids_only", detail: `Simulated detection-only device. ${g.limitations?.[0] ?? ""}` },
    battery: g.features?.battery ? 76 : null, interfaces: 1, conflicts: [],
    capabilities: { pages, features: Object.entries(g.features ?? {}).map(([k, f]: [string, Any]) => ({ id: `${k === "dpi" || k === "polling" || k === "dpi_stages" ? "performance" : k === "battery" ? "power" : "lighting"}.${k}`, page: k === "dpi" || k === "polling" ? "performance" : "lighting", label: k, support: f.status === "unverified" ? "not_verified" : f.status === "verified" ? "hardware" : f.status === "unsupported" ? "physically_unsupported" : "not_implemented", note: f.note ?? null })) },
    layout: g.layout, lighting: lit ? { kind: g.kind === "keyboard" && g.layout.keys.length > 20 ? "per_key_rgb" : "zone_rgb" } : null, definition: id, alternatives: [],
    support: g.status === "verified" ? "verified" : controllable ? "untested" : "known",
    notices: g.experimental && lit ? ["Experimental: this lighting driver has not been tested on this device. It is off until you turn on Sync, and it only sends temporary colours."] : [],
  } as DeviceInfo;
}

/** Peripherals without a driver, as the backend's generic adapter describes them (`?demo=unknown`). */
function unknownDevices(): DeviceInfo[] {
  const why = (v: string, p: string) => `Detected, but Peripheral Studio has no driver for this model (${v}:${p}) yet, so its lighting cannot be controlled. Nothing is sent to it. Settings → Diagnostics shows what was found.`;
  const mk = (id: string, name: string, vendor: string, kind: string, connection: string, vid: number, pid: number, n: number): DeviceInfo => ({
    id, adapter: null, name, vendor, kind, connection, vid, pid, firmware: null,
    identity: { state: "ids_only", detail: why(vid.toString(16).toUpperCase().padStart(4, "0"), pid.toString(16).toUpperCase().padStart(4, "0")) },
    battery: null, interfaces: n, conflicts: [], notices: [],
    capabilities: { pages: [{ id: "about", label: "OVERVIEW" }], features: [{ id: "lighting.live", page: "lighting", label: "Lighting", support: "not_implemented", note: "No driver for this model yet." }] },
    layout: null, lighting: null,
  } as unknown as DeviceInfo);
  return [
    mk("sim-unknown-wooting", "Wooting 80HE", "Wooting", "keyboard", "wired", 0x31e3, 0x1400, 6),
    mk("sim-unknown-a4tech", "A4Tech 2.4G Wireless Device", "A4Tech", "receiver", "receiver", 0x09da, 0x0025, 4),
  ];
}

function pickDevices(): DeviceInfo[] {
  const q = new URLSearchParams(location.search).get("demo") ?? "";
  const want = q.split(",").map((x) => x.trim()).filter(Boolean);
  const all: [string, DeviceInfo][] = [["f75", DEVICE], ["naga", NAGA], ["asus", ASUS]];
  const picked = all.filter(([k]) => !want.length || want.includes(k)).map(([, d]) => d);
  const db = want.filter((w) => w.startsWith("db:")).map((w) => w.slice(3));
  const ids = db.includes("*") ? (generated as Any[]).filter((x) => x.layout).map((x) => x.id) : db;
  return [...picked.filter(() => !db.length || want.some((w) => !w.startsWith("db:") && w !== "unknown")), ...ids.map(fromDatabase).filter((d): d is DeviceInfo => !!d), ...(want.includes("unknown") ? unknownDevices() : [])];
}


let demoShortcuts = { available: true, actions: [["next_profile", "Next profile"], ["previous_profile", "Previous profile"], ["pause", "Pause or resume lighting"], ["open", "Open Peripheral Studio"]].map(([id, label]) => ({ id, label, keys: id === "pause" ? "Ctrl+Alt+F9" : null as string | null, error: null })) };
export function installDemo() {
  (globalThis as Any).isTauri = true;
  mockWindows("main");
  const devices = pickDevices();
  const target: Record<string, Any> = {};
  const preview: Record<string, Any> = {};
  const peripherals = installPeripherals(devices);
  let paused = false;
  const calibration: Record<string, Any> = {};
  let settings: Any = { hardware_output: { "aula-f75": true }, permitted: [], naga_side_plate: "twelve", caps_indicator: { enabled: true, color: "#ffffff", brightness: 1 } };
  let desks: Any[] = [];
  // Adaptive calibration (a rough JavaScript stand-in for ps_rgb::adaptive, demo only).
  const adaptive: Record<string, Any> = {};
  const adaptPreview: Record<string, Any> = {};
  const compareMode: Record<string, string> = {};
  const zoneTest: Record<string, Any> = {};
  const lastSent: Record<string, string[]> = {};
  let caps = false;
  const hsvOf = (c: string) => {
    const [r, g, b] = hexv(c).map((v) => v / 255);
    const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
    let h = 0;
    if (d > 0) h = mx === r ? 60 * ((((g - b) / d) % 6 + 6) % 6) : mx === g ? 60 * ((b - r) / d + 2) : 60 * ((r - g) / d + 4);
    return [h, mx > 0 ? d / mx : 0, mx];
  };
  const limitOf = (prof: Any, h: number, s: number) => {
    const pts = prof.points;
    const neutral = pts.filter((p: Any) => p.saturation < 0.15);
    const nl = neutral.length ? Math.min(...neutral.map((p: Any) => p.max)) : 1;
    const ring = pts.filter((p: Any) => p.saturation >= 0.15).sort((a: Any, b: Any) => a.hue - b.hue);
    if (!ring.length) return nl;
    let lo = ring[ring.length - 1], hi = ring[0];
    for (let i = 0; i < ring.length; i++) if (ring[i].hue <= h) { lo = ring[i]; hi = ring[(i + 1) % ring.length]; }
    const span = ((hi.hue - lo.hue + 360) % 360) || 360;
    const f = ((h - lo.hue + 360) % 360) / span;
    const vivid = lo.max + (hi.max - lo.max) * f;
    const t = Math.min(1, Math.max(0, (s - 0.15) / 0.55));
    return nl + (vivid - nl) * t;
  };
  const compensate = (prof: Any | null, c: string) => {
    if (!prof) return c;
    const [h, s, v] = hsvOf(c);
    const lim = limitOf(prof, h, s) * (1 - (prof.margin ?? 0));
    const k = v > lim && v > 0 ? lim / v : 1;
    return `#${hexv(c).map((n) => Math.round(n * k).toString(16).padStart(2, "0")).join("")}`;
  };
  const appliedAdaptive = (d: DeviceInfo) => {
    if (adaptPreview[d.id]) return adaptPreview[d.id];
    const st = adaptive[d.adapter ?? ""];
    return st?.enabled ? st.profiles.find((p: Any) => p.id === st.active) ?? null : null;
  };
  let t = 0;
  const powerDefault = { lights_on: true, switch_off: { display_off: false, idle: false, idle_minutes: 5, battery: false, battery_brightness: 50, battery_idle_minutes: 1 } };
  const profiles: Record<string, Any[]> = {
    "aula-f75": [{
      id: "demo", name: "Default", adapter: "aula-f75", modified: 0,
      lighting: { source: "hardware", hardware: { mode: "effect", effect: 11, brightness: 8, speed: 3, colour: 7, palette: ["#ff0000", "#ff8000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff"] }, studio: null, ...powerDefault },
    }],
    "razer-naga-pro": [{ id: "demo", name: "Default", adapter: "razer-naga-pro", modified: 0, lighting: { source: "hardware", hardware: { mode: "quick", effect: { type: "spectrum", speed: 0.3 }, brightness: 1 }, studio: null, ...powerDefault } }],
    "asus-tuf-a14": [{ id: "demo", name: "Default", adapter: "asus-tuf-a14", modified: 0, lighting: { source: "hardware", hardware: { mode: "quick", effect: { type: "breathing", colors: ["#ffffff"], speed: 0.4 }, brightness: 1 }, studio: null, ...powerDefault } }],
  };
  const active: Record<string, string | null> = { "aula-f75": "demo", "razer-naga-pro": "demo", "asus-tuf-a14": "demo" };

  const sceneOf = (t: Any) => (t?.kind === "scene" ? t.scene : null);
  const frame = (d: DeviceInfo, scene: Any | null, native: Any | null) => {
    const lay = d.layout!;
    const out: string[] = Array(lay.led_slots).fill("#000000");
    const pl = scene?.placement;
    for (const k of lay.keys.filter((k) => k.led != null)) {
      let x = (k.x + k.w / 2) / lay.width;
      if (pl) x = pl.x + x * pl.w;
      let c = "#000000";
      if (native) {
        if (native.mode === "per_key") c = native.colors[String(k.led)] ?? "#000000";
        else if (native.mode === "effect") c = native.effect === 1 ? native.palette[native.colour === 7 ? 0 : native.colour] : hsv((x + t * 0.15) % 1);
      } else if (scene) {
        for (const l of scene.layers) {
          if (!l.visible || (l.mask && !l.mask.includes(k.led))) continue;
          const e = l.effect;
          if (e.type === "ambient") { if (d.lighting?.kind === "monochrome") c = "#aaaaaa"; continue; } // no screen capture in the demo
          if (e.type === "static") c = e.color;
          else if (e.type === "paint") c = e.colors[String(k.led)] ?? c;
          else if (e.type === "breathing") { const v = 0.5 + 0.5 * Math.sin(t * 6 * (e.speed || 0.4)); c = `#${hexv(e.colors?.[0] ?? "#ffffff").map((n) => Math.round(n * v).toString(16).padStart(2, "0")).join("")}`; }
          else if (e.type === "keyframes") { const v = 0.5 + 0.5 * Math.sin((t * 2 * Math.PI) / Math.max(0.2, e.duration)); c = `#${hexv(e.color).map((n) => Math.round(n * v).toString(16).padStart(2, "0")).join("")}`; }
          else if (e.colors?.length) c = e.colors[Math.floor(((x + t * e.speed) % 1) * e.colors.length)] ?? c;
          else c = hsv((x + t * (e.speed ?? 0.3)) % 1);
        }
        const b = scene.brightness ?? 1;
        c = `#${hexv(c).map((n) => Math.round(n * b).toString(16).padStart(2, "0")).join("")}`;
      }
      // Shared slots (the ASUS keyboard): the brightest key wins.
      const prev = hexv(out[k.led!]);
      out[k.led!] = `#${hexv(c).map((n, i) => Math.max(n, prev[i]).toString(16).padStart(2, "0")).join("")}`;
    }
    if (d.lighting?.kind === "monochrome") {
      const v = Math.max(...hexv(out[0] ?? "#000000")) / 255;
      const g = Math.round((Math.round(v * 3) / 3) * 255).toString(16).padStart(2, "0");
      return out.map(() => `#${g}${g}${g}`);
    }
    if (d.adapter === "razer-naga-pro" && settings.naga_side_plate !== "twelve") out[2] = "#000000";
    const ci = settings.caps_indicator;
    if (caps && ci?.enabled && scene && d.adapter === "aula-f75") {
      const k = d.layout!.keys.find((x) => x.id === "CapsLock");
      if (k && k.led != null) out[k.led] = `#${hexv(ci.color).map((n) => Math.round(n * ci.brightness).toString(16).padStart(2, "0")).join("")}`;
    }
    const zt = zoneTest[d.id];
    if (zt) for (let i = 0; i < out.length; i++) { if (zt.slots.includes(i)) out[i] = zt.color; else if (zt.others) out[i] = zt.others; }
    // Per-zone calibrations; only enabled zones of the applied side panel profile are compensated.
    const panel = compareMode[d.id] === "adaptive" || !compareMode[d.id] ? appliedAdaptive(d) : null;
    const sent = out.map((c, i) => {
      const z = panel?.zones?.find((x: Any) => x.slot === i && x.enabled);
      return z ? compensate(z, c) : c;
    });
    lastSent[d.id] = sent;
    return sent;
  };

  setInterval(() => {
    if (!paused) t += 0.1;
    for (const d of devices) {
      if (!d.layout) continue; // no drawing: nothing to preview (peripherals without a driver)
      const tg = target[d.id];
      const native = tg?.kind === "native" ? tg.lighting : null;
      const pv = preview[d.id];
      emit("rgb-frame", { device: d.id, colors: frame(d, pv ?? sceneOf(tg), pv ? null : native), approximate: !pv && !!native && native.mode === "effect" });
    }
  }, 100);

  // Demo only: `demoCaps(true)` in the console simulates pressing Caps Lock.
  (globalThis as Any).layoutProbe = layoutProbe;
  (globalThis as Any).demoCaps = (on: boolean) => { caps = on; emit("caps-lock", on); };

  const status = (id: string) => ({ device: id, state: target[id]?.kind === "scene" ? "streaming" : "synced", message: target[id]?.kind === "scene" ? "Streaming live (demo)." : "Stored on the keyboard (demo).", backup: null });

  // Demo only (development `?demo` build, never shipped): a simulated update so the update UI can
  // be reviewed without a release. `demoUpdate()` in the console runs check → download → ready.
  const now = () => Date.now();
  // ?version=0.4.0-alpha.3 runs as that release; ?channel=beta as a former Beta user (migration notice).
  const uq = new URLSearchParams(location.search);
  const oldChannel = uq.get("channel");
  const upd: Any = {
    current: uq.get("version") ?? "0.1.0", platform: "windows", arch: "x86_64", kind: "installer", portable: false,
    release_page: "https://github.com/beeters2345-cloud/Peripheral-Studio/releases",
    status: { phase: "up_to_date", version: null, notes: null, received: 0, total: null, since: now(), error: null, retry_at: null, message: null },
    stored: { beta_notice: oldChannel === "beta", prefs: { channel: oldChannel === "beta" || oldChannel === "alpha" || oldChannel === "latest" ? "latest" : "stable", auto_check: true, auto_download: true, install_on_quit: true, notify_ready: true, show_notes: true }, last_check: Math.floor(now() / 1000) - 600, last_success: Math.floor(now() / 1000) - 600, latest: "0.1.0", latest_notes: null, staged: null, paused_version: null, dismissed: null,
      history: [{ from: "0.0.9", to: "0.1.0", at: Math.floor(now() / 1000) - 86400, outcome: "installed", detail: "" }] },
  };
  const demoNotes = "### Added\n- Demo release notes for the simulated update.\n\n### Fixed\n- Nothing real: this is the `?demo` build.";
  const setUpd = (st: Any) => { upd.status = { ...upd.status, ...st }; emit("update-status", upd.status); };
  (globalThis as Any).demoUpdate = (fail = false) => {
    setUpd({ phase: "checking", version: null, since: now(), received: 0, total: null, error: null });
    setTimeout(() => {
      const total = 9_400_000; let got = 0;
      setUpd({ phase: "downloading", version: "0.2.0", notes: demoNotes, since: now(), received: 0, total });
      const id = setInterval(() => {
        got = Math.min(total, got + 310_000);
        setUpd({ received: got });
        if (got >= total) {
          clearInterval(id);
          setUpd({ phase: "verifying", since: now() });
          setTimeout(() => {
            if (fail) { setUpd({ phase: "error", error: "The download's signature is not valid. It was discarded and nothing was installed.", since: now() }); return; }
            upd.stored.latest = "0.2.0"; upd.stored.latest_notes = demoNotes; upd.stored.staged = { version: "0.2.0", notes: demoNotes, size: total };
            setUpd({ phase: "ready", since: now() });
          }, 900);
        }
      }, 250);
    }, 1200);
  };

  const perf: Record<string, Any> = {};
  const perfOf = (device: string) => {
    const d = devices.find((x) => x.id === device);
    const g = (generated as Any[]).find((x) => x.id === d?.adapter);
    perf[device] ??= { dpi: [1600, 1600], polling: 1000 };
    const rates = g?.features?.polling?.note ? (g.features.polling.note.match(/\d+(?= Hz)/g) ?? []).map(Number) : [];
    const max = Number(g?.features?.dpi?.note?.match(/to (\d+)/)?.[1] ?? 0);
    return { dpi: max ? perf[device].dpi : null, max_dpi: max, polling: rates.length ? perf[device].polling : null, rates, battery: g?.features?.battery ? 76 : null, charging: g?.features?.battery ? false : null, errors: [] };
  };
  // ?onboarding shows the first-run guide; ?installer as if the installer had asked about start-up.
  const q = new URLSearchParams(location.search);
  const shellSt: Any = { login: true, paused: false, portable: false, prefs: { close_to_tray: true, restore_lighting: true, start_silently: true, onboarded: !q.has("onboarding"), installer_answered: q.has("installer") } };
  // Community packages: an in-memory store, so the Community section can be tried in the preview.
  const cmPkgs: Record<string, Any> = {};
  const cmText = (files: Any[], path: string) => { const f = files.find((x: Any) => x.path === path); return f ? new TextDecoder().decode(new Uint8Array(f.data)) : null; };
  const cmOverview = () => {
    const packages = Object.values(cmPkgs).map((p: Any) => ({ id: p.manifest.id, state: p.state, manifest: p.manifest, dir: `demo/${p.manifest.id}`, problem: null, active: p.state.enabled && !p.state.revoked, summary: null }));
    const effects = Object.values(cmPkgs).filter((p: Any) => p.state.enabled).flatMap((p: Any) => p.effects);
    return { packages, effects, profiles: [], desks: [], problems: [], devices: [], root: "%LOCALAPPDATA%\\Peripheral Studio\\extensions" };
  };
  const cmInstall = (req: Any) => {
    const manifest = JSON.parse(cmText(req.files, "extension.json") ?? "{}");
    const old = cmPkgs[manifest.id];
    const effects = (manifest.contents ?? []).filter((c: Any) => c.kind === "lighting-effect").map((c: Any) => {
      const e = JSON.parse(cmText(req.files, c.path) ?? "{}");
      return { package: manifest.id, version: manifest.version, path: c.path, name: e.name, description: e.description ?? "", params: e.params ?? [], source: cmText(req.files, e.script) ?? "", needs: manifest.permissions ?? [] };
    });
    const versions = [...new Set([...(old?.state.versions ?? []), manifest.version])];
    cmPkgs[manifest.id] = { manifest, effects, files: { ...(old?.files ?? {}), [manifest.version]: { manifest, effects } }, state: { active: manifest.version, enabled: true, versions, granted: req.approve ?? [], source: req.source ?? "registry", installed: old?.state.installed ?? now(), updated: now() } };
    return cmOverview().packages.find((x: Any) => x.id === manifest.id);
  };
  mockIPC((cmd, args: Any) => {
    switch (cmd) {
      case "community_overview": return cmOverview();
      case "community_install": return cmInstall(args.request);
      case "community_set_enabled": cmPkgs[args.id].state.enabled = args.on; return null;
      case "community_activate": { const p = cmPkgs[args.id]; Object.assign(p, p.files[args.version]); p.state.active = args.version; return null; }
      case "community_uninstall": delete cmPkgs[args.id]; return null;
      case "community_set_revoked": { let changed = false; for (const [id, why] of Object.entries(args.revoked as Record<string, string>)) if (cmPkgs[id] && cmPkgs[id].state.revoked !== why) { cmPkgs[id].state.revoked = why; changed = true; } return changed; }
      case "community_check": case "community_read_folder": case "community_import_folder": case "community_export": case "community_write_folder": throw "Not available in the demo.";
      case "update_state": return upd;
      case "update_check": (globalThis as Any).demoUpdate(); return upd;
      case "update_set_prefs": if (upd.stored.prefs.channel !== args.prefs.channel) upd.stored.beta_notice = false; upd.stored.prefs = args.prefs; return upd;
      case "update_later": upd.stored.dismissed = upd.status.version; return null;
      case "update_stable_offer": return /-/.test(upd.current) ? "0.2.1" : null;
      case "update_install_stable": setUpd({ phase: "installing", version: "0.2.1", since: now() }); return null;
      case "update_beta_notice": upd.stored.beta_notice = false; if (args.stable) upd.stored.prefs.channel = "stable"; return upd;
      case "update_restart": setUpd({ phase: "installing", since: now() }); return null;
      case "update_startup_ok": return new URLSearchParams(location.search).has("updated") ? { from: "0.0.9", to: "0.1.0", notes: demoNotes } : null;
      case "update_ack": return null;
      case "changelog_text": return "# Changelog\n\n## [0.1.0] - demo\n\n### Added\n- Demo changelog entry.";
      case "autostart_get": return shellSt.login;
      case "autostart_set": shellSt.login = args.on; return args.on;
      case "shell_state": return shellSt;
      case "shell_prefs_set": shellSt.prefs = args.prefs; return shellSt;
      case "take_pending_nav": return null;
      case "shortcuts_get": return demoShortcuts;
      case "shortcuts_set": demoShortcuts = { ...demoShortcuts, actions: demoShortcuts.actions.map((a) => (a.id === args.id ? { ...a, keys: args.keys } : a)) }; return demoShortcuts;
      case "startup_metrics": return [];
      case "profile_apply": return null;
      case "open_project_page": return null;
      case "list_devices": return devices;
      case "diagnostics_report": return {
        version: "demo", exe: "C:\\Program Files\\Peripheral Studio\\peripheral-studio.exe", platform: "windows x86_64",
        devices: devices.map((d) => ({
          device: d,
          output: null,
          chain: null,
          // Illustrative numbers (demo only), shaped like a slow keyboard's real link.
          link: d.adapter ? { nominal_ms: 50, render_ms: 74, fps: 13.5, sent: 4120, unchanged: 12, superseded: 1530, failed: 0, write_ms: 72, write_peak_ms: 79, gap_ms: 74, last_ok_ms: 40, last_error: null, queue: 0 } : null,
        })),
        decisions: [
          ...devices.map((d) => ({ id: d.id, vid: d.vid, pid: d.pid, product: d.name, manufacturer: d.vendor, collections: ["if0 0001:0006", "if1 FF00:0001"], outcome: d.adapter ? "driver" : "unsupported", adapter: d.adapter ?? "generic", shown_as: d.name, reason: d.identity.detail })),
          { id: "ACPI\\X", vid: 0x2808, pid: 0x0218, product: "HIDI2C Device", manufacturer: "Microsoft", collections: ["if-1 0001:0002"], outcome: "ignored", adapter: null, shown_as: null, reason: "part of the computer (not USB or Bluetooth): touchpads, sensors and built-in keys are left out" },
        ],
        login: new URLSearchParams(location.search).has("stale") ? [{ source: "startup_folder", location: "Startup\\Peripheral Studio.lnk", target: "C:\\old\\bin\\Peripheral Studio.exe", this_copy: false }] : [],
        log_file: "demo.log", log: ["[demo] simulated log"],
      };
      case "diagnostics_text": return "{ \"demo\": true }";
      case "compat_report": return JSON.stringify({ format: "peripheral-studio-compat/1", demo: true, answers: args.answers, notes: args.notes, date: args.date }, null, 2);
      case "compat_save": return null;
      case "diagnostics_rescan": case "diagnostics_retry": case "diagnostics_export": return null;
      case "login_use_this_copy": return [];
      case "app_info": return { version: new URLSearchParams(location.search).get("version") ?? "demo", license: "Apache-2.0", platform: "windows", arch: "x86_64", kind: "installer", beta_platform: new URLSearchParams(location.search).has("linux") };
      case "f75_effects": throw new Error("demo: use the built-in effect list");
      case "settings_get": return settings;
      case "hardware_output_set": {
        // As the core: Sync on also grants a gated device's permission.
        const gated = args.adapter !== "aula-f75";
        const permitted = gated && args.on && !settings.permitted.includes(args.adapter) ? [...settings.permitted, args.adapter] : settings.permitted;
        settings = { ...settings, permitted, hardware_output: { ...settings.hardware_output, [args.adapter]: args.on } };
        return settings;
      }
      case "hardware_permission_set":
        settings = { ...settings, permitted: [...settings.permitted.filter((a: string) => a !== args.adapter), ...(args.on ? [args.adapter] : [])],
          hardware_output: { ...settings.hardware_output, [args.adapter]: args.on } };
        return settings;
      case "device_diagnostics": {
        const d = devices.find((x) => x.id === args.device);
        const a = d?.adapter ?? "";
        const gated = a !== "aula-f75";
        const auth = !gated || settings.permitted.includes(a);
        const sync = !!settings.hardware_output[a];
        const noun = d?.kind === "mouse" || d?.kind === "mousepad" ? d.kind : "keyboard";
        return {
          device: args.device, confirmed: auth && sync ? 42 : 0,
          notices: a === "asus-tuf-a14" ? ["G-Helper is running. It can also change the backlight level (for example on battery or after sleep); Peripheral Studio keeps a level it sets, like an Fn-key change."] : [],
          steps: [
            { id: "detected", label: "Detected", state: "ok", detail: `${d?.name} (demo).` },
            auth ? { id: "authorised", label: "Authorised", state: "ok", detail: gated ? "You allowed Peripheral Studio to control it." : "No separate permission needed." }
              : { id: "authorised", label: "Authorised", state: "action", detail: `Turn on Sync with ${noun} (or Settings → Hardware tests) to allow control.` },
            auth ? { id: "connected", label: "Connected", state: "ok", detail: "Demo device answered the identity check." } : { id: "connected", label: "Connected", state: "wait", detail: "Checked once you allow control." },
            sync && auth ? { id: "synced", label: "Synchronised", state: "ok", detail: "Lighting changes are sent to the device." } : { id: "synced", label: "Synchronised", state: "action", detail: `Sync with ${noun} is off: changes show in the preview only.` },
            sync && auth ? { id: "responding", label: "Responding", state: "ok", detail: "Live (demo). Last confirmed 0 s ago; 42 commands acknowledged by the device." } : { id: "responding", label: "Responding", state: "wait", detail: "Nothing is sent until the steps above are done." },
          ],
        };
      }
      case "connection_brightness_set": settings = { ...settings, connection_brightness: { ...settings.connection_brightness, [args.adapter]: { ...settings.connection_brightness?.[args.adapter], [args.connection]: args.limit } } }; return settings;
      case "naga_side_plate_set": settings = { ...settings, naga_side_plate: args.plate }; return settings;
      case "device_model_set": settings = { ...settings, chosen_models: { ...(settings.chosen_models ?? {}), [`${args.vid}:${args.pid}`]: args.definition } }; return settings;
      case "device_separate_set": devices.forEach((d) => { if (d.twin && (d.definition ?? d.adapter) === args.definition) d.twin = { ...d.twin, separate: args.on }; }); return settings;
      case "device_arrangement_set": devices.forEach((d) => { if (d.definition === args.definition && d.layout) d.layout = { ...d.layout, variant: args.variant ?? d.layout.variants?.[0] }; }); return settings;
      case "device_database": return (generated as Any[]).map((g) => ({ id: g.id, vendor: g.vendor, model: g.model, kind: g.kind, status: g.status, limitations: g.limitations }));
      case "device_performance": return new Promise((r) => setTimeout(() => r(perfOf(args.device)), 300));
      case "device_dpi_set": perf[args.device] = { ...(perf[args.device] ?? { polling: 1000 }), dpi: [args.x, args.y] }; return new Promise((r) => setTimeout(() => r(perfOf(args.device)), 300));
      case "device_polling_set": perf[args.device] = { ...(perf[args.device] ?? { dpi: [1600, 1600] }), polling: args.hz }; return new Promise((r) => setTimeout(() => r(perfOf(args.device)), 300));
      case "profiles_list": return { profiles: profiles[args.adapter] ?? [], active: active[args.adapter] ?? null };
      case "profile_save": {
        const p = { ...args.profile, id: args.profile.id || `p${Date.now().toString(36)}` };
        profiles[p.adapter] = [...(profiles[p.adapter] ?? []).filter((x: Any) => x.id !== p.id), p];
        return p;
      }
      case "profile_activate": active[args.adapter] = args.id; return null;
      case "output_status": return status(args.device);
      case "lighting_set":
        target[args.device] = args.target;
        setTimeout(() => emit("output-status", status(args.device)), 300);
        return null;
      case "preview_scene": preview[args.device] = args.scene; return null;
      case "preview_pause": paused = args.paused; return null;
      case "lighting_read": return profiles["aula-f75"][0].lighting.hardware;
      // Calibration and Ambient Awareness. The demo has no screen capture; it applies the white
      // balance gains and a straight-line tone curve, roughly, so the swatches and level strip change.
      case "calibration_get": return calibration[args.adapter] ?? { enabled: false, active: null, presets: [] };
      case "calibration_save": calibration[args.adapter] = args.state; return args.state;
      case "calibration_preview": case "lighting_override": case "reference_hide": return null;
      case "reference_show": throw new Error("demo: no reference window in a browser");
      case "reference_pattern": return null;
      case "calibration_correct": {
        const w = args.calibration.white;
        const tone: number[] = args.calibration.tone ?? [0.1, 0.25, 0.5, 0.75, 1];
        const xs = [0, 0.1, 0.25, 0.5, 0.75, 1], ys = [0, ...tone];
        const curve = (x: number) => { for (let i = 0; i < 5; i++) if (x <= xs[i + 1]) return ys[i] + ((ys[i + 1] - ys[i]) * (x - xs[i])) / (xs[i + 1] - xs[i]); return 1; };
        return args.colors.map((c: string) => {
          const g = [w.red, w.green, w.blue].map((x: number) => x * w.intensity);
          return `#${hexv(c).map((v, i) => Math.round(Math.min(255, curve(v / 255) * 255 * g[i])).toString(16).padStart(2, "0")).join("")}`;
        });
      }
      case "adaptive_get": return adaptive[args.adapter] ?? { version: 2, enabled: false, active: null, profiles: [], zone_names: {} };
      case "adaptive_save": adaptive[args.adapter] = args.state; return args.state;
      case "adaptive_preview": adaptPreview[args.device] = args.profile; return null;
      case "adaptive_evaluate": return args.colors.map((c: string) => ({ calibrated: c, compensated: compensate(args.profile, c) }));
      case "lighting_compare": compareMode[args.device] = args.mode; return null;
      case "lighting_zone_test": zoneTest[args.device] = args.test; return null;
      case "lighting_sent": return lastSent[args.device] ?? null;
      case "caps_lock_state": return caps;
      case "caps_indicator_set": settings = { ...settings, caps_indicator: args.caps }; return settings;
      // Screen mapping: the core's map_points in JavaScript, and a synthetic picture (sky, sun,
      // field) instead of a screen capture.
      case "ambient_mapping": {
        const d = devices.find((x) => x.id === args.device);
        const lay = d?.layout;
        if (!lay) throw new Error("The device has no lighting layout.");
        const p = args.params;
        const key = p.display ?? "primary";
        const m = { mode: "full", region: [0, 0, 1, 1], offset: [0, 0], scale: [1, 1], zoom: 1, flip_x: false, flip_y: false, lock_aspect: false, ...(p.mappings?.[key] ?? (p.mode === "region" ? { mode: "custom", region: p.region } : {})) };
        if (m.lock_aspect) m.scale = [m.scale[0], m.scale[0]];
        const W = Math.max(0.1, lay.width), H = Math.max(0.1, lay.height);
        const board = W / H, screen = args.aspect;
        let c: number[];
        if (m.mode === "fit") c = board > screen ? [0.5, 0.5, board / screen, 1] : [0.5, 0.5, 1, screen / board];
        else if (m.mode === "fill") c = board > screen ? [0.5, 0.5, 1, screen / board] : [0.5, 0.5, board / screen, 1];
        else if (m.mode === "custom") { const r = m.region; c = [(r[0] + r[2]) / 2, (r[1] + r[3]) / 2, r[2] - r[0], r[3] - r[1]]; }
        else c = [0.5, 0.5, 1, 1];
        const [cx, cy, w, h] = [c[0] + m.offset[0], c[1] + m.offset[1], (c[2] * m.scale[0]) / m.zoom, (c[3] * m.scale[1]) / m.zoom];
        const clip = [Math.max(0, cx - w / 2), Math.max(0, cy - h / 2), Math.min(1, cx + w / 2), Math.min(1, cy + h / 2)];
        return lay.keys.filter((k) => k.led != null).map((k) => {
          let u = (k.x + k.w / 2) / W, v = (k.y + k.h / 2) / H;
          if (m.flip_x) u = 1 - u;
          if (m.flip_y) v = 1 - v;
          const x = cx + (u - 0.5) * w, y = cy + (v - 0.5) * h;
          const rx = Math.max(0.55 * (k.w / W) * Math.abs(w), 0.6 / 32), ry = Math.max(0.55 * (k.h / H) * Math.abs(h), 0.6 / 18);
          const mapped = x >= -1 / 64 && x <= 1 + 1 / 64 && y >= -1 / 36 && y <= 1 + 1 / 36;
          return { slot: k.led, x, y, rx, ry, mapped, clip };
        });
      }
      case "ambient_snapshot": {
        const cols = 32, rows = 18, cells: string[] = [];
        const sun = 0.2 + 0.6 * ((t * 0.02) % 1);
        for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) {
          const u = (x + 0.5) / cols, v = (y + 0.5) / rows;
          let c: number[];
          if (v > 0.68) c = [30 + 40 * u, 140 - 60 * v, 40];
          else c = [40 + 120 * v, 90 + 120 * v, 230 - 60 * v];
          const ds = Math.hypot((u - sun) * 1.8, v - 0.35);
          if (ds < 0.14) c = [255, 220, 120];
          if (u > 0.82 && v < 0.2) c = [255, 255, 255];
          cells.push(`#${c.map((n) => Math.round(n).toString(16).padStart(2, "0")).join("")}`);
        }
        return { cols, rows, aspect: 2560 / 1600, content_rect: [0, 0, 1, 1], cells };
      }
      case "displays_list": return [
        { id: "\\\\.\\DISPLAY1", name: "Demo laptop panel", width: 2560, height: 1600, x: 0, y: 0, primary: true, hdr: false, sdr_white_nits: 80 },
        { id: "\\\\.\\DISPLAY2", name: "Demo external display", width: 3840, height: 2160, x: 2560, y: 0, primary: false, hdr: true, sdr_white_nits: 240 },
      ];
      case "ambient_status": return [];
      // Demo only: a slowly changing stand-in, so the live view can be reviewed without a screen capture.
      case "ambient_mono_status": {
        const cov = 0.5 + 0.45 * Math.sin(t * 0.4);
        const lvl = cov <= 0.01 ? 0 : Math.max(1, Math.min(3, Math.round(cov * 3)));
        return { coverage: cov, luminance: 0.3 + cov * 0.5, target: cov, logical: cov, requested: cov, level: lvl, levels: 4, hardware: lvl };
      }
      case "desk_list": return desks;
      case "desk_save": { const d = { ...args.desk, id: args.desk.id || `d${Date.now().toString(36)}` }; desks = [...desks.filter((x) => x.id !== d.id), d]; return d; }
      case "desk_delete": desks = desks.filter((x) => x.id !== args.id); return null;
      default: return peripherals(cmd, args);
    }
  }, { shouldMockEvents: true });
}
