// The adaptive calibration curve: the highest brightness the zone is given for every hue, as the
// Peripheral Studio core computes it (vivid colours solid, pastels dashed), with the calibration
// points on it. In the wizard it is also the spectrum timeline: click to jump to a hue, drag to
// select a range, and the cursor follows the running test.
import { useEffect, useMemo, useRef, useState, type PointerEvent as RPE } from "react";
import { adaptiveApi, hexRgb, hsvHex, NEUTRAL_SAT, type AdaptiveProfile } from "./adaptive";
import type { Hex } from "./api";

export const CURVE_STEPS = 72; // every 5°
const VIVID = Array.from({ length: CURVE_STEPS }, (_, i) => hsvHex((i * 360) / CURVE_STEPS, 1, 1));
const PASTEL = Array.from({ length: CURVE_STEPS }, (_, i) => hsvHex((i * 360) / CURVE_STEPS, 0.45, 1));
const val = (c: Hex) => Math.max(...hexRgb(c)) / 255;

export interface Curve { vivid: number[]; pastel: number[]; white: number }

/** Brightness limits (0..1) the core gives each hue for this profile; null until known. */
export function useAdaptiveCurve(adapter: string, profile: AdaptiveProfile | null, backend: boolean): Curve | null {
  const [curve, setCurve] = useState<Curve | null>(null);
  const json = profile ? JSON.stringify(profile) : null;
  useEffect(() => {
    if (!json || !backend) { setCurve(null); return; }
    let live = true;
    const t = window.setTimeout(() => {
      adaptiveApi.evaluate(adapter, JSON.parse(json), [...VIVID, ...PASTEL, "#ffffff"]).then((r) => {
        if (!live) return;
        // Limit = what the compensation leaves of the calibrated colour's brightness.
        const lim = (i: number) => { const c = val(r[i].calibrated); return c > 0 ? Math.min(1, val(r[i].compensated) / c) : 1; };
        setCurve({
          vivid: VIVID.map((_, i) => lim(i)),
          pastel: PASTEL.map((_, i) => lim(CURVE_STEPS + i)),
          white: lim(2 * CURVE_STEPS),
        });
      }).catch(() => live && setCurve(null));
    }, 90);
    return () => { live = false; window.clearTimeout(t); };
  }, [adapter, json, backend]);
  return curve;
}

/** Limit at any hue from the sampled curve (linear between samples, wrapping at 360°). */
export function curveAt(values: number[], hue: number) {
  const f = ((((hue % 360) + 360) % 360) / 360) * values.length;
  const i = Math.floor(f) % values.length;
  const j = (i + 1) % values.length;
  return values[i] + (values[j] - values[i]) * (f - Math.floor(f));
}

const W = 720, H = 120, PAD = 8;
const xOf = (hue: number) => (hue / 360) * W;
const yOf = (v: number) => PAD + (1 - v) * (H - 2 * PAD);

