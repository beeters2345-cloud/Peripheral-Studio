// The guided calibration wizard. The chosen display shows a reference colour (full screen on
// another display, or large in this window when it is the display Peripheral Studio is on), the
// keyboard shows the same colour through the working calibration, and every adjustment reaches
// the keyboard at once. Test colours are streamed (nothing is written to the keyboard's memory),
// and Cancel puts back the previous lighting and calibration untouched.
import { deviceNoun } from "../devices/DeviceCanvas";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { currentMonitor } from "@tauri-apps/api/window";
import { Button, BubbleSlider, PillSwitch } from "../components/Controls";
import { Close } from "../components/Icons";
import { SyncBar } from "../pages/LightingPage";
import type { Hex, Scene } from "./api";
import {
  calApi, gradientScene, greyHex, identityAdjust, identityCalibration, solidScene, TONE_LEVELS,
  type Anchor, type Calibration, type CalibrationPreset, type DisplayInfo, type HueAdjust, type ReferencePattern,
} from "./calibration";
import { useLighting } from "./state";

const STEPS = ["Display", "White balance", "Primary colors", "Secondary colors", "Brightness and gamma", "Verify", "Save"] as const;

const PRIMARIES: { id: Anchor; label: string; color: Hex }[] = [
  { id: "red", label: "Red", color: "#ff0000" },
  { id: "green", label: "Green", color: "#00ff00" },
  { id: "blue", label: "Blue", color: "#0000ff" },
];
const SECONDARIES: { id: Anchor; label: string; color: Hex }[] = [
  { id: "cyan", label: "Cyan", color: "#00ffff" },
  { id: "magenta", label: "Magenta", color: "#ff00ff" },
  { id: "yellow", label: "Yellow", color: "#ffff00" },
  { id: "orange", label: "Orange", color: "#ff8000" },
  { id: "purple", label: "Purple", color: "#8000ff" },
  { id: "pink", label: "Pink", color: "#ff0080" },
];

type Sample = { label: string; group: string } & ({ color: Hex } | { colors: Hex[] });
const VERIFY: Sample[] = [
  { group: "Whites and greys", label: "White", color: "#ffffff" },
  { group: "Whites and greys", label: "Light grey", color: "#c0c0c0" },
  { group: "Whites and greys", label: "Mid grey", color: "#808080" },
  { group: "Whites and greys", label: "Dark grey", color: "#404040" },
  { group: "Saturated", label: "Red", color: "#ff0000" },
  { group: "Saturated", label: "Orange", color: "#ff8000" },
  { group: "Saturated", label: "Yellow", color: "#ffff00" },
  { group: "Saturated", label: "Green", color: "#00ff00" },
  { group: "Saturated", label: "Cyan", color: "#00ffff" },
  { group: "Saturated", label: "Blue", color: "#0000ff" },
  { group: "Saturated", label: "Magenta", color: "#ff00ff" },
  { group: "Pastels", label: "Rose", color: "#ffb3ba" },
  { group: "Pastels", label: "Mint", color: "#baffc9" },
  { group: "Pastels", label: "Sky", color: "#bae1ff" },
  { group: "Pastels", label: "Lemon", color: "#ffffba" },
  { group: "Pastels", label: "Lavender", color: "#e0bbff" },
  { group: "Mixed", label: "Skin tone", color: "#e0ac69" },
  { group: "Mixed", label: "Teal", color: "#008080" },
  { group: "Mixed", label: "Indigo", color: "#4b0082" },
  { group: "Gradients", label: "Rainbow", colors: ["#ff0000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff"] },
  { group: "Gradients", label: "Black to white", colors: ["#000000", "#ffffff"] },
  { group: "Gradients", label: "Sunset", colors: ["#ff4500", "#ff8c00", "#8a2be2"] },
];

const LEVEL_LABELS = TONE_LEVELS.map((l) => `${Math.round(l * 100)}%`);

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="prop">
      <span className="prop-label">{label}</span>
      {children}
    </div>
  );
}

