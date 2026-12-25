// Development only: a stand-in for src-tauri/src/peripherals.rs in the browser demo. `?ask` adds
// the "same device?" question (`?ask=2` with two candidates), `?plate=two|six|twelve` the plate.
import { emit } from "@tauri-apps/api/event";
import type { DeviceInfo } from "../types";
import mice from "./mice.generated.json";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Any = any;

export function installPeripherals(devices: DeviceInfo[]) {
  const q = new URLSearchParams(location.search);
  const model = (d: DeviceInfo) => (mice as Any[]).find((m) => m.id === (d.definition ?? d.adapter));
  const store: Record<string, Any> = {};
  const later = new Set<string>();
  const now = Math.floor(Date.now() / 1000);
  let n = 1;
  devices.forEach((d, i) => {
    d.physical = `demo-${i}`;
    d.capabilities.pages = [...d.capabilities.pages, { id: "connections", label: "CONNECTIONS" }];
    const m = model(d);
    if (!m) return;
    const on = m.evidence[d.connection] ?? "unsupported";
    const pages = d.capabilities.pages.filter((p) => p.id !== "customize");
    const f = (id: string, page: string, label: string) => d.capabilities.features.push({ id, page, label, support: "not_verified", note: "Demo" } as Any);
    if (m.best !== "unsupported") { pages.unshift({ id: "customize", label: "CUSTOMIZE" }); f("keys.remap", "customize", "Button assignment"); }
    const need = (id: string, label: string) => { if (!pages.some((p) => p.id === id)) pages.splice(pages.length - 1, 0, { id, label }); };
    if (m.settings.includes("dpi_stages")) { f("performance.dpi_stages", "performance", "Sensitivity stages"); need("performance", "PERFORMANCE"); }
    if (m.settings.includes("sleep")) { f("power.sleep", "power", "Sleep timer"); need("power", "POWER"); }
    d.capabilities.pages = pages;
    const base: Any = { standard: {}, secondary: {} };
    m.controls.forEach((c: Any) => { if (c.factory) { base.standard[c.id] = c.factory; base.secondary[c.id] = c.factory; } });
    store[d.id] = {
      uuid: d.physical, model: m.id, controls: m.controls, panels: m.panels, live_only: m.live_only, note: m.note, sources: m.sources, evidence: on, best: m.best, experimental: false, blocked: null,
      max_dpi: 20000, rates: [1000, 500, 125], profiles: [{ id: "p1", name: "Everyday", layers: { standard: { 64: { type: "key", mods: 1, usage: 6 }, 65: { type: "launch", path: "C:\\Tools\\notes.exe", args: "" } } }, apps: [] }],
      active: "p1", applied: "p1", is_applied: true, onboard: false, base, base_read: true, panel_detected: m.panels ? q.get("plate") ?? "twelve" : null, panel_chosen: null, trial: null, error: null,
      settings: Object.fromEntries(m.settings.map((s: string) => [s, on])), settings_now: { stages: { active: 1, dpi: [[400, 400], [800, 800], [1600, 1600]] }, polling: 1000, sleep: 300, low_battery: 15 }, wanted: {}, waiting: [], settings_error: null,
    };
  });
  const phys: Any[] = devices.map((d) => ({ uuid: d.physical, model: d.definition ?? d.adapter, kind: d.kind, product: d.name, title: d.name, present: [`k-${d.id}`], others: [], links: [{ key: `k-${d.id}`, connection: d.connection, vid: d.vid, pid: d.pid, first_seen: now - 9e6, last_seen: now, by: "first" }] }));
  const naga = phys.find((p) => p.model === "razer-naga-pro");
  let questions: Any[] = [];
  let history: Any[] = [];
  if (naga && q.has("ask")) {
    const c = (uuid: string, name: string, connections: string[], present: boolean) => ({ uuid, name, model: naga.model, connections, last_seen: now - 86400 * 3, present });
    questions = [{ id: "bt", key: "k-bt", uuid: "demo-bt", name: "Razer Naga Pro", model: naga.model, connection: "bluetooth", vid: 0x068e, pid: 0x0092, candidates: [c(naga.uuid, naga.title, ["wired", "receiver"], true), ...(q.get("ask") === "2" ? [c("demo-x", "Naga in the office", ["receiver"], false)] : [])] }];
  }
  if (naga) naga.others = [{ uuid: "demo-y", name: "Razer Naga Pro", model: naga.model, connections: ["bluetooth"], last_seen: now - 86400, present: false }];
  const changed = () => void emit("peripherals");
  const say = () => ({ devices: phys, questions: questions.filter((x) => !later.has(x.key)), open: questions.length, history });
  const blocked = (s: Any) => (s.evidence === "experimental" && !s.experimental ? "The button commands of this model are not confirmed yet. Allow them first to try." : null);

  return (cmd: string, a: Any): Any => {
    const s = a?.device ? store[a.device] : null;
    const wait = <T,>(f: () => T) => new Promise<T>((r) => setTimeout(() => { const v = f(); changed(); r(v); }, 250));
    switch (cmd) {
      case "peripheral_state": if (!s) throw new Error("Buttons cannot be assigned on this device."); return structuredClone({ ...s, blocked: blocked(s) });
      case "peripheral_read": return wait(() => null);
      case "peripheral_plate": return s.panel_detected;
      case "buttons_save": { const p = { ...a.profile, id: a.profile.id || `p${++n}` }; s.profiles = [...s.profiles.filter((x: Any) => x.id !== p.id), p]; return p; }
      case "buttons_duplicate": return wait(() => { const p = s.profiles.find((x: Any) => x.id === a.id); const c = { ...p, id: `p${++n}`, name: `${p.name} copy` }; s.profiles.push(c); return c; });
      case "buttons_delete": return wait(() => { s.profiles = s.profiles.filter((x: Any) => x.id !== a.id); if (s.active === a.id) s.active = s.applied = null; return null; });
      case "buttons_activate": return wait(() => {
        const left = s.profiles.find((x: Any) => x.id === a.id)?.layers?.standard?.[1];
        const trial = !!left && !(left.type === "mouse" && left.button === "left");
        s.trial = trial ? { seconds: 15, profile: a.id } : null;
        if (!trial) s.active = a.id;
        s.applied = a.id;
        return { report: { written: 2, unchanged: 1, missing: [] }, cautions: [], trial };
      });
      case "buttons_keep": return wait(() => { s.active = s.trial.profile; s.trial = null; return null; });
      case "buttons_revert": return wait(() => { s.trial = null; s.applied = s.active; return null; });
      case "buttons_restore": return wait(() => { s.active = s.applied = null; return null; });
      case "buttons_panel": return wait(() => { s.panel_chosen = a.panel; return null; });
      case "buttons_onboard": return wait(() => { s.onboard = a.on; return null; });
      case "buttons_experimental": return wait(() => { Object.values(store).forEach((x) => { if (x.model === a.model) x.experimental = a.on; }); return null; });
      case "peripheral_settings_save": return wait(() => { s.wanted = a.wanted; const { only, ...all } = a.wanted; const d = devices.find((x) => x.id === a.device)!; s.settings_now = { ...s.settings_now, ...all, ...only?.[d.connection] }; return null; });
      case "identity_state": return structuredClone(say());
      case "identity_later": later.add(a.key); changed(); return null;
      case "identity_change": return wait(() => {
        const c = a.change;
        if (c.op === "rename") { const p = phys.find((x) => x.uuid === c.uuid); p.name = c.name || undefined; p.title = c.name || p.product; devices.filter((d) => d.physical === c.uuid).forEach((d) => { d.name = p.title; }); void emit("devices", devices); }
        if (c.op === "link" && naga) { naga.links.push({ key: "k-bt", connection: "bluetooth", vid: 0x068e, pid: 0x92, first_seen: now, last_seen: now, by: "owner" }); history = [{ id: "h1", time: now, change: "link", text: `Bluetooth linked to ${naga.title}` }]; questions = []; }
        if (c.op === "reject") questions = [];
        if (c.op === "unlink" || c.op === "forget") phys.forEach((p) => { p.links = p.links.filter((l: Any) => l.key !== c.key); });
        if (c.op === "merge" && naga) { naga.others = []; history = [{ id: "h2", time: now, change: "merge", text: "Razer Naga Pro merged into Razer Naga Pro" }, ...history]; }
        if (c.op === "undo") history = history.filter((h) => h.id !== c.id);
        return structuredClone(say());
      });
      default: return null;
    }
  };
}
