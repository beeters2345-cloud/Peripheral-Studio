// Custom brightness effect (ps_rgb Keyframes): a timeline of brightness keyframes drawn as a curve.
// Click the graph to add a keyframe, drag one to move it, double-click (or right-click) to remove
// it. A playhead shows the live preview; on a monochrome keyboard the four hardware levels are
// marked so it is clear which level each part of the curve becomes.
import { useEffect, useRef, useState } from "react";
import { ColorPicker } from "../components/ColorPicker";
import { BubbleSlider, PillSwitch, Select } from "../components/Controls";
import { KEYFRAME_PRESETS, LEVEL_NAMES, type Interp, type Keyframe, type KeyframeParams, type Repeat, type Trigger } from "./api";
import { PanelSection } from "./EffectEditor";

const GW = 300, GH = 120, PADX = 8, PADY = 8;

function ease(u: number, interp: Interp) {
  switch (interp) {
    case "linear": return u;
    case "smooth": return u * u * (3 - 2 * u);
    case "ease_in_out": return 0.5 - 0.5 * Math.cos(u * Math.PI);
    case "step": return 0;
  }
}

/** Mirrors ps_rgb Keyframes `sample` (without the output range and random dimming). */
export function sampleKeys(keys: Keyframe[], x: number, interp: Interp) {
  const k = [...keys].sort((a, b) => a.at - b.at);
  if (!k.length) return 0;
  if (x <= k[0].at) return k[0].level;
  if (x >= k[k.length - 1].at) return k[k.length - 1].level;
  for (let i = 0; i < k.length - 1; i++) {
    const a = k[i], b = k[i + 1];
    if (x >= a.at && x <= b.at) {
      const u = (x - a.at) / Math.max(1e-6, b.at - a.at);
      return a.level + (b.level - a.level) * ease(u, interp);
    }
  }
  return 0;
}

const clamp01 = (v: number) => Math.max(0, Math.min(1, v));

