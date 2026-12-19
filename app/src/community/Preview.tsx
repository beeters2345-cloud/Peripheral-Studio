// Live preview of a community effect before it is installed: the PSFX program runs here (the
// JavaScript twin of the engine) on a keyboard, a mouse and a mousepad laid out as a small desk,
// so one effect is seen crossing devices the way the desk view shows it. Nothing reaches a device.
// The animation stops when the preview is scrolled away or the window is hidden.
import { useEffect, useMemo, useRef, useState } from "react";
import { compile, PsfxError, type Inputs, type ParamInput, type Program } from "../../../community-kit/psfx.mjs";

type Led = { x: number; y: number; w: number; h: number; dev: number; lx: number; ly: number; round?: boolean };

/** A small desk in arbitrary units: a 75% keyboard, a mouse to its right, a mousepad below. */
function deskLeds(only?: "keyboard" | "mouse" | "mousepad"): { leds: Led[]; w: number; h: number; outlines: { x: number; y: number; w: number; h: number; r: number }[] } {
  const leds: Led[] = [];
  const outlines: { x: number; y: number; w: number; h: number; r: number }[] = [];
  const kb = { x: 4, y: 4, w: 152, h: 58 };
  const ms = { x: 166, y: 14, w: 24, h: 40 };
  const pad = { x: 0, y: 70, w: 196, h: 34 };
  const want = (k: string) => !only || only === k;
  if (want("keyboard")) {
    outlines.push({ ...kb, r: 4 });
    const rows: number[][] = [[1, ...Array(12).fill(1), 1], [...Array(13).fill(1), 2, 1], [1.5, ...Array(12).fill(1), 1.5, 1], [1.75, ...Array(11).fill(1), 2.25, 1], [2.25, ...Array(10).fill(1), 1.75, 1, 1], [1.25, 1.25, 1.25, 6.25, 1, 1, 1, 1, 1]];
    const u = (kb.w - 8) / 16;
    rows.forEach((r, ri) => {
      let x = 0;
      for (const w of r) {
        leds.push({ x: kb.x + 4 + x * u + 0.6, y: kb.y + 4 + ri * u * 1.02 + 0.6, w: w * u - 1.2, h: u - 1.2, dev: 0, lx: (x + w / 2) / 16, ly: (ri + 0.5) / 6 });
        x += w;
      }
    });
  }
  if (want("mouse")) {
    outlines.push({ ...ms, r: 11 });
    leds.push({ x: ms.x + 10.5, y: ms.y + 6, w: 3, h: 7, dev: 1, lx: 0.5, ly: 0.2 });
    leds.push({ x: ms.x + 8, y: ms.y + 26, w: 8, h: 8, dev: 1, lx: 0.5, ly: 0.75, round: true });
    for (let i = 0; i < 4; i++) leds.push({ x: ms.x + 1.5, y: ms.y + 12 + i * 5, w: 2, h: 4, dev: 1, lx: 0.05, ly: 0.3 + i * 0.12 });
    for (let i = 0; i < 4; i++) leds.push({ x: ms.x + ms.w - 3.5, y: ms.y + 12 + i * 5, w: 2, h: 4, dev: 1, lx: 0.95, ly: 0.3 + i * 0.12 });
  }
  if (want("mousepad")) {
    outlines.push({ ...pad, r: 3 });
    const n = 24;
    for (let i = 0; i < n; i++) leds.push({ x: pad.x + 2 + (i * (pad.w - 4)) / n, y: pad.y + pad.h - 4, w: (pad.w - 4) / n - 1, h: 2.5, dev: 2, lx: (i + 0.5) / n, ly: 0.95 });
    for (let i = 0; i < 6; i++) leds.push({ x: pad.x + pad.w - 4, y: pad.y + 2 + i * 4.6, w: 2.5, h: 3.6, dev: 2, lx: 0.98, ly: (i + 0.5) / 8 });
  }
  if (only) {
    const minX = Math.min(...outlines.map((o) => o.x)), minY = Math.min(...outlines.map((o) => o.y));
    const maxX = Math.max(...outlines.map((o) => o.x + o.w)), maxY = Math.max(...outlines.map((o) => o.y + o.h));
    for (const l of leds) { l.x -= minX; l.y -= minY; }
    for (const o of outlines) { o.x -= minX; o.y -= minY; }
    return { leds, outlines, w: maxX - minX, h: maxY - minY };
  }
  return { leds, outlines, w: 196, h: 104 };
}

export function compileEffect(source: string, params: Record<string, ParamInput>): { prog?: Program; error?: string } {
  try {
    return { prog: compile(source, params) };
  } catch (e) {
    return { error: e instanceof PsfxError ? e.message : String(e) };
  }
}

