// Spatial screen mapping: which part of the display each key shows.
//
// The panel summary (mode, a small picture of the sampled area, Open editor) sits in the Ambient
// Awareness layer's Sampling section. The editor shows a low-resolution live picture of the
// display with the sampled area (drag to move, corners to resize), every key's sampling point on
// it, and the keyboard with the colours those points would give. Key positions come from the
// device's real layout, through the same mapping function the lighting uses (ambient_mapping in
// the core), so what the editor shows is what the keys do. Settings are saved per display in the
// layer (and so per device profile).
import { useEffect, useMemo, useRef, useState, type PointerEvent as RPE, type ReactNode } from "react";
import { Button, Check, Segmented, Select, Slider } from "../components/Controls";
import { Close, Reset } from "../components/Icons";
import { DeviceCanvas } from "../devices/DeviceCanvas";
import type { DeviceInfo } from "../types";
import {
  api, defaultMapping, displayKey, mappingOf, mappingSource, sanitizeMapping,
  type AmbientParams, type Hex, type MapMode, type MappedPoint, type ScreenMapping, type ScreenSnapshot,
} from "./api";
import type { DisplayInfo } from "./calibration";
import { hasBackend } from "../backend";

export const MAP_MODES: { id: MapMode; label: string; title: string }[] = [
  { id: "full", label: "Full screen", title: "The whole display across the whole lighting area, stretched to fit (default)" },
  { id: "fit", label: "Keep ratio", title: "The whole display at its own proportions; keys beyond it stay off" },
  { id: "fill", label: "Fill", title: "The lighting area filled at the display's proportions; the display's overhang is cropped" },
  { id: "custom", label: "Custom", title: "A region of the display you choose" },
];

const MODE_HINT: Record<MapMode, string> = {
  full: "The whole display is spread across every key. Nothing is left out; proportions are compressed to the keyboard's shape.",
  fit: "The display keeps its proportions. Keys beyond its edges have nothing to show and stay off.",
  fill: "Every key is used and the display keeps its proportions, so its top and bottom (or sides) are cropped.",
  custom: "Only the region you choose is spread across the keys. Drag it on the display picture, or resize it from its corners.",
};

/** Board aspect (width / height of the lighting area) as the core computes it. */
export const boardAspect = (d: DeviceInfo | undefined) => (d?.layout ? Math.max(0.1, d.layout.width) / Math.max(0.1, d.layout.height) : 2.5);

/** A low-resolution picture of the display, refreshed twice a second while shown. It reuses the
 *  frames the ambient sampler analyses anyway; nothing extra is captured at full resolution. */
