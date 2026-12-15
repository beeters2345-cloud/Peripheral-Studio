// Honest progress feedback: a feed of the operations actually being performed, each with its
// own state and duration. No invented percentages: a bar appears only when the total is known.
import { useEffect, useState } from "react";

export type StepState = "pending" | "running" | "ok" | "warn" | "skipped" | "error";
export interface Step { id: string; label: string; state: StepState; detail?: string; ms?: number }

const MARK: Record<StepState, string> = { pending: "", running: "", ok: "✓", warn: "!", skipped: "–", error: "×" };

export function useElapsed(since: number, running: boolean) {
  const [now, setNow] = useState(() => performance.now());
  useEffect(() => {
    if (!running) return;
    const id = window.setInterval(() => setNow(performance.now()), 250);
    return () => window.clearInterval(id);
  }, [running]);
  return Math.max(0, (running ? now : performance.now()) - since);
}

export const fmtMs = (ms: number) => (ms < 1000 ? `${Math.round(ms)} ms` : `${(ms / 1000).toFixed(1)} s`);

export function ActivityFeed({ steps }: { steps: Step[] }) {
  return (
    <ol className="activity" aria-live="polite">
      {steps.map((s) => (
        <li key={s.id} className={`act act-${s.state}`}>
          <span className="act-mark" aria-hidden>{s.state === "running" ? <span className="spinner" /> : MARK[s.state]}</span>
          <span className="act-label">{s.label}</span>
          {s.ms != null && s.state !== "running" && <span className="act-ms">{fmtMs(s.ms)}</span>}
          {s.detail && <span className="act-detail">{s.detail}</span>}
        </li>
      ))}
    </ol>
  );
}

/** Determinate when `total` is known, otherwise an indeterminate sweep. */
export function Progress({ done, total, label }: { done?: number; total?: number; label?: string }) {
  const known = total != null && total > 0 && done != null;
  const pct = known ? Math.round((done! / total!) * 100) : undefined;
  return (
    <div className={`progress${known ? "" : " indeterminate"}`} role="progressbar" aria-label={label}
      aria-valuemin={known ? 0 : undefined} aria-valuemax={known ? 100 : undefined} aria-valuenow={pct}>
      <span style={known ? { transform: `scaleX(${pct! / 100})` } : undefined} />
    </div>
  );
}
