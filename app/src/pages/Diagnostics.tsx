// Settings → Diagnostics: what discovery found and why, each device's lighting chain, which copy
// of Peripheral Studio runs and starts at login, and the log. Read-only apart from the buttons.
import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Card, Notice } from "../components/Blocks";
import { Toggle } from "../components/Controls";
import { hasBackend } from "../backend";
import { CONNECTION_LABEL, hex4, identityLabel, type DeviceInfo } from "../types";

type Decision = {
  id: string; vid: number; pid: number; product: string; manufacturer: string; collections: string[];
  outcome: "driver" | "database" | "unsupported" | "driver_failed" | "ignored"; adapter: string | null; shown_as: string | null; reason: string;
};
type Step = { id: string; label: string; state: "ok" | "wait" | "action" | "fail"; detail: string };
type Link = {
  nominal_ms: number; render_ms: number; fps: number; sent: number; unchanged: number; superseded: number; failed: number;
  write_ms: number; write_peak_ms: number; gap_ms: number; last_ok_ms: number | null; last_error: string | null; queue: number;
};
type DeviceReport = { device: DeviceInfo; output: { state: string; message: string } | null; chain: { steps: Step[]; confirmed: number } | null; link?: Link | null };

const ms = (v: number) => (v >= 10 ? v.toFixed(0) : v.toFixed(1));

/** One line on how frames reach the device: rate, write time, losses. */
function linkText(l: Link): string {
  const target = 1000 / l.nominal_ms;
  const parts = [
    `${l.fps.toFixed(1)} frames/s (protocol allows ${target.toFixed(0)})`,
    `write ${ms(l.write_ms)} ms, peak ${ms(l.write_peak_ms)} ms`,
    l.render_ms > l.nominal_ms + 0.5 ? `rendering slowed to ${ms(l.render_ms)} ms per frame to match the device` : `rendering every ${ms(l.render_ms)} ms`,
    `${l.sent.toLocaleString()} sent, ${l.superseded.toLocaleString()} replaced by a newer frame, ${l.failed} failed`,
  ];
  if (l.last_ok_ms !== null) parts.push(`last write ${l.last_ok_ms < 1000 ? "just now" : `${Math.round(l.last_ok_ms / 1000)} s ago`}`);
  return parts.join(" · ");
}
type LoginEntry = { source: string; location: string; target: string; this_copy: boolean };
type Report = { version: string; exe: string; platform: string; devices: DeviceReport[]; decisions: Decision[]; login: LoginEntry[]; log_file: string; log: string[] };

const OUTCOME: Record<Decision["outcome"], string> = {
  driver: "Driver",
  database: "Recognised (no driver)",
  unsupported: "Shown, no driver",
  driver_failed: "Driver failed",
  ignored: "Not shown",
};

const err = (e: unknown) => String((e as Error)?.message ?? e);

/** Why a device cannot be controlled, in one line (empty when it can). */
function blocker(r: DeviceReport): string {
  const d = r.device;
  if (!d.adapter) return d.identity.detail;
  const failed = r.chain?.steps.find((s) => s.state === "fail" || s.state === "action");
  if (failed) return `${failed.label}: ${failed.detail}`;
  if (!d.lighting) return d.identity.detail;
  return "";
}

