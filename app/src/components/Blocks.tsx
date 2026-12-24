import { useState, type ReactNode } from "react";
import { SUPPORT_LABEL, usable, type Feature } from "../types";
import { Caret, Help } from "./Icons";
import { Collapse } from "./Motion";

export function Section({ title, children, collapsible = true }: { title: string; children: ReactNode; collapsible?: boolean }) {
  const [open, setOpen] = useState(true);
  return (
    <section className="section">
      {collapsible ? (
        <button className={`section-head${open ? "" : " collapsed"}`} onClick={() => setOpen(!open)} aria-expanded={open}>
          <Caret />
          {title}
        </button>
      ) : (
        <div className="section-head">{title}</div>
      )}
      <Collapse open={open}>{children}</Collapse>
    </section>
  );
}

export function Card({ title, help, extra, children, className }: { title?: string; help?: string; extra?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <div className={`card${className ? ` ${className}` : ""}`}>
      {help && (
        <span className="help tooltip" data-tip={help}>
          <Help size={16} color="var(--text-3)" />
        </span>
      )}
      {title && (extra ? <div className="card-titlerow"><h3 className="card-title">{title}</h3>{extra}</div> : <h3 className="card-title">{title}</h3>)}
      {children}
    </div>
  );
}

export function SupportBadge({ support }: { support: Feature["support"] }) {
  const cls = usable(support) ? "usable" : support === "physically_unsupported" ? "unsupported" : "";
  return <span className={`badge ${cls}`}>{SUPPORT_LABEL[support]}</span>;
}

/** A feature the device page lists. Unusable features are shown dimmed with their reason;
 *  no control is rendered for them, so nothing looks functional that does nothing (brief §7). */
export function FeatureRow({ f }: { f: Feature }) {
  return (
    <div className={`feature${usable(f.support) ? "" : " off"}`}>
      <span className="flabel">{f.label}</span>
      <SupportBadge support={f.support} />
      {f.note && <span className="fnote">{f.note}</span>}
    </div>
  );
}

export function Notice({ tone = "info", children }: { tone?: "info" | "warn"; children: ReactNode }) {
  return <div className={`notice${tone === "warn" ? " warn" : ""}`}>{children}</div>;
}