export function useSnapshot(params: AmbientParams, on: boolean) {
  const [snap, setSnap] = useState<ScreenSnapshot | null>(null);
  const json = JSON.stringify({ display: params.display, black_bars: params.black_bars, performance: params.performance, rate: params.rate });
  useEffect(() => {
    if (!on || !hasBackend()) return;
    let live = true;
    const p = { ...params };
    const poll = () => {
      if (document.visibilityState === "hidden") return;
      api.ambientSnapshot(p).then((s) => live && setSnap(s)).catch(() => {});
    };
    poll();
    const id = window.setInterval(poll, 500);
    return () => { live = false; window.clearInterval(id); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [json, on]);
  return snap;
}

/** Where each LED samples, from the core. */
export function useMapped(device: string | undefined, params: AmbientParams, aspect: number) {
  const [pts, setPts] = useState<MappedPoint[] | null>(null);
  const json = JSON.stringify({ m: mappingOf(params), d: params.display, mode: params.mode, aspect });
  useEffect(() => {
    if (!device || !hasBackend()) return;
    let live = true;
    const t = window.setTimeout(() => {
      api.ambientMapping(device, params, aspect).then((p) => live && setPts(p)).catch(() => live && setPts(null));
    }, 40);
    return () => { live = false; window.clearTimeout(t); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [device, json]);
  return pts;
}

const hex = (n: number) => Math.round(Math.max(0, Math.min(255, n))).toString(16).padStart(2, "0");
const rgbOf = (c: Hex) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16) || 0);

/** Approximate colour of one key from the snapshot (Gaussian average of the mosaic cells inside
 *  the sampled area). The lighting itself also weighs vivid colours more; this is a preview. */
export function sampleKey(s: ScreenSnapshot, p: MappedPoint): Hex {
  if (!p.mapped) return "#000000";
  const clip = p.clip ?? [0, 0, 1, 1];
  let r = 0, g = 0, b = 0, w = 0;
  for (let y = 0; y < s.rows; y++) {
    const v = (y + 0.5) / s.rows;
    if (v < clip[1] - 1e-4 || v > clip[3] + 1e-4) continue;
    for (let x = 0; x < s.cols; x++) {
      const u = (x + 0.5) / s.cols;
      if (u < clip[0] - 1e-4 || u > clip[2] + 1e-4) continue;
      const dx = (u - p.x) / Math.max(1e-3, p.rx), dy = (v - p.y) / Math.max(1e-3, p.ry);
      const k = Math.exp(-0.5 * (dx * dx + dy * dy));
      if (k < 0.01) continue;
      const c = rgbOf(s.cells[y * s.cols + x] ?? "#000000");
      r += c[0] * k; g += c[1] * k; b += c[2] * k; w += k;
    }
  }
  if (w <= 0) {
    const x = Math.min(s.cols - 1, Math.max(0, Math.floor(p.x * s.cols)));
    const y = Math.min(s.rows - 1, Math.max(0, Math.floor(p.y * s.rows)));
    return s.cells[y * s.cols + x] ?? "#000000";
  }
  return `#${hex(r / w)}${hex(g / w)}${hex(b / w)}`;
}

/** The display picture: the snapshot drawn smoothly into a canvas. */
function DisplayPicture({ snap, aspect }: { snap: ScreenSnapshot | null; aspect: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current;
    if (!c || !snap) return;
    const small = document.createElement("canvas");
    small.width = snap.cols;
    small.height = snap.rows;
    const sctx = small.getContext("2d")!;
    const img = sctx.createImageData(snap.cols, snap.rows);
    snap.cells.forEach((h, i) => { const [r, g, b] = rgbOf(h); img.data.set([r, g, b, 255], i * 4); });
    sctx.putImageData(img, 0, 0);
    const ctx = c.getContext("2d")!;
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    ctx.clearRect(0, 0, c.width, c.height);
    ctx.drawImage(small, 0, 0, c.width, c.height);
  }, [snap]);
  return (
    <div className="smap-display" style={{ aspectRatio: `${aspect}` }}>
      <canvas ref={ref} width={320} height={Math.round(320 / Math.max(0.2, aspect))} aria-hidden />
      {!snap && <span className="smap-nopic">{hasBackend() ? "Waiting for the display picture…" : "No display picture without the core"}</span>}
    </div>
  );
}

/** Small picture for the panel: the display and the part the keys cover. */
export function MappingSummary({ params, device, displays, onChange, onOpen }: {
  params: AmbientParams;
  device: DeviceInfo | undefined;
  displays: DisplayInfo[];
  onChange: (m: ScreenMapping, commit?: boolean) => void;
  onOpen: () => void;
}) {
  const m = mappingOf(params);
  const d = displays.find((x) => x.id === params.display) ?? displays.find((x) => x.primary);
  const sa = d ? d.width / Math.max(1, d.height) : 16 / 9;
  const [cx, cy, w, h] = mappingSource(m, sa, boardAspect(device));
  return (
    <div className="smap-summary">
      <Segmented items={MAP_MODES} value={m.mode} onChange={(mode) => onChange({ ...m, mode }, true)} />
      <p className="muted small">{MODE_HINT[m.mode]}</p>
      <button type="button" className="smap-mini" onClick={onOpen} aria-label="Open the screen mapping editor" style={{ aspectRatio: `${sa}` }}>
        <span className="smap-mini-area" style={{ left: `${(cx - w / 2) * 100}%`, top: `${(cy - h / 2) * 100}%`, width: `${w * 100}%`, height: `${h * 100}%` }} />
        {(m.flip_x || m.flip_y) && <span className="smap-mini-flag">{[m.flip_x && "Mirrored", m.flip_y && "Upside down"].filter(Boolean).join(", ")}</span>}
      </button>
      <Button onClick={onOpen}>Open mapping editor</Button>
    </div>
  );
}

type Drag = { kind: "move" | "nw" | "ne" | "sw" | "se"; x: number; y: number; start: [number, number, number, number] };

export function ScreenMappingEditor({ params, devices, desk, displays, onChange, onClose }: {
  params: AmbientParams;
  devices: DeviceInfo[];
  /** Desk scene: offers spanning one display across the whole desk. */
  desk?: boolean;
  displays: DisplayInfo[];
  onChange: (p: Partial<AmbientParams>, commit?: boolean) => void;
  onClose: () => void;
}) {
  const [devId, setDevId] = useState(devices[0]?.id);
  const device = devices.find((d) => d.id === devId) ?? devices[0];
  const snap = useSnapshot(params, true);
  const disp = displays.find((x) => x.id === params.display) ?? displays.find((x) => x.primary);
  const aspect = snap?.aspect ?? (disp ? disp.width / Math.max(1, disp.height) : 16 / 9);
  const m = mappingOf(params);
  const ba = boardAspect(device);
  const pts = useMapped(device?.id, params, aspect);
  const [sel, setSel] = useState<number | null>(null);
  const area = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);

  const set = (next: ScreenMapping, commit = true) => {
    const key = displayKey(params);
    onChange({ mode: "spatial", mappings: { ...(params.mappings ?? {}), [key]: sanitizeMapping(next) } }, commit);
  };
  const [cx, cy, w, h] = mappingSource(m, aspect, ba);

  // Dragging works on the drawn rectangle; the result is written back as offset and scale (or,
  // in Custom mode, as the region itself).
  const toMapping = (x0: number, y0: number, x1: number, y1: number, kind: Drag["kind"]): ScreenMapping => {
    const nx0 = Math.min(x0, x1), nx1 = Math.max(x0, x1), ny0 = Math.min(y0, y1), ny1 = Math.max(y0, y1);
    if (m.mode === "custom" && kind !== "move") {
      return { ...m, region: [nx0, ny0, nx1, ny1], offset: [0, 0], scale: [1, 1], zoom: 1 };
    }
    const [bx, by, bw, bh] = mappingSource({ ...m, offset: [0, 0], scale: [1, 1], zoom: 1 }, aspect, ba);
    const ncx = (nx0 + nx1) / 2, ncy = (ny0 + ny1) / 2;
    let sx = ((nx1 - nx0) * m.zoom) / bw, sy = ((ny1 - ny0) * m.zoom) / bh;
    if (m.lock_aspect) sy = sx;
    if (kind === "move") { sx = m.scale[0]; sy = m.scale[1]; }
    return { ...m, offset: [ncx - bx, ncy - by], scale: [sx, sy] };
  };
  const onDown = (kind: Drag["kind"]) => (e: RPE) => {
    e.stopPropagation();
    (e.target as Element).setPointerCapture?.(e.pointerId);
    drag.current = { kind, x: e.clientX, y: e.clientY, start: [cx - w / 2, cy - h / 2, cx + w / 2, cy + h / 2] };
  };
  const onMove = (e: RPE) => {
    const d = drag.current;
    const el = area.current;
    if (!d || !el) return;
    const r = el.getBoundingClientRect();
    const dx = (e.clientX - d.x) / r.width, dy = (e.clientY - d.y) / r.height;
    let [x0, y0, x1, y1] = d.start;
    if (d.kind === "move") { x0 += dx; x1 += dx; y0 += dy; y1 += dy; }
    if (d.kind.includes("w")) x0 += dx;
    if (d.kind.includes("e")) x1 += dx;
    if (d.kind.includes("n")) y0 += dy;
    if (d.kind.includes("s")) y1 += dy;
    if (x1 - x0 < 0.05 || y1 - y0 < 0.05) return;
    set(toMapping(x0, y0, x1, y1, d.kind), false);
  };
  const onUp = () => {
    if (!drag.current) return;
    drag.current = null;
    set(m, true);
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const colors = useMemo(() => {
    if (!pts || !device?.layout) return undefined;
    const out: (string | undefined)[] = Array(device.layout.led_slots).fill("#000000");
    for (const p of pts) out[p.slot] = snap ? sampleKey(snap, p) : p.mapped ? "#3a3a3a" : "#000000";
    return out;
  }, [pts, snap, device]);
  const unmapped = pts?.filter((p) => !p.mapped).length ?? 0;
  const selPt = sel != null ? pts?.find((p) => p.slot === sel) : undefined;
  const selKey = sel != null ? device?.layout?.keys.find((k) => k.led === sel) : undefined;

  const displayOptions = [
    { value: "", label: "Primary display" },
    ...displays.map((d) => ({ value: d.id, label: `${d.name} · ${d.width}×${d.height}${d.primary ? " · Primary" : ""}` })),
  ];

  return (
    <div className="modal-back calwiz-back" role="presentation" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="calwiz smap" role="dialog" aria-modal="true" aria-label="Screen mapping">
        <div className="calwiz-head">
          <h3 className="card-title">Screen mapping</h3>
          <button className="iconbtn" onClick={onClose} aria-label="Close"><Close size={12} /></button>
        </div>
        <div className="smap-body">
          <div className="smap-stage">
            <div className="smap-row">
              <Select value={params.display ?? ""} width={280} options={displayOptions} onChange={(v) => onChange({ display: v || null })} />
              {devices.length > 1 && (
                <Select value={device?.id ?? ""} width={220} options={devices.map((d) => ({ value: d.id, label: d.name }))} onChange={setDevId} />
              )}
            </div>
            <div className="smap-canvas" onPointerMove={onMove} onPointerUp={onUp} onPointerCancel={onUp}>
              <div className="smap-frame" ref={area} style={{ aspectRatio: `${aspect}`, width: `min(100%, calc(34vh * ${aspect}))` }}>
                <DisplayPicture snap={snap} aspect={aspect} />
                <div className={`smap-area${m.mode === "fit" ? " fit" : ""}`} onPointerDown={onDown("move")}
                  style={{ left: `${(cx - w / 2) * 100}%`, top: `${(cy - h / 2) * 100}%`, width: `${w * 100}%`, height: `${h * 100}%` }}
                  role="slider" aria-label="Sampled area: drag to move" aria-valuetext={`${Math.round(w * 100)}% by ${Math.round(h * 100)}% of the display`}>
                  {(["nw", "ne", "sw", "se"] as const).map((k) => <span key={k} className={`smap-handle ${k}`} onPointerDown={onDown(k)} />)}
                  <span className="smap-area-label">{m.flip_x || m.flip_y ? "Flipped · " : ""}{device?.name ?? "Keys"}</span>
                </div>
                {pts?.filter((p) => p.mapped).map((p) => (
                  <span key={p.slot} className={`smap-pt${p.slot === sel ? " on" : ""}`}
                    style={{ left: `${p.x * 100}%`, top: `${p.y * 100}%`, background: colors?.[p.slot] ?? "#888" }} />
                ))}
                {selPt?.mapped && (
                  <span className="smap-reach" style={{
                    left: `${(selPt.x - 2 * selPt.rx) * 100}%`, top: `${(selPt.y - 2 * selPt.ry) * 100}%`,
                    width: `${4 * selPt.rx * 100}%`, height: `${4 * selPt.ry * 100}%`,
                  }} />
                )}
              </div>
            </div>
            <div className="smap-keys">
              {device && <DeviceCanvas device={device} colors={colors} width="100%" tint={0.5} mode="press"
                outlined={sel != null ? new Set([sel]) : undefined} onPress={(slot) => setSel(slot === sel ? null : slot)} />}
              <p className="muted small" role="status">
                {selKey ? `${selKey.label || selKey.id}: ${selPt?.mapped ? `samples around ${Math.round(selPt.x * 100)}% across, ${Math.round(selPt.y * 100)}% down the display` : "outside the display, stays off"}.`
                  : "Click a key to see the part of the display it samples."}
                {" "}{unmapped ? `${unmapped} key${unmapped === 1 ? "" : "s"} fall outside the display and stay off.` : pts ? "Every key shows part of the display." : ""}
                {" "}Preview colours are approximate.
              </p>
            </div>
          </div>
          <div className="smap-side">
            <Section title="Mode">
              <div className="smap-modes" role="radiogroup" aria-label="Mapping mode">
                {MAP_MODES.map((x) => (
                  <button key={x.id} role="radio" aria-checked={m.mode === x.id} className={`smap-mode${m.mode === x.id ? " on" : ""}`} title={x.title}
                    onClick={() => set({ ...m, mode: x.id })}>{x.label}</button>
                ))}
              </div>
              <p className="muted small">{MODE_HINT[m.mode]}</p>
            </Section>
            <Section title="Position">
              <Slider label="Horizontal" value={Math.round(m.offset[0] * 100)} min={-100} max={100} format={(v) => `${v > 0 ? "+" : ""}${v}%`} onChange={(v) => set({ ...m, offset: [v / 100, m.offset[1]] }, false)} />
              <Slider label="Vertical" value={Math.round(m.offset[1] * 100)} min={-100} max={100} format={(v) => `${v > 0 ? "+" : ""}${v}%`} onChange={(v) => set({ ...m, offset: [m.offset[0], v / 100] }, false)} />
            </Section>
            <Section title="Size">
              <Slider label="Horizontal scale" value={Math.round(m.scale[0] * 100)} min={20} max={300} format={(v) => `${v}%`} onChange={(v) => set({ ...m, scale: [v / 100, m.lock_aspect ? v / 100 : m.scale[1]] }, false)} />
              <Slider label="Vertical scale" value={Math.round(m.scale[1] * 100)} min={20} max={300} format={(v) => `${v}%`} disabled={m.lock_aspect} reason="Locked to the horizontal scale"
                onChange={(v) => set({ ...m, scale: [m.scale[0], v / 100] }, false)} />
              <Check checked={m.lock_aspect} label="Lock aspect ratio" onChange={(v) => set({ ...m, lock_aspect: v, scale: v ? [m.scale[0], m.scale[0]] : m.scale })} />
              <Slider label="Zoom" value={Math.round(m.zoom * 100)} min={100} max={400} format={(v) => `${v}%`} onChange={(v) => set({ ...m, zoom: v / 100 }, false)} />
            </Section>
            <Section title="Orientation">
              <Check checked={m.flip_x} label="Flip horizontally" onChange={(v) => set({ ...m, flip_x: v })} />
              <Check checked={m.flip_y} label="Flip vertically" onChange={(v) => set({ ...m, flip_y: v })} />
              {desk && <Check checked={m.span_desk} label="Span the display across the whole desk" onChange={(v) => set({ ...m, span_desk: v })} />}
            </Section>
            <div className="row wrap">
              <button className="btn" onClick={() => set(defaultMapping())}><Reset size={14} /> Reset to full screen</button>
            </div>
            <p className="muted small">Saved for {disp ? disp.name : "the primary display"} on this layer. Other displays keep their own mapping.</p>
          </div>
        </div>
      </div>
    </div>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return <section className="smap-section"><h4>{title}</h4>{children}</section>;
}
