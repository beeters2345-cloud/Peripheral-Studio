// ADAPTIVE HARDWARE CALIBRATION card, under Color calibration on the mouse's Lighting page.
// It works around LEDs that misbehave above some brightness (the Naga Pro owner's third side
// panel turns red when bright colours exceed a threshold) by capping the brightness of the
// affected zone per colour. It applies last, after calibration and the brightness setting, to
// every effect, and only ever lowers brightness. Profiles belong to a physical side panel, so a
// swapped panel gets its own; the mouse cannot report which one is fitted.
import { useCallback, useEffect, useRef, useState } from "react";
import { Card } from "../components/Blocks";
import { BubbleSlider, Button, Segmented, Select, Toggle } from "../components/Controls";
import { ColorDropdown } from "../components/ColorPicker";
import { ChevronDown, More, Plus, Reset, Trash } from "../components/Icons";
import { Popover, usePopover } from "../components/Popover";
import {
  adaptiveApi, hexHsv, hsvHex, MAX_MARGIN, newAdaptiveProfile, NEUTRAL_SAT, resetPoint,
  type AdaptivePoint, type AdaptiveProfile, type AdaptiveState, type CompareMode,
} from "./adaptive";
import { AdaptiveCurve, useAdaptiveCurve } from "./AdaptiveCurve";
import { AdaptiveWizard } from "./AdaptiveWizard";
import { Modal, NameDialog } from "./ProfileBar";
import { useLighting } from "./state";
import { newId } from "./api";

const EMPTY: AdaptiveState = { enabled: false, active: null, profiles: [] };

export const COMPARE: { id: CompareMode; label: string; title: string }[] = [
  { id: "original", label: "Original", title: "The effect's colours with no correction at all" },
  { id: "calibrated", label: "Calibration", title: "Your colour calibration only" },
  { id: "adaptive", label: "Adaptive", title: "Calibration plus adaptive hardware compensation (normal)" },
];

/** LED zones of the device, as the layout names them. */
export function useZones() {
  const L = useLighting();
  return (L.device.layout?.keys ?? []).filter((k) => k.led != null).map((k) => ({ slot: k.led!, label: k.label || k.id, id: k.id }));
}

/** The side panel's zone, the usual one to calibrate. */
export function defaultZone(zones: { slot: number; id: string }[]) {
  return zones.find((z) => z.id === "side")?.slot ?? zones[zones.length - 1]?.slot ?? 0;
}

const STATUS_LABEL = { untested: "Not tested", working: "Confirmed working", faulty: "Marked faulty" } as const;

