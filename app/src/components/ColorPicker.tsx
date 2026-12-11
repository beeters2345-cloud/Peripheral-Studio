// Colour picker: saturation/value square, hue strip, hex and RGB inputs, preset swatches and a
// custom palette of 10 colours kept on this computer.
import React, { useCallback, useEffect, useRef, useState } from "react";
import type { Hex } from "../lighting/api";

export function hexToRgb(h: Hex): [number, number, number] {
  const v = parseInt(h.replace("#", ""), 16) || 0;
  return [(v >> 16) & 255, (v >> 8) & 255, v & 255];
}

export function rgbToHex(r: number, g: number, b: number): Hex {
  const c = (x: number) => Math.max(0, Math.min(255, Math.round(x))).toString(16).padStart(2, "0");
  return `#${c(r)}${c(g)}${c(b)}`;
}

function rgbToHsv(r: number, g: number, b: number): [number, number, number] {
  r /= 255; g /= 255; b /= 255;
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min;
  let h = 0;
  if (d) {
    if (max === r) h = ((g - b) / d) % 6;
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h /= 6;
    if (h < 0) h += 1;
  }
  return [h, max ? d / max : 0, max];
}

function hsvToRgb(h: number, s: number, v: number): [number, number, number] {
  const i = Math.floor(h * 6), f = h * 6 - i, p = v * (1 - s), q = v * (1 - f * s), t = v * (1 - (1 - f) * s);
  const [r, g, b] = [[v, t, p], [q, v, p], [p, v, t], [p, q, v], [t, p, v], [v, p, q]][((i % 6) + 6) % 6];
  return [r * 255, g * 255, b * 255];
}

export const isHex = (s: string) => /^#?[0-9a-fA-F]{6}$/.test(s);
const norm = (s: string): Hex => (s.startsWith("#") ? s : `#${s}`).toLowerCase();

export const PRESETS: Hex[] = ["#ff0000", "#ff8000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff", "#ffffff"];
const CUSTOM_KEY = "ps.customColors";

export function useCustomColors(): [Hex[], (i: number, c: Hex) => void] {
  const [list, setList] = useState<Hex[]>(() => {
    try {
      const v = JSON.parse(localStorage.getItem(CUSTOM_KEY) ?? "[]");
      if (Array.isArray(v)) return [...v.filter(isHex), ...Array(10).fill("")].slice(0, 10);
    } catch { /* ignore corrupt storage */ }
    return Array(10).fill("");
  });
  const set = useCallback((i: number, c: Hex) => {
    setList((l) => {
      const n = [...l];
      n[i] = c;
      localStorage.setItem(CUSTOM_KEY, JSON.stringify(n));
      return n;
    });
  }, []);
  return [list, set];
}