export function KeyframeEditor({ params, onChange, mono }: {
  params: KeyframeParams;
  onChange: (p: Partial<KeyframeParams>, commit?: boolean) => void;
  /** Monochrome keyboard: no colour, levels marked. */
  mono?: boolean;
}) {
  const svg = useRef<SVGSVGElement>(null);
  const [drag, setDrag] = useState<number | null>(null);
  const [play, setPlay] = useState(0);
  const keys = params.keys;

  // Playhead: the phase the effect is at, for the preview graph only.
  useEffect(() => {
    let raf = 0;
    const t0 = performance.now();
    const tick = () => {
      const s = ((performance.now() - t0) / 1000) * Math.max(0.25, Math.min(4, params.speed));
      const c = s / Math.max(0.05, params.duration);
      const ph = params.repeat === "once" ? Math.min(1, c) : params.repeat === "ping_pong" ? (Math.floor(c) % 2 ? 1 - (c % 1) : c % 1) : c % 1;
      setPlay(ph);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [params.speed, params.duration, params.repeat]);

  const toX = (at: number) => PADX + at * (GW - PADX * 2);
  const toY = (lv: number) => PADY + (1 - lv) * (GH - PADY * 2);
  const fromEvent = (e: { clientX: number; clientY: number }) => {
    const r = svg.current!.getBoundingClientRect();
    const x = (((e.clientX - r.left) / r.width) * GW - PADX) / (GW - PADX * 2);
    const y = 1 - (((e.clientY - r.top) / r.height) * GH - PADY) / (GH - PADY * 2);
    return { at: clamp01(x), level: clamp01(y) };
  };

  const setKeys = (k: Keyframe[], commit = true) => onChange({ keys: [...k].sort((a, b) => a.at - b.at) }, commit);

  const startDrag = (i: number) => (e: React.PointerEvent) => {
    e.stopPropagation();
    e.preventDefault();
    setDrag(i);
    let cur = keys;
    const move = (ev: PointerEvent) => {
      const p = fromEvent(ev);
      cur = keys.map((k, j) => (j === i ? { at: Math.round(p.at * 100) / 100, level: Math.round(p.level * 100) / 100 } : k));
      onChange({ keys: cur }, false);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      setDrag(null);
      setKeys(cur);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const add = (e: React.MouseEvent) => {
    if (keys.length >= 16) return;
    const p = fromEvent(e);
    setKeys([...keys, { at: Math.round(p.at * 100) / 100, level: Math.round(p.level * 100) / 100 }]);
  };
  const remove = (i: number) => {
    if (keys.length <= 1) return;
    setKeys(keys.filter((_, j) => j !== i));
  };

  const N = 96;
  const lo = clamp01(params.min), hi = Math.max(lo, clamp01(params.max));
  const out = (v: number) => lo + (hi - lo) * v;
  const pts = Array.from({ length: N + 1 }, (_, i) => {
    const x = i / N;
    return `${toX(x).toFixed(1)},${toY(out(sampleKeys(keys, x, params.interp))).toFixed(1)}`;
  });
  const now = out(sampleKeys(keys, play, params.interp));
  const preset = KEYFRAME_PRESETS.find((p) => JSON.stringify(p.params.keys) === JSON.stringify(keys))?.id ?? "";

  return (
    <>
      <PanelSection title="Keyframes">
        <div className="cs-prop">
          <span className="cs-prop-label">Preset</span>
          <Select value={preset} width={220}
            options={[{ value: "", label: preset ? "Preset" : "Custom" }, ...KEYFRAME_PRESETS.map((p) => ({ value: p.id, label: p.label }))]}
            onChange={(id) => { const p = KEYFRAME_PRESETS.find((x) => x.id === id); if (p) onChange({ ...p.params }); }} />
        </div>
        <svg ref={svg} className="kf-graph" viewBox={`0 0 ${GW} ${GH}`} onDoubleClick={add} role="img"
          aria-label={`Brightness timeline with ${keys.length} keyframes`}>
          <rect x={PADX} y={PADY} width={GW - PADX * 2} height={GH - PADY * 2} className="kf-bg" />
          {mono
            ? [1, 2, 3].map((l) => <line key={l} x1={PADX} x2={GW - PADX} y1={toY((l - 0.5) / 3)} y2={toY((l - 0.5) / 3)} className="kf-level" />)
            : [0.25, 0.5, 0.75].map((l) => <line key={l} x1={PADX} x2={GW - PADX} y1={toY(l)} y2={toY(l)} className="kf-grid" />)}
          <polyline points={pts.join(" ")} className="kf-curve" />
          <line x1={toX(play)} x2={toX(play)} y1={PADY} y2={GH - PADY} className="kf-play" />
          {keys.map((k, i) => (
            <circle key={i} cx={toX(k.at)} cy={toY(out(k.level))} r={drag === i ? 6 : 5} className="kf-point"
              onPointerDown={startDrag(i)} onDoubleClick={(e) => { e.stopPropagation(); remove(i); }}
              onContextMenu={(e) => { e.preventDefault(); remove(i); }}>
              <title>{`${Math.round(k.at * 100)}% · ${Math.round(k.level * 100)}%`}</title>
            </circle>
          ))}
        </svg>
        <p className="muted small">
          Double-click the graph to add a keyframe, drag to move one, double-click or right-click one to remove it.
          {mono ? ` Now: ${LEVEL_NAMES[Math.min(3, Math.round(now * 3))]}. Dashed lines mark where the keyboard switches between its four levels.` : ""}
        </p>
      </PanelSection>
      <PanelSection title="Timing">
        <div className="cs-prop">
          <span className="cs-prop-label">Duration</span>
          <BubbleSlider value={Math.round(params.duration * 10)} min={2} max={300} onChange={(v) => onChange({ duration: v / 10 }, false)} format={(v) => `${(v / 10).toFixed(1)}s`} />
        </div>
        <div className="cs-prop">
          <span className="cs-prop-label">Speed</span>
          <BubbleSlider value={Math.round(params.speed * 100)} min={25} max={400} onChange={(v) => onChange({ speed: v / 100 }, false)} format={(v) => `${(v / 100).toFixed(2)}×`} />
        </div>
        <div className="cs-prop">
          <span className="cs-prop-label">Curve</span>
          <PillSwitch<Interp> items={[{ id: "linear", label: "Linear" }, { id: "smooth", label: "Smooth" }, { id: "ease_in_out", label: "Ease" }, { id: "step", label: "Step" }]}
            value={params.interp} onChange={(v) => onChange({ interp: v })} />
        </div>
        <div className="cs-prop">
          <span className="cs-prop-label">Repeat</span>
          <PillSwitch<Repeat> items={[{ id: "loop", label: "Loop" }, { id: "ping_pong", label: "Ping-pong" }, { id: "once", label: "Once" }]}
            value={params.repeat} onChange={(v) => onChange({ repeat: v })} />
        </div>
        <div className="cs-prop">
          <span className="cs-prop-label">Start</span>
          <PillSwitch<Trigger> items={[{ id: "always", label: "Always" }, { id: "key_press", label: "On key press" }]}
            value={params.trigger} onChange={(v) => onChange({ trigger: v })} />
        </div>
      </PanelSection>
      <PanelSection title="Range">
        <div className="cs-prop">
          <span className="cs-prop-label">Minimum</span>
          <BubbleSlider value={Math.round(params.min * 100)} min={0} max={100} onChange={(v) => onChange({ min: v / 100 }, false)} format={(v) => `${v}%`} />
        </div>
        <div className="cs-prop">
          <span className="cs-prop-label">Maximum</span>
          <BubbleSlider value={Math.round(params.max * 100)} min={0} max={100} onChange={(v) => onChange({ max: v / 100 }, false)} format={(v) => `${v}%`} />
        </div>
        <div className="cs-prop">
          <span className="cs-prop-label">Randomness</span>
          <BubbleSlider value={Math.round(params.random * 100)} min={0} max={100} onChange={(v) => onChange({ random: v / 100 }, false)} format={(v) => `${v}%`} />
        </div>
        {!mono && (
          <div className="cs-prop">
            <span className="cs-prop-label">Colour</span>
            <ColorPicker value={params.color} onChange={(c) => onChange({ color: c }, false)} />
          </div>
        )}
      </PanelSection>
    </>
  );
}
