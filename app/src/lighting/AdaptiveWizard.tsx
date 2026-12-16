// Adaptive hardware calibration wizard for ONE explicitly chosen zone. Test colours go only to that
// zone (the other zones keep their lighting), they are streamed and never stored in the mouse, and
// Cancel puts back the previous lighting and profile. While it runs, the working calibration is
// previewed on the chosen zone only; zones already compensated by the stored profile keep their
// own calibration. Peripheral Studio cannot see the LEDs: a colour counts as working only when the
// user says so.
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { BubbleSlider, Button, Slider } from "../components/Controls";
import { DeviceCanvas } from "../devices/DeviceCanvas";
import { Close, Pause, Play } from "../components/Icons";
import { SyncBar } from "../pages/LightingPage";
import {
  adaptiveApi, hexRgb, hsvHex, hueDist, MAX_MARGIN, NEUTRAL_SAT, pointColor,
  type AdaptivePoint, type AdaptiveProfile, type CompareMode, type SidePanelProfile, type ZoneCalibration,
} from "./adaptive";
import { COMPARE, zoneTitle, type Zone } from "./AdaptiveCard";
import { AdaptiveCurve, curveAt, useAdaptiveCurve } from "./AdaptiveCurve";
import { newId, type Hex } from "./api";
import { useLighting } from "./state";

const STEPS = ["Zone", "Colour test", "Spectrum test", "Fault report"] as const;
const pct = (v: number) => `${Math.round(v * 100)}%`;

interface Fault { hue: number; saturation: number; intended: Hex; sent: Hex | null; range: [number, number]; fix: number }

