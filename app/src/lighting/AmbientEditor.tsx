// Chroma Studio properties for an Ambient Awareness layer: DISPLAY, SAMPLING, APPEARANCE,
// MOTION, PERFORMANCE. Screen capture and analysis run in the Peripheral Studio core; this panel
// only shows a few numbers about it (no screen image reaches the interface).
import { useEffect, useState, type ReactNode } from "react";
import { BubbleSlider, Check, PillSwitch, Select } from "../components/Controls";
import { defaultMono, defaultTone, withAmbientDefaults, type AmbientParams, type DarkScene, type MonoMode, type MonoParams, type Performance, type ResponseCurve, type SamplingMode } from "./api";
import { calApi, type AmbientStatus, type DisplayInfo } from "./calibration";
import { PanelSection } from "./EffectEditor";

const MODES: { value: SamplingMode; label: string; hint: string }[] = [
  { value: "spatial", label: "Spatial screen mapping", hint: "Each key shows the part of the screen at the same place: left keys follow the left of the screen." },
  { value: "dominant", label: "Dominant color", hint: "The whole keyboard takes the screen's most prominent colour." },
  { value: "average", label: "Average color", hint: "The whole keyboard takes the plain average of the screen." },
  { value: "edges", label: "Screen edge sampling", hint: "Keys follow the nearest edge of the screen, like bias lighting." },
  { value: "region", label: "Custom screen region", hint: "Maps one rectangle of the screen onto this layer's keys. Use several layers with different keys for several regions." },
];

const PERF: { id: Performance; label: string; title: string }[] = [
  { id: "eco", label: "Eco", title: "10 samples per second" },
  { id: "balanced", label: "Balanced", title: "24 samples per second" },
  { id: "high", label: "High", title: "Up to 60 samples per second" },
  { id: "custom", label: "Custom", title: "Choose the rate" },
];

function Prop({ label, children, tip }: { label: string; children: ReactNode; tip?: string }) {
  return (
    <div className="cs-prop" title={tip}>
      <span className="cs-prop-label">{label}{tip && <span className="amb-tip" aria-label={tip}>?</span>}</span>
      {children}
    </div>
  );
}

/** Slider + exact number + reset for one tone control. Values are shown as whole numbers. */
function Tune({ label, tip, value, min, max, scale, unit = "%", reset, onChange }: {
  label: string; tip: string; value: number; min: number; max: number; scale: number; unit?: string; reset: number;
  onChange: (v: number, commit: boolean) => void;
}) {
  const shown = Math.round(value * scale);
  const [text, setText] = useState(String(shown));
  useEffect(() => setText(String(shown)), [shown]);
  const commitText = () => {
    const n = Number(text);
    if (Number.isFinite(n)) onChange(Math.max(min, Math.min(max, Math.round(n))) / scale, true);
    else setText(String(shown));
  };
  const fmt = (v: number) => (unit === "%" ? `${v}%` : (v / scale).toFixed(2));
  return (
    <Prop label={label} tip={tip}>
      <div className="amb-tune">
        <BubbleSlider value={shown} min={min} max={max} onChange={(v) => onChange(v / scale, false)} format={fmt} />
        <input className="amb-num" type="number" min={min} max={max} value={text} aria-label={`${label} value`}
          onChange={(e) => setText(e.target.value)} onBlur={commitText} onKeyDown={(e) => e.key === "Enter" && commitText()} />
        <button type="button" className="amb-reset" title={`Reset to ${fmt(Math.round(reset * scale))}`} disabled={shown === Math.round(reset * scale)}
          onClick={() => onChange(reset, true)}>Reset</button>
      </div>
    </Prop>
  );
}

const pct = (v: number) => `${v}%`;

