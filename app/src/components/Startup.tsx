// The startup screen: the real initialisation steps, as they happen. It only appears if start-up
// takes long enough to notice (no artificial delay is ever added), and it has Retry when a step fails.
import { useEffect, useState } from "react";
import { ActivityFeed, Progress, fmtMs, useElapsed, type Step } from "./Activity";

export interface BootTask { id: string; label: string; run: () => Promise<string | void>; optional?: boolean }

export function useBoot(tasks: BootTask[], attempt: number) {
  const [steps, setSteps] = useState<Step[]>(() => tasks.map((t) => ({ id: t.id, label: t.label, state: "pending" })));
  const [done, setDone] = useState(false);
  const [failed, setFailed] = useState(false);
  const [since, setSince] = useState(() => performance.now());
  useEffect(() => {
    let live = true;
    setSteps(tasks.map((t) => ({ id: t.id, label: t.label, state: "pending" })));
    setDone(false); setFailed(false); setSince(performance.now());
    const patch = (id: string, s: Partial<Step>) => live && setSteps((all) => all.map((x) => (x.id === id ? { ...x, ...s } : x)));
    (async () => {
      for (const t of tasks) {
        const t0 = performance.now();
        patch(t.id, { state: "running" });
        try {
          const detail = await t.run();
          patch(t.id, { state: "ok", ms: performance.now() - t0, detail: detail || undefined });
        } catch (e) {
          const msg = friendly(e);
          patch(t.id, { state: t.optional ? "warn" : "error", ms: performance.now() - t0, detail: msg });
          if (!t.optional) { if (live) setFailed(true); return; }
        }
      }
      if (live) setDone(true);
    })();
    return () => { live = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [attempt]);
  return { steps, done, failed, since };
}

function friendly(e: unknown): string {
  const raw = String((e as { message?: string })?.message ?? e ?? "");
  if (/not.*found|unknown command/i.test(raw)) return "The Peripheral Studio core did not recognise the request. Reinstalling the app usually fixes this.";
  if (/timed? ?out/i.test(raw)) return "The device service took too long to answer.";
  return raw ? `Could not finish this step (${raw.slice(0, 140)}).` : "Could not finish this step.";
}

export function StartupScreen({ steps, failed, since, onRetry }: { steps: Step[]; failed: boolean; since: number; onRetry: () => void }) {
  const finished = steps.filter((s) => s.state !== "pending" && s.state !== "running").length;
  const current = steps.find((s) => s.state === "running");
  const elapsed = useElapsed(since, !failed);
  return (
    <div className="startup">
      <div className="startup-box">
        <div className="startup-title">{failed ? "Start-up could not finish" : "Starting Peripheral Studio"}</div>
        <div className="startup-status">
          <span>{failed ? "One step failed. Nothing was sent to your devices." : current ? `${current.label}…` : "Finishing"}</span>
          <span className="muted">{finished} of {steps.length} · {fmtMs(elapsed)}</span>
        </div>
        <Progress done={finished} total={steps.length} label="Start-up progress" />
        <ActivityFeed steps={steps} />
        {failed && <div className="startup-actions"><button className="pill active" onClick={onRetry}>Retry</button></div>}
      </div>
    </div>
  );
}