export function ColorPicker({ value, onChange }: { value: Hex; onChange: (c: Hex) => void }) {
  const [hsv, setHsv] = useState(() => rgbToHsv(...hexToRgb(value)));
  const [hexText, setHexText] = useState(value);
  const [custom, setCustom] = useCustomColors();
  const sv = useRef<HTMLDivElement>(null);
  const hue = useRef<HTMLDivElement>(null);

  // Follow outside changes without losing the hue of greys.
  useEffect(() => {
    const cur = rgbToHex(...hsvToRgb(...hsv));
    if (cur !== value.toLowerCase()) {
      const n = rgbToHsv(...hexToRgb(value));
      setHsv(([h]) => [n[1] === 0 ? h : n[0], n[1], n[2]]);
    }
    setHexText(value);
  }, [value]);

  const emit = (h: number, s: number, v: number) => {
    setHsv([h, s, v]);
    onChange(rgbToHex(...hsvToRgb(h, s, v)));
  };

  const drag = (ref: React.RefObject<HTMLDivElement | null>, f: (x: number, y: number) => void) => (e: React.PointerEvent) => {
    const el = ref.current;
    if (!el) return;
    const move = (ev: PointerEvent | React.PointerEvent) => {
      const r = el.getBoundingClientRect();
      f(Math.min(1, Math.max(0, (ev.clientX - r.left) / r.width)), Math.min(1, Math.max(0, (ev.clientY - r.top) / r.height)));
    };
    move(e);
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const [r, g, b] = hexToRgb(value);
  const pure = rgbToHex(...hsvToRgb(hsv[0], 1, 1));

  return (
    <div className="colorpicker">
      <div className="cp-main">
        <div
          ref={sv}
          className="cp-sv"
          style={{ background: `linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, ${pure})` }}
          onPointerDown={drag(sv, (x, y) => emit(hsv[0], x, 1 - y))}
        >
          <span className="cp-dot" style={{ left: `${hsv[1] * 100}%`, top: `${(1 - hsv[2]) * 100}%`, background: value }} />
        </div>
        <div ref={hue} className="cp-hue" onPointerDown={drag(hue, (_x, y) => emit(y, hsv[1], hsv[2]))}>
          <span className="cp-hue-mark" style={{ top: `${hsv[0] * 100}%` }} />
        </div>
      </div>
      <div className="cp-inputs">
        <span className="cp-swatch" style={{ background: value }} />
        <input
          className="cp-hex"
          value={hexText}
          spellCheck={false}
          maxLength={7}
          onChange={(e) => {
            setHexText(e.target.value);
            if (isHex(e.target.value)) onChange(norm(e.target.value));
          }}
          aria-label="Hex colour"
        />
        {(["R", "G", "B"] as const).map((ch, i) => (
          <label key={ch} className="cp-num">
            {ch}
            <input
              type="number"
              min={0}
              max={255}
              value={[r, g, b][i]}
              onChange={(e) => {
                const v = [r, g, b];
                v[i] = Math.max(0, Math.min(255, Number(e.target.value) || 0));
                onChange(rgbToHex(v[0], v[1], v[2]));
              }}
            />
          </label>
        ))}
      </div>
      <div className="cp-row">
        {PRESETS.map((c) => (
          <button key={c} className={`swatch${c === value ? " on" : ""}`} style={{ background: c }} title={c} onClick={() => onChange(c)} />
        ))}
      </div>
      <div className="cp-row" title="Custom colours: click an empty slot to store the current colour; right-click to replace">
        {custom.map((c, i) => (
          <button
            key={i}
            className={`swatch${c ? "" : " empty"}${c && c === value ? " on" : ""}`}
            style={c ? { background: c } : undefined}
            onClick={() => (c ? onChange(c) : setCustom(i, value))}
            onContextMenu={(e) => {
              e.preventDefault();
              setCustom(i, value);
            }}
            aria-label={c ? `Custom colour ${c}` : "Store current colour"}
          />
        ))}
      </div>
    </div>
  );
}

/** A row of colour stops with add/remove, each editable with the shared picker. */
export function ColorList({ colors, onChange, min = 1, max = 7, allowEmpty, emptyLabel = "Rainbow" }: {
  colors: Hex[];
  onChange: (c: Hex[]) => void;
  min?: number;
  max?: number;
  allowEmpty?: boolean;
  emptyLabel?: string;
}) {
  const [sel, setSel] = useState(0);
  const i = Math.min(sel, Math.max(0, colors.length - 1));
  return (
    <div className="colorlist">
      <div className="cp-row">
        {colors.length === 0 && <span className="muted">{emptyLabel}</span>}
        {colors.map((c, k) => (
          <button key={k} className={`swatch big${k === i ? " on" : ""}`} style={{ background: c }} onClick={() => setSel(k)} aria-label={`Colour ${k + 1}`} />
        ))}
        {colors.length < max && (
          <button className="swatch add" onClick={() => { onChange([...colors, colors[i] ?? "#ffffff"]); setSel(colors.length); }} aria-label="Add colour">+</button>
        )}
        {colors.length > (allowEmpty ? 0 : min) && (
          <button className="swatch add" onClick={() => onChange(colors.filter((_, k) => k !== i))} aria-label="Remove colour">−</button>
        )}
      </div>
      {colors.length > 0 && <ColorPicker value={colors[i]} onChange={(c) => onChange(colors.map((x, k) => (k === i ? c : x)))} />}
    </div>
  );
}