export function AmbientEditor({ params: raw, onChange, mono = false }: {
  params: AmbientParams;
  onChange: (p: Partial<AmbientParams>, commit?: boolean) => void;
  /** Single-zone white keyboard: white-area detection or screen luminance instead of colours. */
  mono?: boolean;
}) {
  // Layers saved before the tone controls existed lack those fields.
  const params = withAmbientDefaults(raw);
  const tone = defaultTone();
  const [advanced, setAdvanced] = useState(false);
  const [displays, setDisplays] = useState<DisplayInfo[]>([]);
  const [status, setStatus] = useState<AmbientStatus | null>(null);

  useEffect(() => {
    calApi.displays().then(setDisplays).catch(() => {});
  }, []);
  // A few numbers about the running sampler, once a second while this panel is open.
  const want = params.display ?? "primary";
  useEffect(() => {
    let live = true;
    const poll = () => calApi.ambientStatus().then((s) => live && setStatus(s.find((x) => x.request === want) ?? null)).catch(() => {});
    poll();
    const t = setInterval(poll, 1000);
    return () => { live = false; clearInterval(t); };
  }, [want]);

  const missing = params.display && !displays.some((d) => d.id === params.display);
  const displayOptions = [
    { value: "", label: "Automatic (primary display)" },
    ...displays.map((d) => ({ value: d.id, label: `${d.name} · ${d.width}×${d.height}${d.primary ? " · Primary" : ""}` })),
    ...(missing ? [{ value: params.display!, label: "Selected display (not connected)" }] : []),
  ];
  const mode = MODES.find((m) => m.value === params.mode) ?? MODES[0];
  const r = params.region;
  const setRegion = (i: number, v: number) => {
    const n = [...r] as AmbientParams["region"];
    n[i] = v;
    // Keep at least 5 % between the edges.
    if (i === 0) n[2] = Math.max(n[2], v + 0.05);
    if (i === 1) n[3] = Math.max(n[3], v + 0.05);
    if (i === 2) n[0] = Math.min(n[0], v - 0.05);
    if (i === 3) n[1] = Math.min(n[1], v - 0.05);
    onChange({ region: n.map((x) => Math.max(0, Math.min(1, x))) as AmbientParams["region"] }, false);
  };

  let line: string;
  if (!status) line = "Not sampling. The screen is sampled only while this layer is visible and shown on the keyboard.";
  else if (status.paused) line = "Paused while the display is off.";
  else if (status.last_error && !status.display) line = `Waiting for the display: ${status.last_error}`;
  else {
    const d = status.display;
    const parts = [
      d ? `Sampling ${d.name}${status.fallback ? " (selected display not connected, using the primary display)" : ""}` : "Sampling",
      `${Math.round(status.effective_hz)} per second${status.limited_by ? ` (reduced: ${status.limited_by})` : ""}`,
      status.sample_ms ? `${status.sample_ms.toFixed(1)} ms each` : "",
      status.hdr ? "HDR" : "",
    ];
    line = parts.filter(Boolean).join(" · ");
  }

  return (
    <>
      <PanelSection title="Display">
        <Prop label="Screen">
          <Select value={params.display ?? ""} width={250} options={displayOptions} onChange={(v) => onChange({ display: v || null })} />
        </Prop>
        <p className="muted small" role="status">{line}</p>
        <p className="muted small">The screen is analysed on this computer at low resolution. Nothing is recorded, stored or sent anywhere.</p>
      </PanelSection>

      {mono && <MonoSection params={params} onChange={onChange} />}

      {!mono && <PanelSection title="Sampling">
        <Prop label="Mode">
          <Select value={params.mode} width={250} options={MODES.map((m) => ({ value: m.value, label: m.label }))} onChange={(v) => onChange({ mode: v })} />
        </Prop>
        <p className="muted small">{mode.hint}</p>
        {params.mode === "region" && (
          <>
            <Prop label="Left"><BubbleSlider value={Math.round(r[0] * 100)} min={0} max={95} onChange={(v) => setRegion(0, v / 100)} format={pct} /></Prop>
            <Prop label="Top"><BubbleSlider value={Math.round(r[1] * 100)} min={0} max={95} onChange={(v) => setRegion(1, v / 100)} format={pct} /></Prop>
            <Prop label="Right"><BubbleSlider value={Math.round(r[2] * 100)} min={5} max={100} onChange={(v) => setRegion(2, v / 100)} format={pct} /></Prop>
            <Prop label="Bottom"><BubbleSlider value={Math.round(r[3] * 100)} min={5} max={100} onChange={(v) => setRegion(3, v / 100)} format={pct} /></Prop>
            <div className="amb-region" aria-hidden>
              <span style={{ left: `${r[0] * 100}%`, top: `${r[1] * 100}%`, width: `${(r[2] - r[0]) * 100}%`, height: `${(r[3] - r[1]) * 100}%` }} />
            </div>
          </>
        )}
      </PanelSection>}

      {!mono && <PanelSection title="Appearance">
        <Prop label="Brightness" tip="The brightest the keys get. White on screen reaches this level.">
          <BubbleSlider value={Math.round(params.brightness * 100)} min={0} max={100} onChange={(v) => onChange({ brightness: v / 100 }, false)} format={pct} />
        </Prop>
        <Tune label="Saturation" tip="How colourful the keys are. 0% is greyscale, 100% is the screen's own colours, up to 300% for extra vivid colours. Greys, white and black are never tinted."
          value={params.saturation} min={0} max={300} scale={100} reset={tone.saturation} onChange={(v, c) => onChange({ saturation: v }, c)} />
        <Tune label="Vibrance" tip="Adds colour to muted colours only, leaving already vivid colours and greys unchanged."
          value={params.vibrance} min={0} max={100} scale={100} reset={tone.vibrance} onChange={(v, c) => onChange({ vibrance: v }, c)} />
        <Prop label="Color sensitivity" tip="Low: keys follow the plain average of their screen area. High: colourful parts win over white text and grey UI.">
          <BubbleSlider value={Math.round(params.sensitivity * 100)} min={0} max={100} onChange={(v) => onChange({ sensitivity: v / 100 }, false)} minLabel="All colours" maxLabel="Vivid colours" />
        </Prop>
        <Prop label="Dark scenes" tip="Follow: keys dim and turn off with the screen. Hold: keep the last colours while the whole screen is dark.">
          <PillSwitch<DarkScene> items={[{ id: "follow", label: "Follow", title: "Dim with the screen" }, { id: "hold", label: "Hold", title: "Keep the last colours while the screen is dark" }]}
            value={params.dark_scene} onChange={(v) => onChange({ dark_scene: v })} />
        </Prop>
        <Check checked={params.preserve_black} label="Preserve pure black (black areas stay off)" onChange={(v) => onChange({ preserve_black: v })} />
        <Check checked={params.black_bars} label="Ignore black bars (letterbox)" onChange={(v) => onChange({ black_bars: v })} />
        <button type="button" className="amb-adv-toggle" aria-expanded={advanced} onClick={() => setAdvanced((a) => !a)}>
          {advanced ? "▾" : "▸"} Advanced colour controls
        </button>
        {advanced && (
          <div className="amb-adv">
            <Tune label="Contrast" tip="Above 100% darkens dark tones and brightens light ones; black and white stay where they are."
              value={params.contrast} min={50} max={200} scale={100} reset={tone.contrast} onChange={(v, c) => onChange({ contrast: v }, c)} />
            <Tune label="Gamma" tip="Above 1.00 darkens mid tones, below 1.00 brightens them." unit="x"
              value={params.gamma} min={40} max={250} scale={100} reset={tone.gamma} onChange={(v, c) => onChange({ gamma: v }, c)} />
            <Tune label="Intensity" tip="Overall lightness gain before highlight protection."
              value={params.intensity} min={50} max={200} scale={100} reset={tone.intensity} onChange={(v, c) => onChange({ intensity: v }, c)} />
            <Tune label="Black threshold" tip="Screen areas darker than this are treated as black and switch the keys off. Raise it if near-black scenes still light the keys."
              value={params.black_threshold} min={0} max={40} scale={100} reset={tone.black_threshold} onChange={(v, c) => onChange({ black_threshold: v }, c)} />
            <Tune label="White threshold" tip="Screen areas at least this light reach full brightness."
              value={params.white_threshold} min={50} max={100} scale={100} reset={tone.white_threshold} onChange={(v, c) => onChange({ white_threshold: v }, c)} />
            <Tune label="Highlight protection" tip="Rolls off the brightest tones softly instead of clipping them, so bright colours keep their hue."
              value={params.highlight_protection} min={0} max={100} scale={100} reset={tone.highlight_protection} onChange={(v, c) => onChange({ highlight_protection: v }, c)} />
            <Tune label="Shadow protection" tip="Lifts dark (but not black) tones so dim scenes stay visible."
              value={params.shadow_protection} min={0} max={100} scale={100} reset={tone.shadow_protection} onChange={(v, c) => onChange({ shadow_protection: v }, c)} />
            <Tune label="Minimum brightness" tip="Keeps lit colours at least this bright. Black stays off while Preserve pure black is on."
              value={params.min_brightness} min={0} max={50} scale={100} reset={tone.min_brightness} onChange={(v, c) => onChange({ min_brightness: v }, c)} />
            {!params.preserve_black && params.min_brightness > 0 && (
              <p className="muted small">Black areas will glow at the minimum brightness because Preserve pure black is off.</p>
            )}
          </div>
        )}
      </PanelSection>}

      <PanelSection title="Motion">
        <Prop label="Smoothing"><BubbleSlider value={Math.round(params.smoothing * 100)} min={0} max={100} onChange={(v) => onChange({ smoothing: v / 100 }, false)} format={pct} /></Prop>
        <Prop label="Response speed"><BubbleSlider value={Math.round(params.response * 100)} min={0} max={100} onChange={(v) => onChange({ response: v / 100 }, false)} format={pct} /></Prop>
        <Prop label="Transition duration">
          <BubbleSlider value={Math.round(params.transition * 100)} min={5} max={200} onChange={(v) => onChange({ transition: v / 100 }, false)} format={(v) => `${(v / 100).toFixed(2)}s`} />
        </Prop>
        <p className="muted small">Smoothing calms small flickers; response speed decides how fast scene changes are followed.</p>
      </PanelSection>

      <PanelSection title="Performance">
        <PillSwitch<Performance> items={PERF} value={params.performance} onChange={(v) => onChange({ performance: v })} />
        {params.performance === "custom" && (
          <Prop label="Update rate"><BubbleSlider value={params.rate} min={5} max={60} onChange={(v) => onChange({ rate: v }, false)} format={(v) => `${v}/s`} /></Prop>
        )}
        <p className="muted small">
          {PERF.find((p) => p.id === params.performance)?.title}.{" "}
          {mono
            ? "The backlight changes level at most four times a second and only when the level changes; faster sampling only shortens the delay."
            : "The keyboard itself receives at most about 21 updates per second over the cable, its verified limit; faster sampling only shortens the delay."}{" "}
          Sampling slows down by itself when the computer is busy.
        </p>
      </PanelSection>
    </>
  );
}

