// ADAPTIVE HARDWARE CALIBRATION card, under Color calibration on the mouse's Lighting page.
// It works around LEDs that misbehave above some brightness (the Naga Pro owner's side panel turns
// red when bright colours exceed a threshold) by capping the brightness per colour, but only on
// the lighting zones the owner explicitly selects. Every other zone skips this stage entirely and
// keeps its colours, its brightness and its standard colour calibration.
//
// * Zones are the protocol's LED slots. The mouse does not report what they are, so they are
//   shown by hardware identifier ("LED 2") until the owner identifies and names them
//   (Identify lighting zones lights one LED at a time).
// * Profiles belong to a physical side panel (the mouse cannot report which panel is fitted).
//   Each profile holds an independent calibration per selected zone.
// * Nothing is compensated by default. Data migrated from the earlier build waits for an explicit
//   zone assignment before it applies again.
import { Collapse } from "../components/Motion";
import { isNaga } from "../devices/DeviceCanvas";
import { useCallback, useEffect, useRef, useState } from "react";
import { Card } from "../components/Blocks";
import { BubbleSlider, Button, Segmented, Select, Toggle } from "../components/Controls";
import { ColorDropdown } from "../components/ColorPicker";
import { ChevronDown, More, Plus, Reset, Trash } from "../components/Icons";
import { Popover, usePopover } from "../components/Popover";
import { DeviceCanvas } from "../devices/DeviceCanvas";
import {
  adaptiveApi, defaultPoints, hexHsv, hsvHex, MAX_MARGIN, newAdaptiveProfile, newPanel, newZone, NEUTRAL_SAT, resetPoint, withZone, zoneLimits, zoneUnit,
  type AdaptivePoint, type AdaptiveProfile, type AdaptiveState, type CompareMode, type SidePanelProfile, type ZoneCalibration,
} from "./adaptive";
import { AdaptiveCurve, useAdaptiveCurve } from "./AdaptiveCurve";
import { AdaptiveWizard } from "./AdaptiveWizard";
import { IdentifyZones } from "./IdentifyZones";
import { Modal, NameDialog } from "./ProfileBar";
import { useLighting } from "./state";
import { newId } from "./api";

const EMPTY: AdaptiveState = { version: 2, enabled: false, active: null, profiles: [], zone_names: {} };

export const COMPARE: { id: CompareMode; label: string; title: string }[] = [
  { id: "original", label: "Original", title: "The compensated zone shows the effect's colours with no correction at all" },
  { id: "calibrated", label: "Calibration", title: "The compensated zone shows your colour calibration only" },
  { id: "adaptive", label: "Adaptive", title: "Calibration plus adaptive hardware compensation (normal)" },
];

export interface Zone {
  /** LED slot (hardware index in the mouse's frame). */
  slot: number;
  /** Hardware identifier, e.g. "LED 2". */
  hw: string;
  /** Where the device drawing places this LED (from the layout, not from the mouse). */
  layoutLabel: string;
  /** The owner's name after identifying it physically. */
  name: string | null;
}

/** The device's lighting zones by hardware slot; names only come from the owner. */
export function useZones(names: Record<string, string> = {}): Zone[] {
  const L = useLighting();
  const seen = new Set<number>();
  const out: Zone[] = [];
  for (const k of L.device.layout?.keys ?? []) {
    if (k.led == null || seen.has(k.led)) continue;
    seen.add(k.led);
    out.push({ slot: k.led, hw: `LED ${k.led}`, layoutLabel: k.label || k.id, name: names[String(k.led)]?.trim() || null });
  }
  return out.sort((a, b) => a.slot - b.slot);
}

export const zoneTitle = (z: Zone) => (z.name ? `${z.name} (${z.hw})` : z.hw);

const STATUS_LABEL = { untested: "Not tested", working: "Confirmed working", faulty: "Marked faulty" } as const;

