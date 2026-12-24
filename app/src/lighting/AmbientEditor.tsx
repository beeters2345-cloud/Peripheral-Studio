// Chroma Studio properties for an Ambient Awareness layer: DISPLAY, SAMPLING, APPEARANCE,
// MOTION, PERFORMANCE. Screen capture and analysis run in the Peripheral Studio core; this panel
// only shows a few numbers about it (no screen image reaches the interface).
import { Caret } from "../components/Icons";
import { Collapse } from "../components/Motion";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { BubbleSlider, Check, PillSwitch, Select } from "../components/Controls";
import { defaultMono, defaultTone, withAmbientDefaults, type AmbientParams, type DarkScene, type MonoMode, type MonoParams, type Performance, type ResponseCurve, type SamplingMode } from "./api";
import { calApi, type AmbientStatus, type DisplayInfo, type MonoStatus } from "./calibration";
import { LEVEL_NAMES } from "./api";
import { PanelSection } from "./EffectEditor";
import { MappingSummary, ScreenMappingEditor } from "./ScreenMappingEditor";
import { displayKey, sanitizeMapping, type ScreenMapping } from "./api";
import type { DeviceInfo } from "../types";

const MODES: { value: SamplingMode; label: string; hint: string }[] = [
  { value: "spatial", label: "Spatial screen mapping", hint: "Each key shows the part of the screen at the same place: left keys follow the left of the screen." },
  // Older layers: a custom rectangle, now the Custom mode of spatial mapping.
  { value: "region", label: "Spatial screen mapping", hint: "Each key shows the part of the screen at the same place." },
  { value: "dominant", label: "Dominant color", hint: "The whole keyboard takes the screen's most prominent colour." },
  { value: "average", label: "Average color", hint: "The whole keyboard takes the plain average of the screen." },
  { value: "edges", label: "Screen edge sampling", hint: "Keys follow the nearest edge of the screen, like bias lighting." },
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

export function AmbientEditor({ params: raw, onChange, mono = false, devices = [], desk = false }: {
  params: AmbientParams;
  onChange: (p: Partial<AmbientParams>, commit?: boolean) => void;
  /** Single-zone white keyboard: white-area detection or screen luminance instead of colours. */
  mono?: boolean;
  /** The devices this layer lights (for the screen mapping editor). */
  devices?: DeviceInfo[];
  /** A desk scene layer (several devices). */
  desk?: boolean;
}) {
  // Layers saved before the tone controls existed lack those fields.
  const params = withAmbientDefaults(raw);
  // A white single-zone keyboard among the devices this layer lights (desk scenes): its
  // screen-brightness settings live in the same layer.
  const monoDev = devices.find((d) => d.lighting?.kind === "monochrome");
  const tone = defaultTone();
  const [advanced, setAdvanced] = useState(false);
  const [mapping, setMapping] = useState(false);
  const setMap = (m: ScreenMapping, commit = true) =>
    onChange({ mode: "spatial", mappings: { ...(params.mappings ?? {}), [displayKey(params)]: sanitizeMapping(m) } }, commit);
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
    const t = setInterval(() => document.visibilityState !== "hidden" && poll(), 1000);
    return () => { live = false; clearInterval(t); };
  }, [want]);

  const missing = params.display && !displays.some((d) => d.id === params.display);
  const displayOptions = [
    { value: "", label: "Automatic (primary display)" },
    ...displays.map((d) => ({ value: d.id, label: `${d.name} · ${d.width}×${d.height}${d.primary ? " · Primary" : ""}` })),
    ...(missing ? [{ value: params.display!, label: "Selected display (not connected)" }] : []),
  ];
  const mode = MODES.find((m) => m.value === params.mode) ?? MODES[0];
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
      {mapping && <ScreenMappingEditor params={params} devices={devices} desk={desk} displays={displays} onChange={onChange} onClose={() => setMapping(false)} />}
      <PanelSection title="Display">
        <Prop label="Screen">
          <Select value={params.display ?? ""} width={250} options={displayOptions} onChange={(v) => onChange({ display: v || null })} />
        </Prop>
        <p className="muted small" role="status">{line}</p>
        <p className="muted small">The screen is analysed on this computer at low resolution. Nothing is recorded, stored or sent anywhere.</p>
      </PanelSection>

      {(mono || monoDev) && <MonoSection params={params} onChange={onChange} device={monoDev?.id ?? null} shared={!mono} />}

      {!mono && <PanelSection title="Sampling">
        <Prop label="Mode">
          <Select value={params.mode} width={250} options={MODES.map((m) => ({ value: m.value, label: m.label }))} onChange={(v) => onChange({ mode: v })} />
        </Prop>
        <p className="muted small">{mode.hint}</p>
        {(params.mode === "spatial" || params.mode === "region") && (
          <MappingSummary params={params} device={devices[0]} displays={displays} onChange={setMap} onOpen={() => setMapping(true)} />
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
          <Caret /> Advanced colour controls
        </button>
        <Collapse open={advanced}>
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
        </Collapse>
      </PanelSection>}

      {!mono && <PanelSection title="Motion">
        <Prop label="Smoothing"><BubbleSlider value={Math.round(params.smoothing * 100)} min={0} max={100} onChange={(v) => onChange({ smoothing: v / 100 }, false)} format={pct} /></Prop>
        <Prop label="Response speed"><BubbleSlider value={Math.round(params.response * 100)} min={0} max={100} onChange={(v) => onChange({ response: v / 100 }, false)} format={pct} /></Prop>
        <Prop label="Transition duration">
          <BubbleSlider value={Math.round(params.transition * 100)} min={5} max={200} onChange={(v) => onChange({ transition: v / 100 }, false)} format={(v) => `${(v / 100).toFixed(2)}s`} />
        </Prop>
        <p className="muted small">Smoothing calms small flickers; response speed decides how fast scene changes are followed.{monoDev ? " The white keyboard uses its own transition settings above." : ""}</p>
      </PanelSection>}

      <PanelSection title="Performance">
        <PillSwitch<Performance> items={PERF} value={params.performance} onChange={(v) => onChange({ performance: v })} />
        {params.performance === "custom" && (
          <Prop label="Update rate"><BubbleSlider value={params.rate} min={5} max={60} onChange={(v) => onChange({ rate: v }, false)} format={(v) => `${v}/s`} /></Prop>
        )}
        <p className="muted small">
          {PERF.find((p) => p.id === params.performance)?.title}.{" "}
          {mono
            ? "The backlight level is written only when it changes (at most ten times a second, each read back from the keyboard); faster sampling only shortens the delay."
            : "The keyboard itself receives at most about 21 updates per second over the cable, its verified limit; faster sampling only shortens the delay."}{" "}
          Sampling slows down by itself when the computer is busy.
        </p>
      </PanelSection>
    </>
  );
}