export function AdaptiveCurve({ profile, curve, cursor, selection, onPick, onSelect, onPoint, selectedPoint, compact }: {
  profile: AdaptiveProfile;
  curve: Curve | null;
  /** Current hue of a running test. */
  cursor?: number | null;
  /** Selected hue range [from, to] in degrees (to may be < from across red). */
  selection?: [number, number] | null;
  onPick?: (hue: number) => void;
  onSelect?: (range: [number, number] | null) => void;
  onPoint?: (id: string) => void;
  selectedPoint?: string | null;
  compact?: boolean;
}) {
  const svg = useRef<SVGSVGElement>(null);
  const drag = useRef<{ from: number; moved: boolean } | null>(null);
  const hueAt = (e: RPE) => {
    const r = svg.current!.getBoundingClientRect();
    return Math.max(0, Math.min(359.9, ((e.clientX - r.left) / Math.max(1, r.width)) * 360));
  };
  const path = (vals: number[]) => {
    const pts = [...vals, vals[0]].map((v, i) => `${(i * W) / vals.length},${yOf(v)}`);
    return `M${pts.join("L")}`;
  };
  const gradient = useMemo(() => Array.from({ length: 13 }, (_, i) => hsvHex(i * 30, 1, 1)), []);
  const vivid = profile.points.filter((p) => p.saturation >= NEUTRAL_SAT);
  const neutral = profile.points.filter((p) => p.saturation < NEUTRAL_SAT);
  const interactive = !!(onPick || onSelect);

  return (
    <div className={`adcurve${compact ? " compact" : ""}`}>
      <svg ref={svg} viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" role={interactive ? "slider" : "img"}
        aria-label="Highest brightness for each hue" aria-valuemin={interactive ? 0 : undefined} aria-valuemax={interactive ? 360 : undefined}
        aria-valuenow={interactive && cursor != null ? Math.round(cursor) : undefined}
        className={interactive ? "interactive" : undefined}
        onPointerDown={interactive ? (e) => {
          (e.target as Element).setPointerCapture?.(e.pointerId);
          drag.current = { from: hueAt(e), moved: false };
        } : undefined}
        onPointerMove={interactive ? (e) => {
          const d = drag.current;
          if (!d || !onSelect) return;
          const h = hueAt(e);
          if (Math.abs(h - d.from) > 3) d.moved = true;
          if (d.moved) onSelect([Math.min(d.from, h), Math.max(d.from, h)]);
        } : undefined}
        onPointerUp={interactive ? (e) => {
          const d = drag.current;
          drag.current = null;
          if (d && !d.moved) { onSelect?.(null); onPick?.(hueAt(e)); }
        } : undefined}>
        <defs>
          <linearGradient id="adcurve-hue" x1="0" x2="1" y1="0" y2="0">
            {gradient.map((c, i) => <stop key={i} offset={i / 12} stopColor={c} />)}
          </linearGradient>
        </defs>
        {[0.25, 0.5, 0.75].map((v) => <line key={v} x1={0} x2={W} y1={yOf(v)} y2={yOf(v)} className="adcurve-grid" />)}
        <rect x={0} y={H - 4} width={W} height={4} fill="url(#adcurve-hue)" />
        {selection && (selection[0] <= selection[1]
          ? <rect x={xOf(selection[0])} width={Math.max(2, xOf(selection[1]) - xOf(selection[0]))} y={0} height={H} className="adcurve-sel" />
          : <>
              <rect x={xOf(selection[0])} width={W - xOf(selection[0])} y={0} height={H} className="adcurve-sel" />
              <rect x={0} width={xOf(selection[1])} y={0} height={H} className="adcurve-sel" />
            </>)}
        {curve && <path d={path(curve.pastel)} className="adcurve-pastel" />}
        {curve && <path d={path(curve.vivid)} className="adcurve-vivid" />}
        {cursor != null && <line x1={xOf(cursor)} x2={xOf(cursor)} y1={0} y2={H} className="adcurve-cursor" />}
      </svg>
      {/* Points as HTML so they keep their shape whatever the curve's width. */}
      <div className="adcurve-points">
        {vivid.map((p) => (
          <button key={p.id} type="button" className={`adcurve-pt ${p.status}${selectedPoint === p.id ? " on" : ""}${p.saturation < 0.7 ? " pastel" : ""}`}
            style={{ left: `${(p.hue / 360) * 100}%`, top: `${(yOf(p.max) / H) * 100}%`, background: hsvHex(p.hue, p.saturation, 1) }}
            title={`${p.name}: ${Math.round(p.max * 100)}% (${p.status === "untested" ? "not tested" : p.status})`}
            onClick={onPoint ? () => onPoint(p.id) : undefined} tabIndex={onPoint ? 0 : -1} aria-label={`${p.name} ${Math.round(p.max * 100)}%`} />
        ))}
      </div>
      <div className="adcurve-foot">
        <span>0°</span>
        <span className="adcurve-legend">
          <span className="lg vivid" />Vivid
          <span className="lg pastel" />Pastel
          {neutral.length > 0 && <>· White {curve ? `${Math.round(curve.white * 100)}%` : `${Math.round(Math.min(...neutral.map((n) => n.max)) * 100)}%`}</>}
        </span>
        <span>360°</span>
      </div>
    </div>
  );
}
