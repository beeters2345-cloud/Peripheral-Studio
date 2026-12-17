// Where a device stands, step by step: detected → authorised → connected → synchronised →
// responding (or a communication failure), from the core's own record of what the device
// acknowledged. Steps that need the owner carry the one action that completes them.
import { deviceNoun } from "../devices/DeviceCanvas";
import { useEffect, useState } from "react";
import { Card } from "../components/Blocks";
import { api, type Diagnostics, type DiagStep } from "./api";
import { useLighting } from "./state";

const MARK: Record<DiagStep["state"], string> = { ok: "✓", wait: "…", action: "!", fail: "×" };

export function ConnectionCard() {
  const L = useLighting();
  const [diag, setDiag] = useState<Diagnostics | null>(null);
  const noun = deviceNoun(L.device);

  useEffect(() => {
    if (!L.backend) return;
    let live = true;
    const load = () => api.diagnostics(L.device.id).then((d) => live && setDiag(d)).catch(() => {});
    load();
    // Refreshed while the window is visible only.
    const t = window.setInterval(() => document.visibilityState !== "hidden" && load(), 1500);
    return () => { live = false; window.clearInterval(t); };
  }, [L.backend, L.device.id, L.hardwareOutput, L.settings]);

  if (!L.backend) return null;
  const needsSync = diag?.steps.some((s) => (s.id === "authorised" || s.id === "synced") && s.state === "action");
  return (
    <Card title="Connection" help={`What Peripheral Studio knows about the ${noun}, from detection to the last command the ${noun} acknowledged. Nothing is reported as working unless the ${noun} confirmed it.`}
      extra={needsSync ? <button className="btn primary small" onClick={() => L.setHardwareOutput(true)}>Turn on Sync</button> : undefined}>
      <ol className="diag" aria-label={`${noun} connection steps`}>
        {(diag?.steps ?? []).map((s) => (
          <li key={s.id} className={`diag-step ${s.state}`}>
            <span className="diag-mark" aria-hidden>{MARK[s.state]}</span>
            <span className="diag-label">{s.label}</span>
            <span className="diag-detail">{s.detail}</span>
          </li>
        ))}
        {!diag && <li className="diag-step wait"><span className="diag-mark" aria-hidden>…</span><span className="diag-label">Checking</span><span className="diag-detail" /></li>}
      </ol>
      {(diag?.notices ?? []).map((n) => <p key={n} className="muted small diag-note">{n}</p>)}
    </Card>
  );
}