const MONO_MODES: { id: MonoMode; label: string; title: string }[] = [
  { id: "white_area", label: "White areas", title: "Brightness follows how much of the screen is white (documents, web pages, light themes)" },
  { id: "luminance", label: "Screen brightness", title: "Brightness follows the average lightness of the whole screen" },
];
const CURVES: { value: ResponseCurve; label: string }[] = [
  { value: "linear", label: "Linear" },
  { value: "ease_in", label: "Slow start (needs more white)" },
  { value: "ease_out", label: "Fast start (a little white lights it)" },
  { value: "smooth", label: "Smooth (slow at both ends)" },
];

/** Monochrome Ambient: how screen content becomes one of the keyboard's brightness levels. */
function MonoSection({ params, onChange }: { params: AmbientParams; onChange: (p: Partial<AmbientParams>, commit?: boolean) => void }) {
  const m = params.mono;
  const d = defaultMono();
  const set = (patch: Partial<MonoParams>, commit = true) => onChange({ mono: { ...m, ...patch } }, commit);
  return (
    <PanelSection title="Brightness from screen">
      <Prop label="Detection" tip="White areas: the keyboard lights up while white or near-white content fills the screen. Screen brightness: it follows the whole screen's lightness.">
        <PillSwitch<MonoMode> items={MONO_MODES} value={m.mode} onChange={(v) => set({ mode: v })} />
      </Prop>
      {m.mode === "white_area" && (
        <>
          <Tune label="White level" tip="How light a neutral pixel must be to count as white."
            value={m.white_level} min={50} max={98} scale={100} reset={d.white_level} onChange={(v, c) => set({ white_level: v }, c)} />
          <Tune label="Tint tolerance" tip="How tinted a light pixel may be and still count as white. Raise it for warm or cool display modes."
            value={m.tolerance} min={2} max={40} scale={100} reset={d.tolerance} onChange={(v, c) => set({ tolerance: v }, c)} />
        </>
      )}
      <Tune label="Sensitivity" tip="Multiplies the detected amount: above 100% a smaller white area is enough for full brightness." unit="x"
        value={m.sensitivity} min={25} max={400} scale={100} reset={d.sensitivity} onChange={(v, c) => set({ sensitivity: v }, c)} />
      <Prop label="Response" tip="How the detected amount maps to brightness.">
        <Select value={m.curve} width={250} options={CURVES} onChange={(v) => set({ curve: v })} />
      </Prop>
      <Tune label="Gamma" tip="Above 1.00 needs more white before the keyboard brightens; below 1.00 brightens sooner." unit="x"
        value={m.gamma} min={40} max={250} scale={100} reset={d.gamma} onChange={(v, c) => set({ gamma: v }, c)} />
      <Tune label="Minimum" tip="Brightness when anything is detected."
        value={m.min} min={0} max={100} scale={100} reset={d.min} onChange={(v, c) => set({ min: v }, c)} />
      <Tune label="Maximum" tip="Brightness for a fully white screen."
        value={m.max} min={0} max={100} scale={100} reset={d.max} onChange={(v, c) => set({ max: v }, c)} />
      <p className="muted small">The keyboard has four levels (Off, Low, Medium, High). Brightness is rounded to the nearest level with a small dead band, so it does not flicker between two levels.</p>
    </PanelSection>
  );
}