export function EffectPreview({ source, params, only, height = 150, label = true }: {
  source: string;
  params: Record<string, ParamInput>;
  only?: "keyboard" | "mouse" | "mousepad";
  height?: number;
  label?: boolean;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  const { prog, error } = useMemo(() => compileEffect(source, params), [source, params]);
  const scene = useMemo(() => deskLeds(only), [only]);
  const [visible, setVisible] = useState(true);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const io = new IntersectionObserver(([e]) => setVisible(e.isIntersecting));
    io.observe(el);
    return () => io.disconnect();
  }, []);

  useEffect(() => {
    const cv = ref.current;
    if (!cv || !prog) return;
    const ctx = cv.getContext("2d");
    if (!ctx) return;
    const dpr = window.devicePixelRatio || 1;
    const draw = (t: number, hit: { x: number; y: number; at: number; led: number }) => {
      const W = cv.clientWidth, H = cv.clientHeight;
      if (cv.width !== Math.round(W * dpr)) { cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr); }
      const s = Math.min(W / scene.w, H / scene.h) * dpr;
      const ox = (cv.width - scene.w * s) / 2, oy = (cv.height - scene.h * s) / 2;
      ctx.clearRect(0, 0, cv.width, cv.height);
      ctx.strokeStyle = "rgba(255,255,255,0.14)";
      ctx.lineWidth = dpr;
      for (const o of scene.outlines) { ctx.beginPath(); ctx.roundRect(ox + o.x * s, oy + o.y * s, o.w * s, o.h * s, o.r * s); ctx.stroke(); }
      const aspect = scene.w / scene.h;
      const counts = [0, 0, 0];
      scene.leds.forEach((l) => counts[l.dev]++);
      const idx = [0, 0, 0];
      const level = prog.usesAudio ? Math.max(0, 0.5 + 0.35 * Math.sin(t * 2.1) + 0.15 * Math.sin(t * 7.3)) : 0;
      scene.leds.forEach((l, k) => {
        const inp: Inputs = {
          x: (l.x + l.w / 2) / scene.w, y: (l.y + l.h / 2) / scene.h, lx: l.lx, ly: l.ly, aspect, t,
          i: idx[l.dev]++, n: counts[l.dev], size_w: l.w / scene.w, size_h: l.h / scene.h,
          press: k === hit.led ? t - hit.at : 1000, hit_x: hit.x, hit_y: hit.y, hit_age: hit.at > 0 ? t - hit.at : 1000, level,
        };
        const [r, g, b, a] = prog.run(inp);
        ctx.fillStyle = `rgba(${Math.round(r * 255)},${Math.round(g * 255)},${Math.round(b * 255)},${a})`;
        const x = ox + l.x * s, y = oy + l.y * s, w = l.w * s, h = l.h * s;
        ctx.beginPath();
        if (l.round) ctx.ellipse(x + w / 2, y + h / 2, w / 2, h / 2, 0, 0, Math.PI * 2);
        else ctx.roundRect(x, y, w, h, Math.min(w, h) * 0.18);
        ctx.fill();
      });
    };
    let raf = 0, last = 0;
    const t0 = performance.now();
    const hit = { x: 0.5, y: 0.5, at: -1000, led: -1 };
    const keys = scene.leds.map((l, i) => ({ l, i })).filter((x) => x.l.dev === 0);
    const loop = (now: number) => {
      raf = requestAnimationFrame(loop);
      if (now - last < 33) return; // 30 frames per second is plenty for a preview
      last = now;
      const t = (now - t0) / 1000;
      // Simulated key presses for effects that react to typing.
      if (prog.usesKeys && keys.length && t - hit.at > 1.3) {
        const k = keys[Math.floor(Math.random() * keys.length)];
        Object.assign(hit, { x: (k.l.x + k.l.w / 2) / scene.w, y: (k.l.y + k.l.h / 2) / scene.h, at: t, led: k.i });
      }
      draw(t, hit);
    };
    if (visible && document.visibilityState === "visible") raf = requestAnimationFrame(loop);
    else draw(1, hit);
    const onVis = () => { cancelAnimationFrame(raf); if (document.visibilityState === "visible" && visible) raf = requestAnimationFrame(loop); };
    document.addEventListener("visibilitychange", onVis);
    return () => { cancelAnimationFrame(raf); document.removeEventListener("visibilitychange", onVis); };
  }, [prog, scene, visible]);

  if (error) return <div className="cm-preview cm-preview-error" style={{ height }}><span className="muted small">This effect does not compile: {error}</span></div>;
  return (
    <div className="cm-preview" style={{ height }}>
      <canvas ref={ref} />
      {label && (prog?.usesKeys || prog?.usesAudio) && <span className="cm-preview-note">{[prog.usesKeys && "Simulated key presses", prog.usesAudio && "simulated audio"].filter(Boolean).join(" and ")}</span>}
    </div>
  );
}