export function Diagnostics() {
  const [rep, setRep] = useState<Report | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [redacted, setRedacted] = useState(true);
  const [showIgnored, setShowIgnored] = useState(false);

  const load = useCallback(() => {
    if (!hasBackend()) return;
    invoke<Report>("diagnostics_report").then((r) => { setRep(r); setError(null); }).catch((e) => setError(err(e)));
  }, []);
  useEffect(() => { load(); const t = setInterval(load, 3000); return () => clearInterval(t); }, [load]);

  const run = async (label: string, f: () => Promise<unknown>, done?: string) => {
    setBusy(label); setNote(null);
    try { await f(); if (done) setNote(done); } catch (e) { setError(err(e)); } finally { setBusy(null); }
    // Discovery settles after a short delay; refresh twice so the result shows.
    setTimeout(load, 600); setTimeout(load, 2000);
  };
  const copy = () => run("copy", async () => {
    const text = await invoke<string>("diagnostics_text", { redacted });
    await navigator.clipboard.writeText(text);
  }, redacted ? "Copied (device ids, your user name and folders replaced)." : "Copied, including device ids and folders.");
  const exportFile = () => run("export", async () => {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const path = await save({ defaultPath: "peripheral-studio-diagnostics.json", filters: [{ name: "Diagnostic report", extensions: ["json"] }] });
    if (!path) throw new Error("Not saved.");
    await invoke("diagnostics_export", { path, redacted });
    return path;
  }, "Report saved.");

  if (!hasBackend()) return <div className="stack"><Notice><span>Diagnostics need the Peripheral Studio core, which is not running in this window.</span></Notice></div>;
  if (!rep) return <div className="stack"><Card title="Diagnostics"><p className="small">{error ?? "Reading…"}</p></Card></div>;

  const others = rep.login.filter((l) => !l.this_copy);
  const shown = rep.decisions.filter((d) => d.outcome !== "ignored");
  const ignored = rep.decisions.filter((d) => d.outcome === "ignored");

  return (
    <div className="stack">
      {others.length > 0 && (
        <Notice tone="warn">
          <span>
            <strong>Another copy of Peripheral Studio starts when you sign in.</strong>{" "}
            {others.map((o) => o.target).join(", ")} is set to start at sign-in, not this copy ({rep.exe}). Only one copy can run at a time, so the other one
            runs instead and this version's devices and fixes are missing.{" "}
            <button className="btn" disabled={!!busy} onClick={() => run("login", () => invoke("login_use_this_copy"), "This copy now starts at sign-in.")}>Start this copy at sign-in instead</button>
          </span>
        </Notice>
      )}
      <Card title="Peripheral Studio">
        <dl className="kv">
          <dt>Running copy</dt><dd>{rep.version} · {rep.exe}</dd>
          <dt>Platform</dt><dd>{rep.platform}</dd>
          <dt>Starts at sign-in</dt>
          <dd>{rep.login.length === 0 ? "No" : rep.login.map((l) => `${l.this_copy ? "This copy" : "Another copy"} (${l.source === "run_key" ? "login entry" : "Startup folder shortcut"}): ${l.target}`).join(" · ")}</dd>
          <dt>Log file</dt><dd>{rep.log_file}</dd>
        </dl>
        <div className="diag-actions">
          <button className="btn" disabled={!!busy} onClick={() => run("rescan", () => invoke("diagnostics_rescan"), "Rescanned.")}>Rescan devices</button>
          <button className="btn" disabled={!!busy} onClick={() => run("retry", () => invoke("diagnostics_retry"), "Every device is being identified again.")}>Retry initialisation</button>
          <button className="btn" disabled={!!busy} onClick={copy}>Copy report</button>
          <button className="btn" disabled={!!busy} onClick={exportFile}>Export report…</button>
          <span className="diag-toggle"><Toggle checked={redacted} onChange={setRedacted} /> <span className="small">Hide device ids, user name and folders</span></span>
        </div>
        {(note || error) && <p className={`small ${error ? "upd-err" : ""}`}>{error ?? note}</p>}
      </Card>

      <Card title={`Connected peripherals (${rep.devices.length})`}>
        {rep.devices.length === 0 && <p className="small">None. Peripherals appear here as soon as Windows reports them; see “What discovery saw” below.</p>}
        {rep.devices.map((r) => {
          const d = r.device;
          const why = blocker(r);
          return (
            <div key={d.id} className="diag-device">
              <div className="diag-head">
                <span className="flabel">{d.name}</span>
                <span className={`badge ${d.lighting && d.identity.state === "confirmed" ? "usable" : "unsupported"}`}>{d.lighting ? (d.identity.state === "confirmed" ? "Lighting available" : "Lighting: not active") : "No lighting driver"}</span>
              </div>
              <dl className="kv">
                <dt>Manufacturer</dt><dd>{d.vendor}</dd>
                <dt>USB ids</dt><dd>{hex4(d.vid)}:{hex4(d.pid)}</dd>
                <dt>Connection</dt><dd>{CONNECTION_LABEL[d.connection]} · {d.interfaces} HID interface{d.interfaces === 1 ? "" : "s"}</dd>
                <dt>Driver</dt><dd>{d.adapter ?? "None"}{d.definition && d.definition !== d.adapter ? ` (model ${d.definition})` : ""}</dd>
                <dt>Capabilities</dt><dd>{d.capabilities.features.filter((f) => f.support === "hardware" || f.support === "software" || f.support === "not_verified").map((f) => f.label).join(", ") || "None yet"}</dd>
                <dt>Identity</dt><dd>{identityLabel(d)}. {d.identity.detail}</dd>
                <dt>Lighting output</dt><dd>{r.output ? `${r.output.state.replace("_", " ")}: ${r.output.message}` : "Not started"}</dd>
                {r.chain && <><dt>Activation</dt><dd>{r.chain.steps.map((s) => `${s.state === "ok" ? "✓" : s.state === "fail" ? "✕" : "…"} ${s.label}`).join("  ")}{r.chain.confirmed > 0 ? ` · ${r.chain.confirmed} commands acknowledged` : ""}</dd></>}
                {r.link && <><dt>Lighting link</dt><dd>{linkText(r.link)}</dd></>}
                {r.link?.last_error && <><dt>Last write error</dt><dd>{r.link.last_error}</dd></>}
                {d.conflicts.length > 0 && <><dt>Conflicting apps</dt><dd>{d.conflicts.join(", ")}</dd></>}
                {why && why !== d.identity.detail && <><dt>Why it is not controlled</dt><dd>{why}</dd></>}
                <dt>Tested on hardware</dt><dd>{["aula-f75", "razer-naga-pro", "asus-tuf-a14"].includes(d.adapter ?? "") ? "Yes, by the project" : "Not yet"}</dd>
              </dl>
            </div>
          );
        })}
      </Card>

      <Card title="What discovery saw">
        <p className="small">Every physical device in the last scan and what was decided. Devices that are part of the computer, audio gear and game controllers are not shown on the dashboard.</p>
        <table className="diag-table">
          <thead><tr><th>Device</th><th>Ids</th><th>Decision</th><th>Reason</th></tr></thead>
          <tbody>
            {(showIgnored ? [...shown, ...ignored] : shown).map((d) => (
              <tr key={d.id}>
                <td>{d.shown_as ?? (d.product || "Unnamed")}<div className="small diag-cols">{d.collections.join(" · ")}</div></td>
                <td>{hex4(d.vid)}:{hex4(d.pid)}</td>
                <td><span className={`badge ${d.outcome === "driver" ? "usable" : "unsupported"}`}>{OUTCOME[d.outcome]}</span>{d.adapter && d.adapter !== "generic" ? <div className="small">{d.adapter}</div> : null}</td>
                <td className="small">{d.reason}</td>
              </tr>
            ))}
          </tbody>
        </table>
        {ignored.length > 0 && <p><button className="btn" onClick={() => setShowIgnored((v) => !v)}>{showIgnored ? "Hide" : "Show"} {ignored.length} device{ignored.length === 1 ? "" : "s"} not shown</button></p>}
      </Card>

      <Card title="Recent log">
        <pre className="diag-log">{rep.log.join("\n") || "Empty."}</pre>
      </Card>
    </div>
  );
}