export function AdaptiveWizard({ start, zones, base, onSave, onClose }: {
  /** The zone's working calibration (`zones`: the one slot it is for, or empty). */
  start: AdaptiveProfile;
  zones: Zone[];
  /** Zones the stored profile compensates now (they keep their own calibration meanwhile). */
  base: ZoneCalibration[];
  onSave: (p: AdaptiveProfile) => Promise<boolean>;
  onClose: () => void;
}) {
  const L = useLighting();
  const device = L.device.id;
  const [step, setStep] = useState(0);
  const [visited, setVisited] = useState(1);
  const [prof, setProf] = useState<AdaptiveProfile>(() => JSON.parse(JSON.stringify(start)));
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const closing = useRef(false);

  // Stage 2 state
  const colors = prof.points;
  const [pi, setPi] = useState(0);
  const point = colors[Math.min(pi, colors.length - 1)];
  const [level, setLevel] = useState(() => point?.max ?? 1);
  useEffect(() => { setLevel(point?.max ?? 1); }, [point?.id]); // eslint-disable-line react-hooks/exhaustive-deps

  // Stage 3 state
  const [hue, setHue] = useState(0);
  const [running, setRunning] = useState(true);
  const [speed, setSpeed] = useState(20); // degrees per second
  const [requested, setRequested] = useState(1);
  const [sat, setSat] = useState(1);
  const [compare, setCompare] = useState<CompareMode>("adaptive");
  const [sent, setSent] = useState<Hex | null>(null);

  // Stage 4 state
  const [fault, setFault] = useState<Fault | null>(null);

  const curve = useAdaptiveCurve(L.adapter, prof, L.backend);
  const slots = prof.zones;

  // ---- what the zone shows -------------------------------------------------------------------
  let testColor: Hex | null = null;
  let mode: CompareMode = "adaptive";
  if (step === 1 && point) { testColor = pointColor(point, level); mode = "calibrated"; }
  else if (step === 2) { testColor = hsvHex(hue, sat, requested); mode = compare; }
  else if (step === 3 && fault) { testColor = hsvHex(fault.hue, fault.saturation, fault.fix); mode = "calibrated"; }

  // Stage 2 and the fault fix test raw brightness (calibration only), so the user finds the real
  // limit; the spectrum test runs through the working profile, as effects will.
  const testJson = testColor && slots.length ? JSON.stringify({ slots, color: testColor }) : null;
  useEffect(() => {
    if (closing.current || !L.backend) return;
    adaptiveApi.zoneTest(device, testJson ? JSON.parse(testJson) : null).catch((e) => setError(String(e.message ?? e)));
  }, [device, testJson, L.backend]);
  useEffect(() => {
    if (closing.current || !L.backend) return;
    adaptiveApi.compare(device, mode).catch(() => {});
  }, [device, mode, L.backend]);
  // The working calibration on the chosen zone only; zones the stored profile already compensates
  // keep their own calibration, and every other zone is untouched.
  const slot = prof.zones[0] ?? null;
  const previewJson = JSON.stringify({
    id: "", name: "", modified: 0, pending: null,
    zones: [...base.filter((z) => z.slot !== slot), ...(slot == null ? [] : [{ slot, enabled: true, margin: prof.margin, points: prof.points }])],
  } satisfies SidePanelProfile);
  useEffect(() => {
    if (!L.backend) return;
    const t = window.setTimeout(() => { if (!closing.current) adaptiveApi.preview(device, JSON.parse(previewJson)).catch(() => {}); }, 40);
    return () => window.clearTimeout(t);
  }, [device, previewJson, L.backend]);

  // Spectrum cycling: about 30 updates a second, only while the spectrum step is open and running.
  useEffect(() => {
    if (step !== 2 || !running) return;
    let last = performance.now();
    const id = window.setInterval(() => {
      const now = performance.now();
      setHue((h) => (h + (speed * (now - last)) / 1000) % 360);
      last = now;
    }, 33);
    return () => window.clearInterval(id);
  }, [step, running, speed]);
  // The values actually handed to the mouse, read back a few times a second.
  useEffect(() => {
    if (step !== 2 || !L.backend || !slots.length) { setSent(null); return; }
    const id = window.setInterval(() => {
      adaptiveApi.sent(device).then((f) => setSent(f?.[slots[0]] ?? null)).catch(() => setSent(null));
    }, 200);
    return () => window.clearInterval(id);
  }, [step, device, slots, L.backend]);

  // ---- leaving ---------------------------------------------------------------------------------
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  const restore = useCallback(async () => {
    closing.current = true;
    await Promise.allSettled([adaptiveApi.zoneTest(device, null), adaptiveApi.preview(device, null), adaptiveApi.compare(device, "adaptive")]);
  }, [device]);
  const cancel = useCallback(async () => {
    if (closing.current) return;
    await restore();
    onCloseRef.current();
  }, [restore]);
  useEffect(() => {
    const onHide = () => document.visibilityState === "hidden" && cancel();
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && cancel();
    document.addEventListener("visibilitychange", onHide);
    window.addEventListener("keydown", onKey);
    return () => { document.removeEventListener("visibilitychange", onHide); window.removeEventListener("keydown", onKey); };
  }, [cancel]);
  useEffect(() => {
    closing.current = false;
    return () => { if (!closing.current) restore(); };
  }, [restore]);

  const finish = async () => {
    setSaving(true);
    const ok = await onSave({ ...prof, name: prof.name.trim() || "Side panel" });
    setSaving(false);
    if (!ok) return;
    await restore();
    onClose();
  };
  const go = (i: number) => {
    const n = Math.max(0, Math.min(STEPS.length - 1, i));
    setStep(n);
    setVisited((v) => Math.max(v, n + 1));
  };

  // ---- editing -----------------------------------------------------------------------------
  const setPoint = (pt: AdaptivePoint) => setProf((p) => ({ ...p, points: p.points.map((x) => (x.id === pt.id ? pt : x)) }));
  const markWorking = () => {
    if (!point) return;
    setPoint({ ...point, max: level, status: "working" });
    if (pi < colors.length - 1) setPi(pi + 1);
  };
  const markFaulty = () => {
    if (!point) return;
    // Faulty at this level: the limit goes just below it, and the test steps down so the user
    // can look for the highest level that works.
    const lower = Math.max(0, Math.round((level - 0.1) * 100) / 100);
    setPoint({ ...point, max: lower, status: "faulty" });
    setLevel(lower);
  };

  const limitNow = curve ? curveAt(sat < 0.7 ? curve.pastel : curve.vivid, hue) : null;
  // The compensation scales a colour down to the limit; it never raises it.
  const compensated = limitNow == null ? null : Math.min(requested, limitNow);

  const reportFault = (h = hue) => {
    setRunning(false);
    const intended = hsvHex(h, sat, requested);
    const lim = curve ? curveAt(sat < 0.7 ? curve.pastel : curve.vivid, h) : 1;
    setFault({
      hue: h, saturation: sat, intended, sent: step === 2 ? sent : null,
      range: [Math.max(0, h - 8), Math.min(359.9, h + 8)],
      fix: Math.max(0, Math.round((Math.min(requested, lim) - 0.1) * 100) / 100),
    });
    go(3);
    // Read back what the mouse is sent for this exact colour once the test holds on it.
    if (L.backend && slots.length) {
      window.setTimeout(() => {
        adaptiveApi.sent(device).then((f) => {
          const c = f?.[slots[0]];
          if (c) setFault((x) => (x && x.intended === intended ? { ...x, sent: c } : x));
        }).catch(() => {});
      }, 150);
    }
  };

  const applyFix = () => {
    if (!fault) return;
    const [a, b] = fault.range;
    const targets = b - a > 12 ? [a, (a + b) / 2, b] : [(a + b) / 2];
    setProf((p) => {
      let points = [...p.points];
      for (const h of targets) {
        const near = points.find((x) => x.saturation >= NEUTRAL_SAT && Math.abs(x.saturation - fault.saturation) < 0.3 && hueDist(x.hue, h) < 4);
        if (near) points = points.map((x) => (x.id === near.id ? { ...x, max: fault.fix, status: "working" } : x));
        else points.push({ id: newId(), name: `Fix ${Math.round(h)}°`, hue: h, saturation: fault.saturation, max: fault.fix, channels: [1, 1, 1], status: "working", builtin: false });
      }
      return { ...p, points };
    });
    setHue(Math.max(0, fault.range[0] - 15));
    setFault(null);
    setRunning(true);
    go(2);
  };

  // ---- step content ------------------------------------------------------------------------
  let body: ReactNode = null;
  let intro = "";
  const zoneColors = useMemo(() => {
    const n = L.device.layout?.led_slots ?? 3;
    return Array.from({ length: n }, (_, i) => (prof.zones.includes(i) ? (testColor ?? "#ffffff") : "#1c1c1c"));
  }, [L.device.layout?.led_slots, prof.zones, testColor]);

  switch (step) {
    case 0:
      intro = "Choose the one zone that shows wrong colours. Only that zone is tested and compensated; the others keep their lighting. Not sure which LED is which? Close this and use Identify lighting zones.";
      body = (
        <div className="adwiz-zone">
          <div className="adwiz-device"><DeviceCanvas device={L.device} colors={zoneColors} width="100%" tint={0.28} /></div>
          <div className="calwiz-controls">
            <div className="calwiz-displays">
              {zones.map((z) => {
                const on = prof.zones.includes(z.slot);
                return (
                  <button key={z.slot} role="radio" className={`calwiz-display${on ? " on" : ""}`} aria-checked={on}
                    onClick={() => setProf((p) => ({ ...p, zones: [z.slot] }))}>
                    <span className="calwiz-display-name">{zoneTitle(z)}</span>
                    <span className="muted small">{on ? "Will be tested and compensated" : "Not affected"}</span>
                  </button>
                );
              })}
            </div>
            <span className="prop-label">Side panel profile name</span>
            <input className="text" value={prof.name} maxLength={40} onChange={(e) => setProf((p) => ({ ...p, name: e.target.value }))} />
            <span className="prop-hint">Name it after the physical side panel, for example “12-button panel (old)”.</span>
          </div>
        </div>
      );
      break;
    case 1:
      intro = "Raise the brightness until the colour goes wrong, then lower it until it looks right, and mark it. The zone shows the colour as you set it, without compensation.";
      body = point && (
        <div className="adwiz-colors">
          <ol className="adwiz-list">
            {colors.map((c, i) => (
              <li key={c.id}>
                <button className={i === pi ? "on" : ""} onClick={() => setPi(i)}>
                  <span className="adpoint-sw" style={{ background: hsvHex(c.hue, c.saturation, 1) }} />
                  <span className="grow">{c.name}</span>
                  <span className={`adpoint-status ${c.status}`}>{c.status === "untested" ? "" : c.status === "working" ? `✓ ${pct(c.max)}` : `! ${pct(c.max)}`}</span>
                </button>
              </li>
            ))}
          </ol>
          <div className="calwiz-controls" key={point.id}>
            <div className="calwiz-swatch adwiz-swatch" style={{ background: pointColor(point, level) }} aria-label="Current test colour" />
            <div className="adwiz-values"><span>{pointColor(point, level).toUpperCase()}</span><span>RGB {hexRgb(pointColor(point, level)).join(", ")}</span></div>
            <span className="prop-label">Brightness</span>
            <BubbleSlider value={Math.round(level * 100)} min={0} max={100} onChange={(v) => setLevel(v / 100)} format={(v) => `${v}%`} />
            <div className="row wrap adwiz-marks">
              <Button primary onClick={markWorking}>Mark as working at {pct(level)}</Button>
              <Button onClick={markFaulty}>Mark as faulty</Button>
            </div>
            <span className="prop-hint">{point.status === "untested" ? "Not tested yet." : point.status === "working" ? `You confirmed ${pct(point.max)} looks right.` : `You marked it faulty; its limit is ${pct(point.max)} until you confirm a level.`}</span>
            <div className="adwiz-fine">
              <span className="prop-label">Channel levels</span>
              {(["Red", "Green", "Blue"] as const).map((n, i) => (
                <Slider key={n} label={n} value={Math.round(point.channels[i] * 100)} min={0} max={100} format={(v) => `${v}%`}
                  onChange={(v) => setPoint({ ...point, channels: point.channels.map((c, j) => (j === i ? v / 100 : c)) as AdaptivePoint["channels"] })} />
              ))}
              <Slider label="Safety margin" value={Math.round(prof.margin * 100)} min={0} max={Math.round(MAX_MARGIN * 100)} onChange={(v) => setProf((p) => ({ ...p, margin: v / 100 }))} format={(v) => `${v}%`} />
            </div>
          </div>
        </div>
      );
      break;
    case 2: {
      intro = "The zone cycles through every hue with your profile applied. If a colour looks wrong, press Mark colour as faulty, or click it on the timeline.";
      const req = hsvHex(hue, sat, requested);
      body = (
        <div className="adwiz-spectrum">
          <div className="adwiz-live">
            <div className="calwiz-swatch" style={{ background: req }} aria-label="Requested colour" />
            <dl className="kv adwiz-kv">
              <dt>Requested</dt><dd>{req.toUpperCase()} · RGB {hexRgb(req).join(", ")} · {pct(requested)}</dd>
              <dt>Compensated</dt><dd>{compensated == null ? "Calculating…" : pct(compensated)}{compare !== "adaptive" ? " (not applied in this comparison)" : ""}</dd>
              <dt>Sent to mouse</dt><dd>{sent ? `${sent.toUpperCase()} · RGB ${hexRgb(sent).join(", ")}` : L.backend ? "Nothing sent yet (is Sync on?)" : "No core"}</dd>
              <dt>Hue</dt><dd>{Math.round(hue)}°</dd>
            </dl>
          </div>
          <AdaptiveCurve profile={prof} curve={curve} cursor={hue}
            onPick={(h) => { setRunning(false); setHue(h); }}
            onSelect={(r) => r && reportFault((r[0] + r[1]) / 2)} />
          <div className="row wrap adwiz-transport">
            <button className="btn" onClick={() => setRunning(!running)} aria-label={running ? "Pause" : "Resume"}>{running ? <Pause size={14} /> : <Play size={14} />} {running ? "Pause" : "Resume"}</button>
            <div className="segmented" role="radiogroup" aria-label="Comparison">
              {COMPARE.map((c) => <button key={c.id} role="radio" aria-checked={compare === c.id} className={compare === c.id ? "on" : ""} title={c.title} onClick={() => setCompare(c.id)}>{c.label}</button>)}
            </div>
            <button className="btn danger adwiz-fault" onClick={() => reportFault()}>Mark colour as faulty</button>
          </div>
          <div className="adwiz-sliders">
            <div><span className="prop-label">Cycling speed</span><BubbleSlider value={speed} min={2} max={90} onChange={setSpeed} format={(v) => `${v}°/s`} /></div>
            <div><span className="prop-label">Requested brightness</span><BubbleSlider value={Math.round(requested * 100)} min={5} max={100} onChange={(v) => setRequested(v / 100)} format={(v) => `${v}%`} /></div>
            <div><span className="prop-label">Saturation</span><BubbleSlider value={Math.round(sat * 100)} min={20} max={100} onChange={(v) => setSat(v / 100)} format={(v) => `${v}%`} /></div>
          </div>
        </div>
      );
      break;
    }
    case 3:
      intro = fault
        ? "Lower the brightness until the zone shows the right colour, widen the range on the timeline if neighbouring colours fail too, then apply."
        : "Run the spectrum test and press Mark colour as faulty when a colour looks wrong.";
      body = fault ? (
        <div className="adwiz-fault-body">
          <div className="adwiz-capture">
            <div><span className="prop-label">Intended</span><span className="adwiz-chip" style={{ background: fault.intended }} />{fault.intended.toUpperCase()} · RGB {hexRgb(fault.intended).join(", ")}</div>
            <div><span className="prop-label">Sent to the mouse</span>{fault.sent ? <><span className="adwiz-chip" style={{ background: fault.sent }} />{fault.sent.toUpperCase()} · RGB {hexRgb(fault.sent).join(", ")}</> : <span className="muted">Not available</span>}</div>
            <div><span className="prop-label">Range</span>{Math.round(fault.range[0])}° to {Math.round(fault.range[1])}°</div>
          </div>
          <AdaptiveCurve profile={prof} curve={curve} cursor={fault.hue} selection={fault.range}
            onPick={(h) => setFault({ ...fault, hue: h, intended: hsvHex(h, fault.saturation, requested), range: [Math.max(0, h - 8), Math.min(359.9, h + 8)] })}
            onSelect={(r) => r && setFault({ ...fault, range: r, hue: (r[0] + r[1]) / 2 })} />
          <div className="calwiz-controls">
            <div className="calwiz-swatch small" style={{ background: hsvHex(fault.hue, fault.saturation, fault.fix) }} />
            <span className="prop-label">Brightness for this range</span>
            <BubbleSlider value={Math.round(fault.fix * 100)} min={0} max={100} onChange={(v) => setFault({ ...fault, fix: v / 100 })} format={(v) => `${v}%`} />
            <div className="row wrap">
              <Button primary onClick={applyFix}>Looks right: apply and test again</Button>
              <Button onClick={() => setFault({ ...fault, fix: Math.max(0, Math.round((fault.fix - 0.05) * 100) / 100) })}>Still wrong: 5% lower</Button>
            </div>
          </div>
        </div>
      ) : (
        <div className="empty">No fault reported yet.<div className="row"><Button onClick={() => go(2)}>Open spectrum test</Button></div></div>
      );
      break;
  }

  return (
    <div className="modal-back calwiz-back" role="presentation">
      <div className="calwiz adwiz" role="dialog" aria-modal="true" aria-label="Adaptive hardware calibration">
        <div className="calwiz-head">
          <h3 className="card-title">Adaptive hardware calibration</h3>
          <button className="iconbtn" onClick={cancel} aria-label="Cancel and close"><Close size={12} /></button>
        </div>
        <div className="calwiz-body">
          <ol className="calwiz-steps">
            {STEPS.map((s, i) => (
              <li key={s}>
                <button className={i === step ? "on" : ""} disabled={i >= visited && !(i === 1 && slots.length)} onClick={() => go(i)} aria-current={i === step ? "step" : undefined}>
                  <span className="calwiz-num">{i + 1}</span>{s}
                </button>
              </li>
            ))}
          </ol>
          <div className="calwiz-main">
            <div className="wizard-stage" key={step}>
              <h4 className="calwiz-title">{STEPS[step]}</h4>
              <p className="card-desc">{intro}</p>
              {error && <p className="statusline warn">{error}</p>}
              {body}
            </div>
          </div>
        </div>
        <div className="calwiz-foot">
          <SyncBar />
          <div className="row">
            <Button onClick={cancel}>Cancel</Button>
            {step > 0 && <Button onClick={() => go(step - 1)}>Back</Button>}
            {step < 2 && <Button primary disabled={!slots.length} onClick={() => go(step + 1)}>Next</Button>}
            {step >= 2 && <Button primary disabled={saving || !slots.length} onClick={finish}>{saving ? "Saving…" : "Save and apply"}</Button>}
          </div>
        </div>
      </div>
    </div>
  );
}