const MONO_MODES: { id: MonoMode; label: string; title: string }[] = [
  { id: "white_area", label: "White coverage", title: "Brightness follows how much of the screen is white or near white, weighted by how bright it is (documents, web pages, light themes)" },
  { id: "luminance", label: "Perceived brightness", title: "Brightness follows the perceived lightness of the whole screen, grey and coloured content included" },
];
const CURVES: { value: ResponseCurve; label: string }[] = [
  { value: "linear", label: "Linear (25% white → 25%)" },
  { value: "ease_in", label: "Slow start (needs more white)" },
  { value: "ease_out", label: "Fast start (a little white lights it)" },
  { value: "smooth", label: "Smooth (slow at both ends)" },
];

/**
 * Screen-controlled brightness for a white single-zone keyboard (ASUS TUF A14): the whole
 * selected display is measured, the result is a logical brightness, and the keyboard shows the
 * nearest of its real levels. `shared`: the layer also lights colour devices (desk scene).
 */
function MonoSection({ params, onChange, device, shared }: {
  params: AmbientParams;
  onChange: (p: Partial<AmbientParams>, commit?: boolean) => void;
  device: string | null;
  shared: boolean;
}) {
  const m = params.mono;
  const d = defaultMono();
  const set = (patch: Partial<MonoParams>, commit = true) => onChange({ mono: { ...m, ...patch } }, commit);
  const isDefault = (Object.keys(d) as (keyof MonoParams)[]).every((k) => m[k] === d[k]);
  return (
    <>
      <PanelSection title={shared ? "White backlight keyboard" : "Brightness from screen"}>
        {shared && <p className="muted small">These settings apply to the ASUS keyboard's white backlight; the colour devices use the settings below.</p>}
        {device && <MonoLive device={device} />}
        <Prop label="Detection mode" tip="White coverage: how much of the screen is white or near white, weighted by brightness. Perceived brightness: the overall lightness of the screen, grey and coloured content included.">
          <PillSwitch<MonoMode> items={MONO_MODES} value={m.mode} onChange={(v) => set({ mode: v })} />
        </Prop>
        <p className="muted small">The entire selected display is measured, at any resolution or Windows scaling. Letterbox detection and screen mapping do not crop it.</p>
        {m.mode === "white_area" && (
          <>
            <Tune label="White detection threshold" tip="How light a neutral pixel must be to count as white. Pixels between this and pure white count partly."
              value={m.white_level} min={50} max={98} scale={100} reset={d.white_level} onChange={(v, c) => set({ white_level: v }, c)} />
            <Tune label="Tint tolerance" tip="How tinted a light pixel may be and still count as white. Raise it for warm or cool display modes (Night light)."
              value={m.tolerance} min={2} max={40} scale={100} reset={d.tolerance} onChange={(v, c) => set({ tolerance: v }, c)} />
          </>
        )}
        <Tune label="Black screen threshold" tip="A detected amount below this counts as a black screen and switches the backlight off."
          value={m.black_threshold} min={0} max={20} scale={100} reset={d.black_threshold} onChange={(v, c) => set({ black_threshold: v }, c)} />
        <Tune label="Brightness sensitivity" tip="Multiplies the detected amount: above 1.00 a smaller white area is enough for full brightness." unit="x"
          value={m.sensitivity} min={25} max={400} scale={100} reset={d.sensitivity} onChange={(v, c) => set({ sensitivity: v }, c)} />
        <Prop label="Brightness response curve" tip="How the detected amount maps to brightness. Linear: 10% white asks for 10%, 50% for 50%.">
          <Select value={m.curve} width={250} options={CURVES} onChange={(v) => set({ curve: v })} />
        </Prop>
        <Tune label="Curve gamma" tip="Above 1.00 needs more white before the keyboard brightens; below 1.00 brightens sooner." unit="x"
          value={m.gamma} min={40} max={250} scale={100} reset={d.gamma} onChange={(v, c) => set({ gamma: v }, c)} />
        <Tune label="Minimum brightness" tip="Requested brightness as soon as anything above the black screen threshold is detected."
          value={m.min} min={0} max={100} scale={100} reset={d.min} onChange={(v, c) => set({ min: v }, c)} />
        <Tune label="Maximum brightness" tip="Requested brightness for a fully white screen."
          value={m.max} min={0} max={100} scale={100} reset={d.max} onChange={(v, c) => set({ max: v }, c)} />
      </PanelSection>
      <PanelSection title="Brightness transitions">
        <Tune label="Response speed" tip="Overall speed of brightness changes."
          value={m.response} min={0} max={100} scale={100} reset={d.response} onChange={(v, c) => set({ response: v }, c)} />
        <Tune label="Brightening speed" tip="How quickly the backlight follows when the screen gets whiter, relative to the response speed."
          value={m.rise} min={0} max={100} scale={100} reset={d.rise} onChange={(v, c) => set({ rise: v }, c)} />
        <Tune label="Dimming speed" tip="How quickly it follows when the screen gets darker. A black screen is always followed promptly."
          value={m.fall} min={0} max={100} scale={100} reset={d.fall} onChange={(v, c) => set({ fall: v }, c)} />
        <Tune label="Transition smoothness" tip="Calms small fluctuations (scrolling text, a blinking cursor) and sets how long a level is kept before stepping to a neighbouring one. Large changes are always followed at once."
          value={m.smoothness} min={0} max={100} scale={100} reset={d.smoothness} onChange={(v, c) => set({ smoothness: v }, c)} />
        <Tune label="Level hysteresis" tip="Dead band around each step between hardware levels, so a value near a step does not switch back and forth."
          value={m.hysteresis} min={0} max={15} scale={100} reset={d.hysteresis} onChange={(v, c) => set({ hysteresis: v }, c)} />
        <p className="muted small">This keyboard has four hardware levels (Off, Low, Medium, High) and no steps in between, so transitions are smoothed in the requested brightness and the backlight steps to the nearest level. Only a black screen switches it off; anything lit is at least Low. Nothing faster is simulated by switching levels quickly.</p>
        <div className="row wrap">
          <button type="button" className="btn" disabled={isDefault} onClick={() => onChange({ mono: defaultMono() })}>Reset to defaults</button>
        </div>
      </PanelSection>
    </>
  );
}

const HISTORY = 90; // samples at about 6 a second: 15 s
const pct0 = (v: number) => `${Math.round(v * 100)}%`;

/** Live numbers and a small response graph, polled only while visible. */
function MonoLive({ device }: { device: string }) {
  const [s, setS] = useState<MonoStatus | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const hist = useRef<MonoStatus[]>([]);
  useEffect(() => {
    let live = true;
    hist.current = [];
    const poll = () => {
      if (document.visibilityState === "hidden") return;
      calApi.monoStatus(device).then((v) => {
        if (!live) return;
        setErr(null);
        if (v) hist.current = [...hist.current.slice(-(HISTORY - 1)), v];
        setS(v);
      }).catch((e) => live && setErr(String(e?.message ?? e)));
    };
    poll();
    const t = window.setInterval(poll, 160);
    return () => { live = false; window.clearInterval(t); };
  }, [device]);

  if (err) return <p className="muted small">Live view: {err}</p>;
  if (!s) return <p className="muted small" role="status">Live view: waiting for the first screen measurement (the layer must be shown on the keyboard).</p>;
  const top = Math.max(1, s.levels - 1);
  const W = 300, H = 64;
  const x = (i: number) => (i / (HISTORY - 1)) * W;
  const y = (v: number) => H - 2 - v * (H - 4);
  const h = hist.current;
  const line = (f: (v: MonoStatus) => number) => h.map((v, i) => `${x(i + HISTORY - h.length).toFixed(1)},${y(f(v)).toFixed(1)}`).join(" ");
  const steps = h.map((v, i) => {
    const px = x(i + HISTORY - h.length), py = y(v.level / top);
    return `${i ? "L" : "M"}${px.toFixed(1)},${py.toFixed(1)} H${(px + W / (HISTORY - 1)).toFixed(1)}`;
  }).join(" ");
  const hw = s.hardware;
  return (
    <div className="mono-live" aria-label="Live screen brightness">
      <dl className="mono-nums">
        <div><dt>White coverage</dt><dd>{pct0(s.coverage)}</dd></div>
        <div><dt>Perceived brightness</dt><dd>{pct0(s.luminance)}</dd></div>
        <div><dt>Requested (logical)</dt><dd>{pct0(s.requested)}</dd></div>
        <div><dt>Hardware level</dt><dd>{LEVEL_NAMES[s.level] ?? s.level} · {pct0(s.level / top)}</dd></div>
      </dl>
      <svg className="mono-graph" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" role="img" aria-label="Requested brightness and hardware level over the last 15 seconds">
        {[1, 2].map((k) => <line key={k} x1={0} x2={W} y1={y(k / top)} y2={y(k / top)} className="mono-grid" />)}
        <polyline points={line((v) => v.coverage)} className="mono-cov" />
        <path d={steps} className="mono-level" />
        <polyline points={line((v) => v.requested)} className="mono-req" />
      </svg>
      <div className="mono-legend muted small">
        <span><i className="k-req" />Requested (smooth, any value)</span>
        <span><i className="k-level" />Physical level (Off, Low, Medium, High)</span>
        <span><i className="k-cov" />Measured</span>
      </div>
      <p className="muted small">{hw == null
        ? "The keyboard has not confirmed a level yet (output off or waiting for permission)."
        : hw === s.level ? `The keyboard reports ${LEVEL_NAMES[hw]}, read back after the last write.` : `The keyboard reports ${LEVEL_NAMES[hw]}; ${LEVEL_NAMES[s.level]} is being applied (or the Fn keys changed it).`}</p>
    </div>
  );
}