export function AdaptiveCard() {
  const L = useLighting();
  // The Naga Pro's profiles follow its swappable side panels; other devices keep plain profiles.
  const naga = isNaga(L.device);
  const profileNoun = naga ? "side panel profile" : "calibration profile";
  const [state, setState] = useState<AdaptiveState>(EMPTY);
  const zones = useZones(state.zone_names);
  const [loaded, setLoaded] = useState(false);
  const [compare, setCompare] = useState<CompareMode>("adaptive");
  const [open, setOpen] = useState<string | null>(null);
  const [sel, setSel] = useState<number | null>(null);
  const [wizard, setWizard] = useState(false);
  const [identify, setIdentify] = useState(false);
  const [dialog, setDialog] = useState<null | "new" | "rename" | "delete" | "reset" | "zname" | "discard">(null);
  const [adding, setAdding] = useState<string>("#ff00a0");
  const menu = usePopover();

  useEffect(() => {
    if (!L.backend) return;
    adaptiveApi.get(L.adapter).then((s) => { setState({ ...EMPTY, ...s, zone_names: s.zone_names ?? {} }); setLoaded(true); })
      .catch((e) => L.setMessage({ tone: "warn", text: `Adaptive calibration could not be loaded: ${e.message ?? e}` }));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [L.backend, L.adapter]);

  // Comparison is a way of looking, not a setting: leaving the page returns to normal output.
  // It changes only the compensated zones; the others keep their normal output.
  const device = L.device.id;
  useEffect(() => {
    if (!L.backend) return;
    adaptiveApi.compare(device, compare).catch(() => {});
  }, [compare, device, L.backend]);
  useEffect(() => () => { if (L.backend) adaptiveApi.compare(device, "adaptive").catch(() => {}); }, [device, L.backend]);

  // Edits are saved automatically, at most a few times a second.
  const pending = useRef<AdaptiveState | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const flush = useCallback(async () => {
    window.clearTimeout(timer.current);
    const next = pending.current;
    pending.current = null;
    if (!next) return null;
    try {
      const s = await adaptiveApi.save(L.adapter, next);
      if (!pending.current) setState({ ...EMPTY, ...s, zone_names: s.zone_names ?? {} });
      return s;
    } catch (e) {
      L.setMessage({ tone: "warn", text: `Not saved: ${e instanceof Error ? e.message : String(e)}` });
      return null;
    }
  }, [L]);
  useEffect(() => () => { void flush(); }, [flush]);
  const update = (next: AdaptiveState, now = false, note?: string) => {
    setState(next);
    pending.current = next;
    window.clearTimeout(timer.current);
    if (now) flush().then((s) => s && note && L.setMessage({ tone: "ok", text: note }));
    else timer.current = window.setTimeout(flush, 350);
  };

  const active = state.profiles.find((p) => p.id === state.active) ?? null;
  const zoneCal = active && sel != null ? active.zones.find((z) => z.slot === sel) ?? null : null;
  const unit: AdaptiveProfile | null = zoneCal ? zoneUnit(zoneCal) : null;
  const curve = useAdaptiveCurve(L.adapter, unit, L.backend);
  const title = (slot: number) => { const z = zones.find((x) => x.slot === slot); return z ? zoneTitle(z) : `LED ${slot}`; };
  const list = (slots: number[]) => slots.map(title).join(", ");

  const setPanel = (p: SidePanelProfile, now = false, note?: string) =>
    update({ ...state, profiles: state.profiles.map((x) => (x.id === p.id ? p : x)) }, now, note);
  const setZone = (z: ZoneCalibration, now = false, note?: string) => active && setPanel(withZone(active, z), now, note);
  const setPoint = (pt: AdaptivePoint) => zoneCal && setZone({ ...zoneCal, points: zoneCal.points.map((x) => (x.id === pt.id ? pt : x)) });

  const compensated = active?.zones.filter((z) => z.enabled) ?? [];
  let status: string;
  if (!L.backend) status = "The Peripheral Studio core is not running.";
  else if (!state.profiles.length) status = "Not set up: no zone is compensated. Use this if one zone shows wrong colours above some brightness.";
  else if (!active) status = `No ${profileNoun} selected. Every zone shows its colours unchanged.`;
  else if (!state.enabled) status = `Off. “${active.name}” is kept but not applied; every zone shows its colours unchanged.`;
  else if (!compensated.length) status = `“${active.name}”: no zone is selected for compensation, so every zone shows its colours unchanged.`;
  else status = `“${active.name}” compensates ${list(compensated.map((z) => z.slot))}${compensated.some((z) => !zoneLimits(z)) ? " (some colours not limited yet)" : ""}. Every other zone is unchanged.`;

  const item = (label: string, run: () => void, disabled = false) => (
    <button className="menu-item" disabled={disabled} onClick={() => { menu.setOpen(false); run(); }}>{label}</button>
  );
  const create = (name: string) => {
    const p = newPanel(newId(), name);
    update({ ...state, profiles: [...state.profiles, p], active: p.id, enabled: true }, true, `Side panel profile “${name}” created. Select a zone to compensate.`);
  };
  /** Compensation on or off for the selected zone (off keeps its calibration). */
  const toggleZone = (on: boolean) => {
    if (sel == null) return;
    if (!active) {
      const p = withZone(newPanel(newId(), `Side panel ${state.profiles.length + 1}`), newZone(sel));
      update({ ...state, profiles: [...state.profiles, p], active: p.id, enabled: true }, true, `Compensation on for ${title(sel)} only.`);
      return;
    }
    const z = zoneCal ?? newZone(sel);
    const next = withZone(active, { ...z, enabled: on });
    update({ ...state, enabled: on ? true : state.enabled, profiles: state.profiles.map((x) => (x.id === active.id ? next : x)) }, true,
      on ? `Compensation on for ${title(sel)} only. Other zones are unchanged.` : `Compensation off for ${title(sel)}; its calibration is kept.`);
  };
  const assignPending = (slot: number) => {
    if (!active?.pending) return;
    const pend = active.pending;
    const next: SidePanelProfile = { ...withZone(active, { slot, enabled: true, margin: pend.margin, points: pend.points }), pending: null };
    setSel(slot);
    update({ ...state, profiles: state.profiles.map((x) => (x.id === active.id ? next : x)) }, true, `Earlier calibration assigned to ${title(slot)} only.`);
  };
  const addPoint = () => {
    if (!zoneCal) return;
    const [h, s] = hexHsv(adding);
    const pt: AdaptivePoint = { id: newId(), name: `Custom ${Math.round(h)}°`, hue: h, saturation: s < NEUTRAL_SAT ? 0 : s, max: 1, channels: [1, 1, 1], status: "untested", builtin: false };
    setZone({ ...zoneCal, points: [...zoneCal.points, pt] }, true);
    setOpen(pt.id);
  };
  const setName = (slot: number, name: string) => {
    const names = { ...state.zone_names };
    if (name.trim()) names[String(slot)] = name.trim(); else delete names[String(slot)];
    update({ ...state, zone_names: names }, true);
  };

  // Preview drawing: selected zone bright, compensated zones grey, others dark.
  const nSlots = L.device.layout?.led_slots ?? zones.length;
  const canvasColors = Array.from({ length: nSlots }, (_, i) =>
    i === sel ? "#f2f2f2" : compensated.some((z) => z.slot === i) && state.enabled ? "#808080" : "#262626");
  const zoneState = (slot: number) => {
    const z = active?.zones.find((x) => x.slot === slot);
    if (!z) return "Not compensated";
    if (!z.enabled) return "Compensation off";
    return state.enabled ? "Compensated" : "Compensated (calibration off)";
  };
  const tested = zoneCal?.points.filter((p) => p.status !== "untested").length ?? 0;
  const ready = L.backend && loaded;
  // Zones the stored settings compensate besides the one being calibrated (wizard preview).
  const base = state.enabled && active ? active.zones.filter((z) => z.enabled) : [];

  return (
    <Card title="Adaptive hardware calibration" className="adcard"
      help="For one zone whose LEDs show the wrong colour above some brightness. Each colour gets the highest brightness you confirmed works, colours in between are interpolated, and only the zones you select are affected. It never makes anything brighter, and it is separate from Color calibration."
      extra={<Toggle checked={state.enabled && !!active} disabled={!ready || !active}
        onChange={(on) => update({ ...state, enabled: on }, true, on ? `Adaptive calibration “${active?.name}” on.` : "Adaptive calibration off: every zone shows its colours unchanged.")} />}>
      <p className="card-desc">{status}</p>

      <div className="prop">
        <span className="prop-label">{naga ? "Side panel profile" : "Calibration profile"}</span>
        <div className="row">
          <Select value={state.active ?? ""} width={240} disabled={!ready || !state.profiles.length}
            options={[{ value: "", label: state.profiles.length ? "None (no compensation)" : "No profiles yet" }, ...state.profiles.map((p) => ({ value: p.id, label: p.name }))]}
            onChange={(id) => update({ ...state, active: id || null, enabled: id ? true : state.enabled }, true)} />
          <button className="iconbtn" ref={menu.ref} aria-label="Profile actions" disabled={!ready} onClick={() => menu.setOpen(!menu.open)} aria-haspopup="menu" aria-expanded={menu.open}><More /></button>
          {menu.open && (
            <Popover anchor={menu.ref} onClose={menu.close} role="menu" width={220}>
              {item(`New ${profileNoun}…`, () => setDialog("new"))}
              {item("Rename…", () => setDialog("rename"), !active)}
              {item("Duplicate", () => {
                if (!active) return;
                const copy = { ...active, id: newId(), modified: 0, name: `${active.name} copy` };
                update({ ...state, profiles: [...state.profiles, copy], active: copy.id }, true, `Duplicated “${active.name}”.`);
              }, !active)}
              {item("Delete…", () => setDialog("delete"), !active)}
            </Popover>
          )}
        </div>
        <span className="prop-hint">{naga
          ? "The mouse cannot tell which side panel is fitted. Keep one profile per panel and pick it here after swapping. Each profile keeps its own settings per zone."
          : "Each profile keeps its own settings per zone, for this model only. Nothing is compensated until you select a zone."}</span>
      </div>

      {active?.pending && (
        <div className="adpending" role="note">
          <p><strong>Calibration kept from the earlier version.</strong> It used to apply to {list(active.pending.former_zones) || "no zone"} without asking which zone is faulty. It is not applied anywhere until you assign it to one zone.</p>
          <div className="row wrap">
            {zones.map((z) => <Button key={z.slot} disabled={!ready || active.zones.some((x) => x.slot === z.slot)} onClick={() => assignPending(z.slot)}>Assign to {zoneTitle(z)}</Button>)}
            <Button disabled={!ready} onClick={() => setDialog("discard")}>Discard</Button>
          </div>
        </div>
      )}

      <div className="prop">
        <span className="prop-label">Lighting zones</span>
        <div className="adzones">
          <div className="adzones-device">
            <DeviceCanvas device={L.device} colors={canvasColors} width="100%" tint={0.28} mode="select"
              outlined={new Set(sel == null ? [] : [sel])} onSelect={(slots) => { setSel(slots[0] ?? null); setOpen(null); }} />
          </div>
          <div className="adzones-list" role="radiogroup" aria-label="Lighting zone to calibrate">
            {zones.map((z) => (
              <button key={z.slot} type="button" role="radio" aria-checked={sel === z.slot} className={`adzone${sel === z.slot ? " on" : ""}`}
                onClick={() => { setSel(sel === z.slot ? null : z.slot); setOpen(null); }}>
                <span className="adzone-name">{z.name ?? z.hw}</span>
                <span className="muted small">{z.name ? `${z.hw} · ` : ""}{zoneState(z.slot)}</span>
              </button>
            ))}
          </div>
        </div>
        <div className="row wrap">
          <Button disabled={!ready || !zones.length} onClick={() => setIdentify(true)}>Identify lighting zones</Button>
          <Button disabled={sel == null} onClick={() => { setSel(null); setOpen(null); }}>Clear zone selection</Button>
        </div>
        <span className="prop-hint">No zone is compensated until you select it and switch compensation on for it. The mouse does not report what each LED is: identify them to see which part lights up, and name them.</span>
      </div>

      {sel != null && (
        <div className="adsel">
          <div className="adsel-head">
            <span className="prop-label">Selected zone</span>
            <span className="adsel-name">{title(sel)}</span>
            <button type="button" className="btn" disabled={!ready} onClick={() => setDialog("zname")}>Rename</button>
          </div>
          <div className="adsel-toggle">
            <span>Adaptive compensation for this zone</span>
            <Toggle checked={!!zoneCal?.enabled} disabled={!ready} onChange={toggleZone} />
          </div>
          {zoneCal ? (
            <>
              <div className="prop">
                <span className="prop-label">Brightness limit by colour</span>
                <AdaptiveCurve profile={unit!} curve={curve} compact onPoint={(id) => setOpen(open === id ? null : id)} selectedPoint={open} />
              </div>
              <div className="prop">
                <span className="prop-label">Compare output</span>
                <Segmented items={COMPARE} value={compare} onChange={setCompare} />
                <span className={`prop-hint${compare !== "adaptive" ? " warn-text" : ""}`}>{compare !== "adaptive"
                  ? "Comparison only, on the compensated zones: the other zones keep their normal output, and everything returns to normal when you leave this page."
                  : "Switch to compare this zone with and without compensation."}</span>
              </div>
              <div className="adpoints" role="list">
                {zoneCal.points.map((pt) => (
                  <PointRow key={pt.id} pt={pt} open={open === pt.id} onToggle={() => setOpen(open === pt.id ? null : pt.id)}
                    onChange={setPoint}
                    onReset={() => setPoint(resetPoint(pt))}
                    onDelete={pt.builtin ? undefined : () => setZone({ ...zoneCal, points: zoneCal.points.filter((x) => x.id !== pt.id) }, true)} />
                ))}
              </div>
              <div className="row wrap adadd">
                <ColorDropdown value={adding} onChange={setAdding} label="Custom point colour" />
                <Button onClick={addPoint} title="Adds a calibration point at this colour's hue and saturation"><Plus size={14} /> Add point</Button>
              </div>
              <div className="prop">
                <span className="prop-label">Safety margin</span>
                <BubbleSlider value={Math.round(zoneCal.margin * 100)} min={0} max={Math.round(MAX_MARGIN * 100)}
                  onChange={(v) => setZone({ ...zoneCal, margin: v / 100 })} format={(v) => `${v}%`} />
                <span className="prop-hint">Lowers every limit of this zone a little further, for LEDs that fail at slightly different levels from day to day.</span>
              </div>
              <p className="muted small">{tested} of {zoneCal.points.length} colours of this zone tested by you. Peripheral Studio cannot see the LEDs, so only your confirmation marks a colour as working.</p>
            </>
          ) : (
            <p className="muted small">{title(sel)} is not compensated: it shows every effect unchanged. Run the calibration test to find its limits, or switch compensation on to set them by hand.</p>
          )}
          <div className="row wrap">
            <Button primary disabled={!ready} onClick={() => setWizard(true)}>Run calibration test</Button>
            <Button disabled={!ready || !zoneCal} onClick={() => setDialog("reset")}>Reset selected zone calibration</Button>
          </div>
        </div>
      )}

      {dialog === "new" && <NameDialog title={naga ? "New side panel profile" : "New calibration profile"} initial={`${naga ? "Side panel" : "Profile"} ${state.profiles.length + 1}`} onClose={() => setDialog(null)} onDone={create} />}
      {dialog === "rename" && active && (
        <NameDialog title="Rename profile" initial={active.name} onClose={() => setDialog(null)} onDone={(name) => setPanel({ ...active, name }, true)} />
      )}
      {dialog === "zname" && sel != null && (
        <NameDialog title={`Name LED ${sel}`} initial={state.zone_names[String(sel)] ?? ""} onClose={() => setDialog(null)} onDone={(name) => setName(sel, name)} />
      )}
      {dialog === "reset" && zoneCal && sel != null && (
        <Modal title="Reset zone calibration" onClose={() => setDialog(null)}>
          <p className="muted">Reset every colour of {title(sel)} in “{active?.name}” to full brightness and not tested, and remove its custom points? Other zones and profiles are not changed.</p>
          <div className="modal-actions">
            <Button onClick={() => setDialog(null)}>Cancel</Button>
            <Button primary onClick={() => { setZone({ ...zoneCal, margin: 0, points: defaultPoints() }, true, `${title(sel)} reset.`); setDialog(null); }}>Reset</Button>
          </div>
        </Modal>
      )}
      {dialog === "discard" && active?.pending && (
        <Modal title="Discard earlier calibration" onClose={() => setDialog(null)}>
          <p className="muted">Discard the calibration kept from the earlier version of “{active.name}”? A copy of the original file stays next to the profiles (razer-naga-pro.adaptive.v1-backup.json).</p>
          <div className="modal-actions">
            <Button onClick={() => setDialog(null)}>Cancel</Button>
            <Button primary onClick={() => { setPanel({ ...active, pending: null }, true, "Earlier calibration discarded."); setDialog(null); }}>Discard</Button>
          </div>
        </Modal>
      )}
      {dialog === "delete" && active && (
        <Modal title="Delete profile" onClose={() => setDialog(null)}>
          <p className="muted">Delete “{active.name}” and the calibration of every zone in it? Those zones go back to their unchanged colours.</p>
          <div className="modal-actions">
            <Button onClick={() => setDialog(null)}>Cancel</Button>
            <Button primary onClick={() => {
              update({ ...state, active: null, enabled: false, profiles: state.profiles.filter((p) => p.id !== active.id) }, true, `Profile “${active.name}” deleted.`);
              setDialog(null);
            }}>Delete</Button>
          </div>
        </Modal>
      )}
      {identify && (
        <IdentifyZones zones={zones} onName={setName} onClose={() => setIdentify(false)}
          onSelect={(slot) => { setSel(slot); setOpen(null); }} />
      )}
      {wizard && sel != null && (
        <AdaptiveWizard zones={zones} base={base}
          start={zoneCal ? { ...zoneUnit(zoneCal), name: active?.name ?? "" } : { ...newAdaptiveProfile(active?.name ?? `Side panel ${state.profiles.length + 1}`, [sel]), id: "" }}
          onClose={() => setWizard(false)}
          onSave={async (u) => {
            const slot = u.zones[0];
            if (slot == null) return false;
            const prevZone = active?.zones.find((z) => z.slot === slot);
            const panel = active ?? newPanel(newId(), u.name.trim() || `Side panel ${state.profiles.length + 1}`);
            const p = withZone({ ...panel, name: u.name.trim() || panel.name }, { slot, enabled: prevZone?.enabled ?? true, margin: u.margin, points: u.points });
            const exists = state.profiles.some((x) => x.id === p.id);
            const next = { ...state, enabled: true, active: p.id, profiles: exists ? state.profiles.map((x) => (x.id === p.id ? p : x)) : [...state.profiles, p] };
            setState(next);
            pending.current = next;
            setSel(slot);
            const s = await flush();
            if (s) L.setMessage({ tone: "ok", text: `“${p.name}” saved: ${title(slot)} compensated. Other zones are unchanged.` });
            return !!s;
          }} />
      )}
    </Card>
  );
}

function PointRow({ pt, open, onToggle, onChange, onReset, onDelete }: {
  pt: AdaptivePoint;
  open: boolean;
  onToggle: () => void;
  onChange: (p: AdaptivePoint) => void;
  onReset: () => void;
  onDelete?: () => void;
}) {
  const neutral = pt.saturation < NEUTRAL_SAT;
  const ch = (i: number, v: number) => onChange({ ...pt, channels: pt.channels.map((c, j) => (j === i ? v : c)) as AdaptivePoint["channels"] });
  return (
    <div className={`adpoint${open ? " open" : ""}`} role="listitem">
      <button type="button" className="adpoint-head" onClick={onToggle} aria-expanded={open}>
        <span className="adpoint-sw" style={{ background: hsvHex(pt.hue, pt.saturation, 1) }} />
        <span className="adpoint-name">{pt.name}</span>
        <span className={`adpoint-status ${pt.status}`}>{STATUS_LABEL[pt.status]}</span>
        <span className="adpoint-max">{Math.round(pt.max * 100)}%</span>
        <ChevronDown size={14} />
      </button>
      <Collapse open={open}>
        <div className="adpoint-body">
          <span className="prop-label">Highest stable brightness</span>
          <BubbleSlider value={Math.round(pt.max * 100)} min={0} max={100} onChange={(v) => onChange({ ...pt, max: v / 100 })} format={(v) => `${v}%`} />
          <span className="prop-label">Channel levels</span>
          {(["Red", "Green", "Blue"] as const).map((n, i) => (
            <div key={n} className="adchan">
              <span className="adchan-label">{n}</span>
              <BubbleSlider value={Math.round(pt.channels[i] * 100)} min={0} max={100} onChange={(v) => ch(i, v / 100)} format={(v) => `${v}%`} />
            </div>
          ))}
          <span className="prop-hint">{neutral ? "Applies to white and greys." : `Applies at ${Math.round(pt.hue)}° and blends smoothly into neighbouring colours.`}</span>
          <div className="row wrap">
            <button className="btn" onClick={onReset}><Reset size={14} /> Reset colour</button>
            {onDelete && <button className="btn" onClick={onDelete}><Trash size={14} /> Remove point</button>}
          </div>
        </div>
      </Collapse>
    </div>
  );
}