export function AdaptiveCard() {
  const L = useLighting();
  const zones = useZones();
  const [state, setState] = useState<AdaptiveState>(EMPTY);
  const [loaded, setLoaded] = useState(false);
  const [compare, setCompare] = useState<CompareMode>("adaptive");
  const [open, setOpen] = useState<string | null>(null);
  const [wizard, setWizard] = useState(false);
  const [dialog, setDialog] = useState<null | "new" | "rename" | "delete" | "reset">(null);
  const [adding, setAdding] = useState<string>("#ff00a0");
  const menu = usePopover();

  useEffect(() => {
    if (!L.backend) return;
    adaptiveApi.get(L.adapter).then((s) => { setState(s); setLoaded(true); })
      .catch((e) => L.setMessage({ tone: "warn", text: `Adaptive calibration could not be loaded: ${e.message ?? e}` }));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [L.backend, L.adapter]);

  // Comparison is a way of looking, not a setting: leaving the page returns to normal output.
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
      if (!pending.current) setState(s);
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
  const curve = useAdaptiveCurve(L.adapter, active, L.backend);
  const setProfile = (p: AdaptiveProfile, now = false, note?: string) =>
    update({ ...state, profiles: state.profiles.map((x) => (x.id === p.id ? p : x)) }, now, note);
  const setPoint = (pt: AdaptivePoint) => active && setProfile({ ...active, points: active.points.map((x) => (x.id === pt.id ? pt : x)) });

  const zoneName = (slots: number[]) => slots.map((s) => zones.find((z) => z.slot === s)?.label ?? `Zone ${s + 1}`).join(", ") || "no zone";
  const tested = active?.points.filter((p) => p.status !== "untested").length ?? 0;
  const limited = active?.points.filter((p) => p.max < 0.999 || p.channels.some((c) => c < 0.999)).length ?? 0;

  let status: string;
  if (!L.backend) status = "The Peripheral Studio core is not running.";
  else if (!state.profiles.length) status = "Not set up. Use this if a zone shows wrong colours above some brightness; the setup tests it colour by colour.";
  else if (!active) status = "No side panel profile selected. Every zone shows its colours unchanged.";
  else if (!state.enabled) status = `Off. “${active.name}” is kept but not applied.`;
  else if (!limited) status = `“${active.name}” is on for ${zoneName(active.zones)}, but no colour is limited yet.`;
  else status = `“${active.name}” limits ${limited} of ${active.points.length} colours on ${zoneName(active.zones)}. Other zones are unchanged.`;

  const item = (label: string, run: () => void, disabled = false) => (
    <button className="menu-item" disabled={disabled} onClick={() => { menu.setOpen(false); run(); }}>{label}</button>
  );
  const create = (name: string) => {
    const p = { ...newAdaptiveProfile(name, [defaultZone(zones)]), id: newId() };
    update({ ...state, profiles: [...state.profiles, p], active: p.id, enabled: true }, true, `Side panel profile “${name}” created.`);
  };
  const addPoint = () => {
    if (!active) return;
    const [h, s] = hexHsv(adding);
    const pt: AdaptivePoint = { id: newId(), name: `Custom ${Math.round(h)}°`, hue: h, saturation: s < NEUTRAL_SAT ? 0 : s, max: 1, channels: [1, 1, 1], status: "untested", builtin: false };
    setProfile({ ...active, points: [...active.points, pt] }, true);
    setOpen(pt.id);
  };

  const ready = L.backend && loaded;
  return (
    <Card title="Adaptive hardware calibration" className="adcard"
      help="For LEDs that show the wrong colour above some brightness. Each colour gets the highest brightness you confirmed works, colours in between are interpolated, and only the zones you choose are affected. It never makes anything brighter."
      extra={<Toggle checked={state.enabled && !!active} disabled={!ready || !active}
        onChange={(on) => update({ ...state, enabled: on }, true, on ? `Adaptive calibration “${active?.name}” on.` : "Adaptive calibration off: every zone shows its colours unchanged.")} />}>
      <p className="card-desc">{status}</p>

      <div className="prop">
        <span className="prop-label">Side panel profile</span>
        <div className="row">
          <Select value={state.active ?? ""} width={240} disabled={!ready || !state.profiles.length}
            options={[{ value: "", label: state.profiles.length ? "None (no compensation)" : "No profiles yet" }, ...state.profiles.map((p) => ({ value: p.id, label: p.name }))]}
            onChange={(id) => update({ ...state, active: id || null, enabled: id ? true : state.enabled }, true)} />
          <button className="iconbtn" ref={menu.ref} aria-label="Profile actions" disabled={!ready} onClick={() => menu.setOpen(!menu.open)} aria-haspopup="menu" aria-expanded={menu.open}><More /></button>
          {menu.open && (
            <Popover anchor={menu.ref} onClose={menu.close} role="menu" width={220}>
              {item("New side panel profile…", () => setDialog("new"))}
              {item("Rename…", () => setDialog("rename"), !active)}
              {item("Duplicate", () => {
                if (!active) return;
                const copy = { ...active, id: newId(), modified: 0, name: `${active.name} copy` };
                update({ ...state, profiles: [...state.profiles, copy], active: copy.id }, true, `Duplicated “${active.name}”.`);
              }, !active)}
              {item("Reset all colours…", () => setDialog("reset"), !active)}
              {item("Delete…", () => setDialog("delete"), !active)}
            </Popover>
          )}
        </div>
        <span className="prop-hint">The mouse cannot tell which side panel is fitted. Keep one profile per panel and pick it here after swapping.</span>
      </div>

      {active && (
        <>
          <div className="prop">
            <span className="prop-label">Affected zones</span>
            <div className="chips">
              {zones.map((z) => {
                const on = active.zones.includes(z.slot);
                return (
                  <button key={z.slot} type="button" className={`chip toggle-chip${on ? " on" : ""}`} aria-pressed={on}
                    onClick={() => {
                      const next = on ? active.zones.filter((s) => s !== z.slot) : [...active.zones, z.slot].sort();
                      setProfile({ ...active, zones: next }, true);
                    }}>{z.label}</button>
                );
              })}
            </div>
          </div>

          <div className="prop">
            <span className="prop-label">Brightness limit by colour</span>
            <AdaptiveCurve profile={active} curve={curve} compact onPoint={(id) => setOpen(open === id ? null : id)} selectedPoint={open} />
          </div>

          <div className="prop">
            <span className="prop-label">Compare output</span>
            <Segmented items={COMPARE} value={compare} onChange={setCompare} />
            {compare !== "adaptive" && <span className="prop-hint warn-text">Comparison only: the mouse returns to normal output when you leave this page.</span>}
          </div>

          <div className="adpoints" role="list">
            {active.points.map((pt) => (
              <PointRow key={pt.id} pt={pt} open={open === pt.id} onToggle={() => setOpen(open === pt.id ? null : pt.id)}
                onChange={setPoint}
                onReset={() => setPoint(resetPoint(pt))}
                onDelete={pt.builtin ? undefined : () => setProfile({ ...active, points: active.points.filter((x) => x.id !== pt.id) }, true)} />
            ))}
          </div>
          <div className="row wrap adadd">
            <ColorDropdown value={adding} onChange={setAdding} label="Custom point colour" />
            <Button onClick={addPoint} title="Adds a calibration point at this colour's hue and saturation"><Plus size={14} /> Add point</Button>
          </div>

          <div className="prop">
            <span className="prop-label">Safety margin</span>
            <BubbleSlider value={Math.round(active.margin * 100)} min={0} max={Math.round(MAX_MARGIN * 100)}
              onChange={(v) => setProfile({ ...active, margin: v / 100 })} format={(v) => `${v}%`} />
            <span className="prop-hint">Lowers every limit a little further, for panels that fail at slightly different levels from day to day.</span>
          </div>
          <p className="muted small">{tested} of {active.points.length} colours tested by you. Peripheral Studio cannot see the LEDs, so only your confirmation marks a colour as working.</p>
        </>
      )}

      <div className="row wrap">
        <Button primary disabled={!ready || !zones.length} onClick={() => setWizard(true)}>{active ? "Run calibration test" : "Set up adaptive calibration"}</Button>
        <Button disabled={!ready || !active} onClick={() => setDialog("reset")}>Reset profile</Button>
      </div>

      {dialog === "new" && <NameDialog title="New side panel profile" initial={`Side panel ${state.profiles.length + 1}`} onClose={() => setDialog(null)} onDone={create} />}
      {dialog === "rename" && active && (
        <NameDialog title="Rename profile" initial={active.name} onClose={() => setDialog(null)} onDone={(name) => setProfile({ ...active, name }, true)} />
      )}
      {dialog === "reset" && active && (
        <Modal title="Reset profile" onClose={() => setDialog(null)}>
          <p className="muted">Reset every colour of “{active.name}” to full brightness and not tested, and remove its custom points? The zones it applies to are kept.</p>
          <div className="modal-actions">
            <Button onClick={() => setDialog(null)}>Cancel</Button>
            <Button primary onClick={() => { setProfile({ ...active, margin: 0, points: newAdaptiveProfile("", []).points }, true, `“${active.name}” reset.`); setDialog(null); }}>Reset</Button>
          </div>
        </Modal>
      )}
      {dialog === "delete" && active && (
        <Modal title="Delete profile" onClose={() => setDialog(null)}>
          <p className="muted">Delete “{active.name}”? Its zones go back to their unchanged colours.</p>
          <div className="modal-actions">
            <Button onClick={() => setDialog(null)}>Cancel</Button>
            <Button primary onClick={() => {
              update({ ...state, active: null, enabled: false, profiles: state.profiles.filter((p) => p.id !== active.id) }, true, `Profile “${active.name}” deleted.`);
              setDialog(null);
            }}>Delete</Button>
          </div>
        </Modal>
      )}
      {wizard && (
        <AdaptiveWizard
          start={active ?? { ...newAdaptiveProfile(`Side panel ${state.profiles.length + 1}`, [defaultZone(zones)]), id: "" }}
          onClose={() => setWizard(false)}
          onSave={async (profile) => {
            const isNew = !profile.id || !state.profiles.some((p) => p.id === profile.id);
            const p = isNew ? { ...profile, id: newId() } : profile;
            const next = { ...state, enabled: true, active: p.id, profiles: isNew ? [...state.profiles, p] : state.profiles.map((x) => (x.id === p.id ? p : x)) };
            setState(next);
            pending.current = next;
            const s = await flush();
            if (s) L.setMessage({ tone: "ok", text: `“${p.name}” saved and applied to ${zoneName(p.zones)}.` });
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
      {open && (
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
      )}
    </div>
  );
}
