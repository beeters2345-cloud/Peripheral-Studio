// Form controls in the Synapse style: thin tracks with a white fill, square-ish fields,
// value boxes next to sliders. Disabled controls carry their reason in a tooltip.
import type { ReactNode } from "react";
import { ChevronDown } from "./Icons";

export function Slider({ label, value, min, max, step = 1, onChange, disabled, format, reason }: {
  label?: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (v: number) => void;
  disabled?: boolean;
  format?: (v: number) => string;
  reason?: string;
}) {
  const pct = max > min ? ((value - min) / (max - min)) * 100 : 0;
  return (
    <div className={`slider${disabled ? " disabled" : ""}`} data-tip={disabled ? reason : undefined}>
      {label && <span className="slider-label">{label}</span>}
      <div className="slider-row">
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={value}
          disabled={disabled}
          style={{ ["--pct" as string]: `${pct}%` }}
          onChange={(e) => onChange(Number(e.target.value))}
        />
        <span className="slider-value">{format ? format(value) : value}</span>
      </div>
    </div>
  );
}

export function Toggle({ checked, onChange, label, disabled }: { checked: boolean; onChange: (v: boolean) => void; label?: ReactNode; disabled?: boolean }) {
  return (
    <label className={`toggle${disabled ? " disabled" : ""}`}>
      <input type="checkbox" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      <span className="toggle-track"><span className="toggle-thumb" /></span>
      {label && <span className="toggle-label">{label}</span>}
    </label>
  );
}

export function Select<T extends string | number>({ value, options, onChange, disabled, width }: {
  value: T;
  options: { value: T; label: string; title?: string }[];
  onChange: (v: T) => void;
  disabled?: boolean;
  width?: number;
}) {
  return (
    <span className="select" style={width ? { width } : undefined}>
      <select
        value={String(value)}
        disabled={disabled}
        onChange={(e) => {
          const o = options.find((x) => String(x.value) === e.target.value);
          if (o) onChange(o.value);
        }}
      >
        {options.map((o) => (
          <option key={String(o.value)} value={String(o.value)} title={o.title}>{o.label}</option>
        ))}
      </select>
      <ChevronDown size={14} />
    </span>
  );
}

export function Segmented<T extends string>({ items, value, onChange }: { items: { id: T; label: string; title?: string }[]; value: T; onChange: (v: T) => void }) {
  return (
    <div className="segmented" role="radiogroup">
      {items.map((i) => (
        <button key={i.id} role="radio" aria-checked={i.id === value} title={i.title} className={i.id === value ? "on" : ""} onClick={() => onChange(i.id)}>
          {i.label}
        </button>
      ))}
    </div>
  );
}

export function Button({ children, onClick, primary, disabled, title }: { children: ReactNode; onClick?: () => void; primary?: boolean; disabled?: boolean; title?: string }) {
  return (
    <button className={`btn${primary ? " primary" : ""}`} onClick={onClick} disabled={disabled} title={title}>
      {children}
    </button>
  );
}

export function Field({ label, children, hint }: { label: string; children: ReactNode; hint?: string }) {
  return (
    <div className="field">
      <span className="field-label">{label}</span>
      <div className="field-body">{children}</div>
      {hint && <span className="field-hint">{hint}</span>}
    </div>
  );
}
