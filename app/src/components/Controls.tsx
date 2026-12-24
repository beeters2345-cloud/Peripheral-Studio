// Form controls in the Synapse style: thin tracks with a white fill, square-ish fields,
// value boxes next to sliders. Disabled controls carry their reason in a tooltip.
import { useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { ChevronDown } from "./Icons";
import { useIndicator } from "./Motion";
import { Popover } from "./Popover";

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

/** Dropdown list. The keyboard works as in a native one: arrows, Home/End, typing a name, Enter,
 *  Escape; focus stays on the button and the list follows it (aria-activedescendant). */
export function Select<T extends string | number>({ value, options, onChange, disabled, width, compact, label }: {
  value: T;
  options: { value: T; label: string; title?: string }[];
  onChange: (v: T) => void;
  disabled?: boolean;
  width?: number;
  /** Smaller, sized to its content. */
  compact?: boolean;
  label?: string;
}) {
  const id = useId();
  const ref = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const [at, setAt] = useState(-1);
  const typed = useRef({ text: "", when: 0 });
  const current = options.findIndex((o) => o.value === value);
  const show = () => { setAt(Math.max(0, current)); setOpen(true); };
  const pick = (i: number) => { setOpen(false); const o = options[i]; if (o && o.value !== value) onChange(o.value); };
  const onKey = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const step = { ArrowDown: 1, ArrowUp: -1, PageDown: 8, PageUp: -8 }[e.key];
    let used = true;
    if (step || e.key === "Home" || e.key === "End") {
      if (!open) show();
      else setAt((i) => e.key === "Home" ? 0 : e.key === "End" ? options.length - 1 : Math.min(options.length - 1, Math.max(0, i + step!)));
    } else if (e.key === "Enter" || e.key === " ") {
      if (open) pick(at); else show();
    } else if (e.key === "Tab") { setOpen(false); used = false; }
    else if (e.key.length === 1) {
      const now = performance.now();
      typed.current = { text: (now - typed.current.when > 700 ? "" : typed.current.text) + e.key.toLowerCase(), when: now };
      const i = options.findIndex((o) => o.label.toLowerCase().startsWith(typed.current.text));
      if (i >= 0) { if (!open) setOpen(true); setAt(i); }
    } else used = false;
    if (used) { e.preventDefault(); e.stopPropagation(); }
  };
  return (
    <span className={`select${compact ? " compact" : ""}`} style={width ? { width } : undefined}>
      <button type="button" ref={ref} className="select-btn" role="combobox" aria-haspopup="listbox" aria-expanded={open} aria-controls={open ? id : undefined}
        aria-activedescendant={open && at >= 0 ? `${id}-${at}` : undefined} aria-label={label} title={options[current]?.title} disabled={disabled}
        onClick={() => (open ? setOpen(false) : show())} onKeyDown={onKey}>
        <span className="ellipsis">{options[current]?.label ?? ""}</span>
        <ChevronDown size={14} />
      </button>
      {open && (
        <Popover anchor={ref} onClose={() => setOpen(false)} className="menu select-list" role="listbox" id={id} label={label} minWidth>
          {options.map((o, i) => (
            <div key={String(o.value)} id={`${id}-${i}`} role="option" aria-selected={o.value === value} title={o.title}
              className={`menu-item${o.value === value ? " on" : ""}${i === at ? " at" : ""}`}
              ref={i === at ? (el) => el?.scrollIntoView({ block: "nearest" }) : undefined}
              onPointerMove={() => i !== at && setAt(i)} onPointerDown={(e) => e.preventDefault()} onClick={() => pick(i)}>
              {o.label}
            </div>
          ))}
        </Popover>
      )}
    </span>
  );
}

export function Segmented<T extends string>({ items, value, onChange }: { items: { id: T; label: string; title?: string }[]; value: T; onChange: (v: T) => void }) {
  const ref = useIndicator<HTMLDivElement>(value);
  return (
    <div className="segmented slides" role="radiogroup" ref={ref}>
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

/** Synapse 4 slider: thin track, value bubble riding above the thumb, end labels below. */
export function BubbleSlider({ value, min, max, step = 1, onChange, disabled, reason, format, minLabel, maxLabel }: {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (v: number) => void;
  disabled?: boolean;
  reason?: string;
  format?: (v: number) => string;
  minLabel?: string;
  maxLabel?: string;
}) {
  const pct = max > min ? ((value - min) / (max - min)) * 100 : 0;
  return (
    <div className={`bslider${disabled ? " disabled" : ""}`} data-tip={disabled ? reason : undefined}>
      <div className="bslider-track">
        <span className="bslider-bubble" style={{ left: `${pct}%` }}>{format ? format(value) : value}</span>
        <input type="range" min={min} max={max} step={step} value={value} disabled={disabled}
          style={{ ["--pct" as string]: `${pct}%` }} onChange={(e) => onChange(Number(e.target.value))} />
      </div>
      <div className="bslider-ends"><span>{minLabel ?? (format ? format(min) : min)}</span><span>{maxLabel ?? (format ? format(max) : max)}</span></div>
    </div>
  );
}

/** Square checkbox with a label, as in Synapse's SWITCH OFF LIGHTING card. */
export function Check({ checked, onChange, label, disabled }: { checked: boolean; onChange: (v: boolean) => void; label: ReactNode; disabled?: boolean }) {
  return (
    <label className={`check${disabled ? " disabled" : ""}`}>
      <input type="checkbox" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      <span className="check-box" aria-hidden>{checked && <svg width="12" height="12" viewBox="0 0 12 12"><path d="M2 6.5l2.5 2.5L10 3.5" stroke="currentColor" strokeWidth="1.8" fill="none" /></svg>}</span>
      <span>{label}</span>
    </label>
  );
}

/** Rounded two-or-more option switch ("Quick Effects | Advanced Effects"). */
export function PillSwitch<T extends string>({ items, value, onChange }: { items: { id: T; label: string; title?: string }[]; value: T; onChange: (v: T) => void }) {
  const ref = useIndicator<HTMLDivElement>(`${value} ${items.length}`);
  return (
    <div className="pillswitch slides" role="radiogroup" ref={ref}>
      {items.map((i) => (
        <button key={i.id} role="radio" aria-checked={i.id === value} title={i.title} className={i.id === value ? "on" : ""} onClick={() => onChange(i.id)}>
          {i.label}
        </button>
      ))}
    </div>
  );
}