function AdjustSliders({ value, onChange }: { value: HueAdjust; onChange: (v: HueAdjust) => void }) {
  return (
    <>
      <Row label="Hue">
        <BubbleSlider value={Math.round(value.hue)} min={-30} max={30} onChange={(v) => onChange({ ...value, hue: v })} format={(v) => `${v > 0 ? "+" : ""}${v}°`} />
      </Row>
      <Row label="Saturation">
        <BubbleSlider value={Math.round(value.saturation * 100)} min={50} max={150} onChange={(v) => onChange({ ...value, saturation: v / 100 })} format={(v) => `${v}%`} />
      </Row>
      <Row label="Intensity">
        <BubbleSlider value={Math.round(value.intensity * 100)} min={50} max={150} onChange={(v) => onChange({ ...value, intensity: v / 100 })} format={(v) => `${v}%`} />
      </Row>
      <div className="row"><Button onClick={() => onChange(identityAdjust())}>Reset this colour</Button></div>
    </>
  );
}

export function CalibrationWizard({ from, preset, onSave, onClose }: {
  from: Calibration;
  /** The preset being refined, if any. */
  preset: CalibrationPreset | null;
  /** Saves and applies; `update` = id of the preset to replace. Resolves false on failure. */
  onSave: (name: string, calibration: Calibration, update: string | null) => Promise<boolean>;
  onClose: () => void;
}) {
  const L = useLighting();
  const noun = deviceNoun(L.device);
  const Noun = noun[0].toUpperCase() + noun.slice(1);
  const device = L.device.id;
  const [step, setStep] = useState(0);
  const [visited, setVisited] = useState(1);
  const [cal, setCal] = useState<Calibration>(() => JSON.parse(JSON.stringify(from)));
  const [displays, setDisplays] = useState<DisplayInfo[] | null>(null);
  const [display, setDisplay] = useState<string | null>(null);
  const [ownDisplay, setOwnDisplay] = useState<string | null | undefined>(undefined);
  const [primary, setPrimary] = useState<Anchor>("red");
  const [secondary, setSecondary] = useState<Anchor>("cyan");
  const [level, setLevel] = useState(2);
  const [gammaCheck, setGammaCheck] = useState(false);
  const [sample, setSample] = useState(0);
  const [after, setAfter] = useState(true);
  const [name, setName] = useState(preset ? preset.name : "My display");
  const [mode, setMode] = useState<"update" | "new">(preset ? "update" : "new");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const closing = useRef(false);

  // ---- displays -------------------------------------------------------------------------------
  useEffect(() => {
    calApi.displays().then((d) => {
      setDisplays(d);
      setDisplay((cur) => cur ?? (d.find((x) => x.primary) ?? d[0])?.id ?? null);
    }).catch((e) => { setDisplays([]); setError(String(e.message ?? e)); });
    currentMonitor().then((m) => setOwnDisplay(m?.name ?? null)).catch(() => setOwnDisplay(null));
  }, []);
  const chosen = displays?.find((d) => d.id === display) ?? null;
  // The reference goes full screen only on a display other than this window's, so the wizard
  // never hides behind it. Unknown window position: keep the reference in this window.
  const fullScreen = !!chosen && ownDisplay !== undefined && ownDisplay !== null && chosen.id !== ownDisplay;

  // ---- what the display and the keyboard show ---------------------------------------------------
  const pattern: ReferencePattern = useMemo(() => {
    switch (step) {
      case 2: return { kind: "solid", color: PRIMARIES.find((p) => p.id === primary)!.color };
      case 3: return { kind: "solid", color: SECONDARIES.find((p) => p.id === secondary)!.color };
      case 4: return gammaCheck ? { kind: "gradient", colors: ["#000000", "#ffffff"] } : { kind: "solid", color: greyHex(TONE_LEVELS[level]) };
      case 5: {
        const s = VERIFY[sample];
        return "colors" in s ? { kind: "gradient", colors: s.colors } : { kind: "solid", color: s.color };
      }
      default: return { kind: "solid", color: "#ffffff" };
    }
  }, [step, primary, secondary, level, gammaCheck, sample]);
  const patternJson = JSON.stringify(pattern);
  const keyboardScene: Scene = pattern.kind === "solid" ? solidScene(pattern.color) : gradientScene(pattern.colors);
  const sceneJson = JSON.stringify(keyboardScene);

  useEffect(() => {
    const t = setTimeout(() => { if (!closing.current) calApi.override(device, JSON.parse(sceneJson)).catch((e) => setError(String(e.message ?? e))); }, 16);
    return () => clearTimeout(t);
  }, [device, sceneJson]);

  // Before/After only on the Verify step; elsewhere the working calibration is always shown.
  const shownCal = step === 5 && !after ? identityCalibration() : cal;
  const calJson = JSON.stringify(shownCal);
  useEffect(() => {
    const t = setTimeout(() => { if (!closing.current) calApi.preview(device, JSON.parse(calJson)).catch((e) => setError(String(e.message ?? e))); }, 16);
    return () => clearTimeout(t);
  }, [device, calJson]);

  useEffect(() => {
    if (!fullScreen || !display) { calApi.referenceHide().catch(() => {}); return; }
    const t = setTimeout(() => { if (!closing.current) calApi.referenceShow(display, JSON.parse(patternJson)).catch((e) => setError(String(e.message ?? e))); }, 16);
    return () => clearTimeout(t);
  }, [fullScreen, display, patternJson]);

  // ---- leaving ----------------------------------------------------------------------------------
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;
  const deviceRef = useRef(device);
  deviceRef.current = device;
  const restore = useCallback(async () => {
    closing.current = true;
    const d = deviceRef.current;
    await Promise.allSettled([calApi.referenceHide(), calApi.override(d, null), calApi.preview(d, null)]);
  }, []);
  const cancel = useCallback(async () => {
    if (closing.current) return;
    await restore();
    onCloseRef.current();
  }, [restore]);
  useEffect(() => {
    // The window hidden to the tray: put everything back.
    const onHide = () => document.visibilityState === "hidden" && cancel();
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && cancel();
    document.addEventListener("visibilitychange", onHide);
    window.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("visibilitychange", onHide);
      window.removeEventListener("keydown", onKey);
    };
  }, [cancel]);
  // Unmounted without Save or Cancel (device unplugged, page changed): put everything back.
  useEffect(() => {
    closing.current = false;
    return () => { if (!closing.current) restore(); };
  }, [restore]);

  const finish = async () => {
    setSaving(true);
    // Saved first, so the keyboard goes straight from the working calibration to the stored one.
    const ok = await onSave(name.trim() || "My display", cal, mode === "update" && preset ? preset.id : null);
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

  // ---- editing helpers ---------------------------------------------------------------------------
  const setWhite = (k: keyof Calibration["white"], v: number) => setCal((c) => ({ ...c, white: { ...c.white, [k]: v } }));
  const setAnchor = (a: Anchor, v: HueAdjust) => setCal((c) => ({ ...c, colors: { ...c.colors, [a]: v } }));
  const setTone = (i: number, v: number) => setCal((c) => {
    const tone = [...c.tone];
    const lo = i > 0 ? tone[i - 1] + 0.002 : 0.004;
    const hi = i < tone.length - 1 ? tone[i + 1] - 0.002 : 1;
    tone[i] = Math.max(lo, Math.min(hi, v));
    return { ...c, tone };
  });
  const setGamma = (g: number) => setCal((c) => ({ ...c, tone: TONE_LEVELS.map((l) => Math.max(0.004, Math.pow(l, g))) }));
  // The response exponent the curve's 50 % point corresponds to.
  const gamma = Math.log(Math.max(0.004, cal.tone[2])) / Math.log(0.5);

  // ---- step content ------------------------------------------------------------------------------
  let body: ReactNode = null;
  let intro = "";
  switch (step) {
    case 0:
      intro = `Choose the display the ${noun} should match. Its settings are not changed: it only shows reference colours.`;
      body = (
        <div className="calwiz-displays">
          {displays === null && <p className="muted">Looking for displays…</p>}
          {displays?.length === 0 && <p className="muted">No display found.</p>}
          {displays?.map((d) => (
            <button key={d.id} className={`calwiz-display${d.id === display ? " on" : ""}`} onClick={() => setDisplay(d.id)} aria-pressed={d.id === display}>
              <span className="calwiz-display-name">{d.name}</span>
              <span className="muted small">{d.width} × {d.height}{d.primary ? " · Primary" : ""}{d.id === ownDisplay ? " · This window" : ""}</span>
              <span className="muted small">{d.hdr ? `HDR on (SDR white ${Math.round(d.sdr_white_nits)} nits)` : "HDR off"}</span>
            </button>
          ))}
        </div>
      );
      break;
    case 1:
      intro = `The display shows neutral white and the ${noun} is lit white. Adjust until the ${noun}'s white looks the same as the display's.`;
      body = (
        <>
          <Row label="Red"><BubbleSlider value={Math.round(cal.white.red * 100)} min={20} max={100} onChange={(v) => setWhite("red", v / 100)} format={(v) => `${v}%`} /></Row>
          <Row label="Green"><BubbleSlider value={Math.round(cal.white.green * 100)} min={20} max={100} onChange={(v) => setWhite("green", v / 100)} format={(v) => `${v}%`} /></Row>
          <Row label="Blue"><BubbleSlider value={Math.round(cal.white.blue * 100)} min={20} max={100} onChange={(v) => setWhite("blue", v / 100)} format={(v) => `${v}%`} /></Row>
          <Row label="Color temperature"><BubbleSlider value={Math.round(cal.white.temperature * 100)} min={-100} max={100} onChange={(v) => setWhite("temperature", v / 100)} minLabel="Warmer" maxLabel="Cooler" /></Row>
          <Row label="Tint"><BubbleSlider value={Math.round(cal.white.tint * 100)} min={-100} max={100} onChange={(v) => setWhite("tint", v / 100)} minLabel="Green" maxLabel="Magenta" /></Row>
          <Row label="Overall intensity"><BubbleSlider value={Math.round(cal.white.intensity * 100)} min={20} max={100} onChange={(v) => setWhite("intensity", v / 100)} format={(v) => `${v}%`} /></Row>
          <div className="row"><Button onClick={() => setCal((c) => ({ ...c, white: identityCalibration().white }))}>Reset white balance</Button></div>
        </>
      );
      break;
    case 2:
    case 3: {
      const list = step === 2 ? PRIMARIES : SECONDARIES;
      const cur = step === 2 ? primary : secondary;
      intro = step === 2
        ? "Match each primary colour. Hue turns the colour towards its neighbours; saturation and intensity make it richer or paler, brighter or darker."
        : "Refine the colours between the primaries. Each one also smooths the colours around it, so the whole colour wheel stays even.";
      body = (
        <>
          <PillSwitch items={list.map((p) => ({ id: p.id, label: p.label }))} value={cur} onChange={(v) => (step === 2 ? setPrimary(v) : setSecondary(v))} />
          <AdjustSliders value={cal.colors[cur]} onChange={(v) => setAnchor(cur, v)} />
        </>
      );
      break;
    }
    case 4:
      intro = "LEDs respond to brightness differently from displays. Match each grey level so dark colours stay visible and bright ones are not washed out.";
      body = (
        <>
          <PillSwitch items={LEVEL_LABELS.map((l, i) => ({ id: String(i), label: l }))} value={String(level)} onChange={(v) => { setLevel(Number(v)); setGammaCheck(false); }} />
          <Row label={`${Noun} level for ${LEVEL_LABELS[level]} grey`}>
            <BubbleSlider value={Math.round(cal.tone[level] * 1000) / 10} min={0.4} max={100} step={0.1}
              onChange={(v) => { setGammaCheck(false); setTone(level, v / 100); }} format={(v) => `${v.toFixed(1)}%`} />
          </Row>
          <Row label="LED response (sets all levels)">
            <BubbleSlider value={Math.round(gamma * 10) / 10} min={1} max={3} step={0.1} onChange={setGamma} format={(v) => (v === 1 ? "Original" : `γ ${v.toFixed(1)}`)} minLabel="Original" maxLabel="γ 3.0" />
          </Row>
          <div className="row wrap">
            <Button onClick={() => setGammaCheck(!gammaCheck)}>{gammaCheck ? "Back to grey levels" : "Check with a gradient"}</Button>
            <Button onClick={() => setCal((c) => ({ ...c, tone: [...TONE_LEVELS] }))}>Reset levels</Button>
          </div>
        </>
      );
      break;
    case 5: {
      const groups = [...new Set(VERIFY.map((v) => v.group))];
      intro = `Compare the ${noun} with the display. Switch Before and After to see the difference, and go back to any step to refine it.`;
      body = (
        <>
          <div className="row wrap">
            <PillSwitch items={[{ id: "before", label: "Before" }, { id: "after", label: "After" }]} value={after ? "after" : "before"} onChange={(v) => setAfter(v === "after")} />
            <Button onClick={() => setSample((sample + VERIFY.length - 1) % VERIFY.length)}>Previous</Button>
            <Button onClick={() => setSample((sample + 1) % VERIFY.length)}>Next</Button>
          </div>
          {groups.map((g) => (
            <div key={g} className="prop">
              <span className="prop-hint">{g}</span>
              <div className="cp-row">
                {VERIFY.map((v, i) => v.group === g && (
                  <button key={i} className={`swatch big${i === sample ? " on" : ""}`} title={v.label} aria-label={v.label}
                    style={{ background: "colors" in v ? `linear-gradient(90deg, ${v.colors.join(", ")})` : v.color }} onClick={() => setSample(i)} />
                ))}
              </div>
            </div>
          ))}
        </>
      );
      break;
    }
    case 6:
      intro = `Name the calibration. It is saved on this computer, applied to the ${noun} straight away, and used for every effect and profile.`;
      body = (
        <>
          <Row label="Preset name">
            <input className="text" value={name} maxLength={60} onChange={(e) => setName(e.target.value)} autoFocus />
          </Row>
          {preset && (
            <Row label="Save as">
              <PillSwitch items={[{ id: "update", label: `Update “${preset.name}”` }, { id: "new", label: "New preset" }]} value={mode} onChange={setMode} />
            </Row>
          )}
        </>
      );
      break;
  }

  const refStyle = pattern.kind === "solid" ? { background: pattern.color } : { background: `linear-gradient(90deg, ${pattern.colors.join(", ")})` };
  const sampleLabel = step === 5 ? VERIFY[sample].label : null;

  return (
    <div className="modal-back calwiz-back">
      <div className="calwiz" role="dialog" aria-label="Calibrate display">
        <div className="calwiz-head">
          <h3 className="card-title">Calibrate display</h3>
          <button className="iconbtn" aria-label="Cancel calibration" onClick={cancel}><Close size={12} /></button>
        </div>
        <div className="calwiz-body">
          <ol className="calwiz-steps">
            {STEPS.map((s, i) => (
              <li key={s}>
                <button className={i === step ? "on" : ""} disabled={i >= visited || (i > 0 && !display)} onClick={() => go(i)}>
                  <span className="calwiz-num">{i + 1}</span>{s}
                </button>
              </li>
            ))}
          </ol>
          <div className="calwiz-main">
            <h4 className="calwiz-title">{STEPS[step]}</h4>
            <p className="card-desc">{intro}</p>
            <div className="calwiz-ref">
              <div className={`calwiz-swatch${fullScreen ? " small" : ""}`} style={refStyle} />
              <div className="small muted">
                {fullScreen ? `Reference shown full screen on ${chosen?.name}. Click it or press Esc there to hide it.` : chosen ? `Reference shown here, on ${chosen.name}.` : ""}
                {sampleLabel && <> · {sampleLabel}</>}
                {step === 5 && <> · {Noun}: {after ? "calibrated" : "original colours"}</>}
              </div>
            </div>
            {error && <div className="statusline warn" role="status"><span>{error}</span><button className="iconbtn" aria-label="Dismiss" onClick={() => setError(null)}>×</button></div>}
            <div className="calwiz-controls">{body}</div>
          </div>
        </div>
        <div className="calwiz-foot">
          <SyncBar toggle={false} />
          <div className="row">
            <Button onClick={cancel}>Cancel</Button>
            {step > 0 && <Button onClick={() => go(step - 1)}>Back</Button>}
            {step < STEPS.length - 1
              ? <Button primary disabled={!display} onClick={() => go(step + 1)}>Next</Button>
              : <Button primary disabled={saving || !name.trim()} onClick={finish}>{saving ? "Saving…" : "Save and apply"}</Button>}
          </div>
        </div>
      </div>
    </div>
  );
}
