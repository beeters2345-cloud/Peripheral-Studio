// BRIGHTNESS RESPONSE card for the monochrome ASUS keyboard (its calibration). The keyboard has four
// fixed levels, so colour calibration does not apply; what can be adjusted is how requested
// brightness maps onto those levels. The curve is the calibration's tone curve (five points through
// (0, 0)), stored per device model like every calibration, so it never affects other devices.
import { useEffect, useRef, useState } from "react";
import { Card } from "../components/Blocks";
import { BubbleSlider, Toggle } from "../components/Controls";
import { LEVEL_NAMES, type Hex } from "./api";
import { calApi, identityCalibration, TONE_LEVELS, type Calibration, type CalibrationState } from "./calibration";
import { useLighting } from "./state";

const PRESET_ID = "brightness-response";
const SHAPES: { id: string; label: string; tone: number[] }[] = [
  { id: "linear", label: "Even", tone: [...TONE_LEVELS] },
  { id: "bright", label: "Brighter", tone: [0.2, 0.42, 0.7, 0.88, 1] },
  { id: "dim", label: "Dimmer", tone: [0.04, 0.12, 0.32, 0.6, 1] },
];
const STEPS = Array.from({ length: 21 }, (_, i) => i / 20);
const grey = (v: number): Hex => { const h = Math.round(v * 255).toString(16).padStart(2, "0"); return `#${h}${h}${h}`; };

/** Fallback when the core is not running: straight lines between the points. */
function approx(tone: number[], x: number) {
  const xs = [0, ...TONE_LEVELS], ys = [0, ...tone];
  for (let i = 0; i < xs.length - 1; i++) if (x <= xs[i + 1]) return ys[i] + ((ys[i + 1] - ys[i]) * (x - xs[i])) / (xs[i + 1] - xs[i]);
  return ys[ys.length - 1];
}

export function BrightnessResponseCard() {
  const L = useLighting();
  const [state, setState] = useState<CalibrationState>({ enabled: false, active: null, presets: [] });
  const [levels, setLevels] = useState<number[]>([]);
  const timer = useRef<number | undefined>(undefined);
  const preset = state.presets.find((p) => p.id === PRESET_ID) ?? state.presets.find((p) => p.id === state.active);
  const cal: Calibration = preset?.calibration ?? identityCalibration();
  const on = state.enabled && !!preset;
  const tone = on ? cal.tone : [...TONE_LEVELS];

  useEffect(() => {
    if (!L.backend) return;
    calApi.get(L.adapter).then(setState).catch(() => {});
  }, [L.backend, L.adapter]);

  // Which level each requested brightness becomes (computed by the core when it runs).
  const toneKey = JSON.stringify(tone);
  useEffect(() => {
    const local = () => setLevels(STEPS.map((x) => Math.round(approx(tone, x) * 3)));
    if (!L.backend) return local();
    calApi.correct({ ...cal, tone }, STEPS.map(grey))
      .then((out) => setLevels(out.map((h) => Math.round((parseInt(h.slice(1, 3), 16) / 255) * 3))))
      .catch(local);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [toneKey, L.backend]);

  const save = (next: CalibrationState) => {
    setState(next);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      calApi.save(L.adapter, next).then(setState).catch((e) => L.setMessage({ tone: "warn", text: String(e?.message ?? e) }));
    }, 300);
  };
  const setTone = (t: number[]) => {
    const c: Calibration = { ...identityCalibration(), tone: t };
    const p = { id: PRESET_ID, name: "Brightness response", modified: Math.floor(Date.now() / 1000), calibration: c };
    save({ enabled: true, active: PRESET_ID, presets: [p, ...state.presets.filter((x) => x.id !== PRESET_ID)] });
  };
  const setPoint = (i: number, v: number) => {
    const t = [...tone];
    t[i] = v;
    // Keep the curve rising.
    for (let j = i + 1; j < t.length; j++) t[j] = Math.max(t[j], t[j - 1] + 0.01);
    for (let j = i - 1; j >= 0; j--) t[j] = Math.min(t[j], t[j + 1] - 0.01);
    setTone(t.map((x) => Math.max(0.01, Math.min(1, x))));
  };
  const shape = SHAPES.find((s) => JSON.stringify(s.tone) === JSON.stringify(tone))?.id;

  return (
    <Card title="Brightness response" help="How effect brightness becomes the keyboard's four levels. This is this keyboard's calibration: it applies to every profile and effect on it, and to no other device."
      extra={<Toggle checked={on} disabled={!L.backend} onChange={(v) => (v ? setTone(tone) : save({ ...state, enabled: false }))} />}>
      <div className="row wrap">
        {SHAPES.map((s) => (
          <button key={s.id} className={`btn${shape === s.id && on ? " primary" : ""}`} disabled={!L.backend} onClick={() => setTone(s.tone)}>{s.label}</button>
        ))}
      </div>
      <div className="level-strip" aria-label="Level for each requested brightness">
        {levels.map((l, i) => <span key={i} className={`lv lv${l}`} title={`${Math.round(STEPS[i] * 100)}% → ${LEVEL_NAMES[l]}`} />)}
      </div>
      <div className="level-legend muted small"><span>0%</span><span>Requested brightness</span><span>100%</span></div>
      {on && TONE_LEVELS.map((x, i) => (
        <div className="prop" key={x}>
          <span className="prop-label">At {Math.round(x * 100)}%</span>
          <BubbleSlider value={Math.round(tone[i] * 100)} min={1} max={100} onChange={(v) => setPoint(i, v / 100)} format={(v) => `${v}%`} />
        </div>
      ))}
      <p className="card-desc">{!L.backend ? "The Peripheral Studio core is not running." : on ? "Shades from dark to light show Off, Low, Medium and High." : "Off: brightness is split evenly between the four levels."}</p>
    </Card>
  );
}
