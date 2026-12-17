// Peripheral Studio Setup: the Windows installer in the app's own design language (tokens,
// toggles, buttons, progress bar and step list), in a compact window. Every number shown comes
// from the backend: nothing here estimates or animates progress on its own.
import { useEffect, useMemo, useRef, useState } from "react";
import { Button, Check, Toggle } from "../components/Controls";
import { ActivityFeed, Progress, type Step } from "../components/Activity";
import { ChevronDown, ChevronLeft, Close, Folder, Logo, Minimize } from "../components/Icons";
import { api, type Action, type Env, type Existing, type Method, type Prefs, type Snapshot } from "./api";

type Screen = "welcome" | "location" | "options" | "maintain" | "uninstall" | "progress" | "done";

/** The wizard's stages, shown along the top while installing for the first time. */
const STAGES: { id: Screen; label: string }[] = [
  { id: "welcome", label: "Welcome" },
  { id: "location", label: "Location" },
  { id: "options", label: "Options" },
  { id: "progress", label: "Install" },
  { id: "done", label: "Finish" },
];

const fmtBytes = (b: number) => (b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1e3))} KB`);
const fmtClock = (ms: number) => {
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
};
const ACTION: Record<Action, { label: string; hint: string }> = {
  install: { label: "Install", hint: "" },
  update: { label: "Update", hint: "Install the newer version in the same place. Your settings, profiles and calibration stay as they are." },
  repair: { label: "Repair", hint: "Put back missing or damaged program files. Your settings are not touched." },
  modify: { label: "Change options", hint: "Shortcuts and starting with Windows." },
  reinstall: { label: "Reinstall", hint: "Install this version again. Your settings are kept." },
  uninstall: { label: "Uninstall", hint: "Remove Peripheral Studio. You choose whether your settings go too." },
};

export function Installer() {
  const [env, setEnv] = useState<Env | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [screen, setScreen] = useState<Screen>("welcome");
  const [history, setHistory] = useState<Screen[]>([]);
  const [action, setAction] = useState<Action>("install");
  const [dir, setDir] = useState<string | null>(null);
  const [prefs, setPrefs] = useState<Prefs | null>(null);
  const [removeData, setRemoveData] = useState(false);
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    api.environment().then(
      async (e) => {
        setEnv(e);
        setPrefs(e.defaults);
        setDir(e.methods[0]?.default_dir ?? null);
        if (e.mode === "update") {
          // Started by Peripheral Studio's updater: update straight away.
          const req = await api.updateRequest();
          api.show();
          begin(req.action, req.prefs, req.dir, false, e);
          return;
        }
        if (e.existing) setScreen(e.mode === "uninstall" ? "uninstall" : "maintain");
        api.show();
      },
      (err) => {
        setLoadError(String(err));
        api.show();
      },
    );
  }, []);

  useEffect(() => api.onProgress(setSnap), []);

  const go = (s: Screen) => {
    setHistory((h) => [...h, screen]);
    setScreen(s);
  };
  const back = () => {
    const prev = history[history.length - 1];
    if (prev) {
      setHistory((h) => h.slice(0, -1));
      setScreen(prev);
    }
  };

  const m = env?.methods[0];

  async function begin(a: Action, p: Prefs, folder: string | null, remove = false, e = env) {
    setNotice(null);
    setAction(a);
    setSnap(null);
    setScreen("progress");
    setHistory([]);
    try {
      await api.start({ action: a, method: "standard", dir: folder, prefs: p, remove_data: remove });
      const s = await api.progress();
      if (s) setSnap(s);
    } catch (err) {
      setSnap({ stages: [], stage: 0, op: "", done: null, total: null, unit: null, started: Date.now(), stage_started: Date.now(), cancellable: false, cancelled: false, log_len: 0, outcome: { ok: false, message: String(err), version: e?.version ?? "", location: null, launch: null } });
    }
  }

  useEffect(() => {
    if (snap?.outcome && screen === "progress") setScreen("done");
  }, [snap, screen]);

  async function close() {
    try {
      await api.close();
    } catch (e) {
      setNotice(String(e));
    }
  }

  const fresh = env && !env.existing && env.mode === "install";
  const canBack = history.length > 0 && screen !== "progress" && screen !== "done";

  return (
    <div className="inst">
      <TitleBar onBack={canBack ? back : undefined} onClose={close} />
      {fresh && <Stages current={screen} failed={screen === "done" && snap?.outcome?.ok === false} />}
      <main className="inst-main">
        {loadError && <Fatal message={loadError} onClose={close} />}
        {!loadError && !env && <Reading />}
        {env && prefs && (
          <div className="inst-screen" key={screen}>
            {screen === "welcome" && <Welcome env={env} method={m} onNext={() => go("location")} onClose={close} />}
            {screen === "location" && m && <Location env={env} method={m} dir={dir} onDir={setDir} onNext={() => go("options")} />}
            {screen === "options" && (
              <Options prefs={prefs} onPrefs={setPrefs} modify={action === "modify"}
                onDone={() => (action === "modify" ? begin("modify", prefs, null) : begin("install", prefs, dir))} />
            )}
            {screen === "maintain" && env.existing && (
              <Maintain env={env} existing={env.existing} onAction={(a) => {
                const ex = env.existing!;
                setAction(a);
                if (a === "uninstall") return go("uninstall");
                const p = { ...prefs, desktop_shortcut: ex.desktop_shortcut, menu_shortcut: ex.menu_shortcut };
                setPrefs(p);
                if (a === "modify") return go("options");
                begin(a, p, ex.location);
              }} />
            )}
            {screen === "uninstall" && env.existing && (
              <UninstallScreen existing={env.existing} remove={removeData} onRemove={setRemoveData}
                onConfirm={() => begin("uninstall", prefs, null, removeData)} onCancel={history.length ? back : close} cancelLabel={history.length ? "Back" : "Cancel"} />
            )}
            {screen === "uninstall" && !env.existing && <NotInstalled onClose={close} />}
            {screen === "progress" && <ProgressScreen action={action} snap={snap} onCancel={() => api.cancel()} />}
            {screen === "done" && snap?.outcome && (
              <Done env={env} action={action} snap={snap} onClose={close}
                onRetry={() => { setSnap(null); setScreen(env.existing ? "maintain" : "welcome"); setHistory([]); }} />
            )}
          </div>
        )}
        {notice && <div className="inst-notice" role="status">{notice}</div>}
      </main>
    </div>
  );
}

function TitleBar({ onBack, onClose }: { onBack?: () => void; onClose: () => void }) {
  return (
    <div className="inst-title" data-tauri-drag-region>
      {onBack ? (
        <button className="iconbtn" aria-label="Back" onClick={onBack}><ChevronLeft /></button>
      ) : (
        <span className="inst-title-logo" data-tauri-drag-region><Logo size={16} /></span>
      )}
      <span className="inst-title-text" data-tauri-drag-region>Peripheral Studio Setup</span>
      <div className="drag" data-tauri-drag-region />
      <div className="winctl">
        <button aria-label="Minimize" onClick={() => api.minimize()}><Minimize /></button>
        <button className="close" aria-label="Close" onClick={onClose}><Close /></button>
      </div>
    </div>
  );
}

function Stages({ current, failed }: { current: Screen; failed: boolean }) {
  const at = STAGES.findIndex((s) => s.id === current);
  return (
    <ol className="inst-stages" aria-label="Installation stages">
      {STAGES.map((s, i) => (
        <li key={s.id} className={i < at ? "done" : i === at ? (failed ? "on failed" : "on") : ""} aria-current={i === at ? "step" : undefined}>
          <span className="inst-stage-no">{i + 1}</span>
          {s.label}
        </li>
      ))}
    </ol>
  );
}

function Reading() {
  const [t0] = useState(() => performance.now());
  const [now, setNow] = useState(t0);
  useEffect(() => {
    const id = window.setInterval(() => setNow(performance.now()), 250);
    return () => window.clearInterval(id);
  }, []);
  return (
    <div className="inst-center">
      <Progress label="Reading this computer" />
      <p className="muted small">Checking this computer and any existing installation · {fmtClock(now - t0)}</p>
    </div>
  );
}

function Fatal({ message, onClose }: { message: string; onClose: () => void }) {
  return (
    <div className="inst-screen">
      <h1 className="inst-h">This installer cannot continue</h1>
      <p className="inst-lead">{message}</p>
      <div className="inst-foot"><span /><Button primary onClick={onClose}>Close</Button></div>
    </div>
  );
}

function NotInstalled({ onClose }: { onClose: () => void }) {
  return (
    <>
      <h1 className="inst-h">Peripheral Studio is not installed</h1>
      <p className="inst-lead">There is nothing to remove. To install Peripheral Studio, run PeripheralStudio-Setup.exe.</p>
      <div className="inst-foot"><span /><Button primary onClick={onClose}>Close</Button></div>
    </>
  );
}

function Facts({ rows }: { rows: [string, React.ReactNode][] }) {
  return (
    <dl className="inst-facts">
      {rows.map(([k, v]) => (
        <div key={k}><dt>{k}</dt><dd>{v}</dd></div>
      ))}
    </dl>
  );
}

function Hero({ version }: { version: string }) {
  return (
    <div className="inst-hero">
      <Logo size={44} />
      <div>
        <div className="inst-word">Peripheral Studio</div>
        <div className="inst-ver">Version {version}</div>
      </div>
    </div>
  );
}

function Welcome({ env, method, onNext, onClose }: { env: Env; method?: Method; onNext: () => void; onClose: () => void }) {
  const sys = env.system;
  const blocked = !sys.supported || !method?.available;
  return (
    <>
      <Hero version={env.version} />
      <h1 className="inst-h">Take control of your peripherals.</h1>
      <p className="inst-lead">Manage lighting, hardware profiles and device settings from one place. This sets up Peripheral Studio for your Windows account.</p>
      <Facts rows={[
        ["System", sys.os_label],
        ["Architecture", sys.arch_label],
        ["Size on disk", method?.installed_size ? fmtBytes(method.installed_size) : "Unknown"],
      ]} />
      {(sys.reason || (method && !method.available)) && <p className="inst-warn">{sys.reason ?? method?.reason}</p>}
      {!sys.reason && sys.note && <p className="muted small inst-note">{sys.note}</p>}
      <div className="inst-foot">
        <Button onClick={onClose}>Close</Button>
        <Button primary onClick={onNext} disabled={blocked}>Next</Button>
      </div>
    </>
  );
}

function Location({ env, method, dir, onDir, onNext }: { env: Env; method: Method; dir: string | null; onDir: (d: string) => void; onNext: () => void }) {
  const [free, setFree] = useState<number | null>(null);
  useEffect(() => {
    if (!dir) return setFree(null);
    let live = true;
    api.freeSpace(dir).then((f) => live && setFree(f ?? null));
    return () => { live = false; };
  }, [dir]);
  const need = method.installed_size;
  const short = free != null && need > 0 && free < need * 1.5;
  return (
    <>
      <h1 className="inst-h">Where should Peripheral Studio go?</h1>
      <p className="inst-lead">The recommended folder is in your user profile, so no administrator rights are needed. Your settings are kept separately in {env.system.data_dir || "your profile"} and survive updates.</p>
      <div className="inst-loc">
        <span className="inst-path" title={dir ?? ""}>{dir}</span>
        <Button onClick={async () => {
          const d = await api.browse(dir ?? "");
          if (d) onDir(d.toLowerCase().endsWith("peripheral studio") ? d : `${d.replace(/\\$/, "")}\\Peripheral Studio`);
        }}><Folder size={14} /> Browse</Button>
      </div>
      <div className="inst-space">
        <span>Required <b>{need ? fmtBytes(need) : "unknown"}</b></span>
        <span className={short ? "inst-bad" : ""}>Available <b>{free != null ? fmtBytes(free) : "unknown"}</b></span>
      </div>
      {short && <p className="inst-warn">Not enough free space on this drive. Choose another folder.</p>}
      <div className="inst-foot">
        <span />
        <Button primary onClick={onNext} disabled={short || !dir}>Next</Button>
      </div>
    </>
  );
}

function PrefRow({ label, hint, checked, onChange, disabled }: { label: string; hint?: string; checked: boolean; onChange: (v: boolean) => void; disabled?: boolean }) {
  return (
    <div className={`inst-pref${disabled ? " off" : ""}`}>
      <div><div>{label}</div>{hint && <div className="muted small">{hint}</div>}</div>
      <Toggle checked={checked} onChange={onChange} disabled={disabled} />
    </div>
  );
}

function Options({ prefs, onPrefs, modify, onDone }: { prefs: Prefs; onPrefs: (p: Prefs) => void; modify: boolean; onDone: () => void }) {
  const set = (k: keyof Prefs) => (v: boolean) => onPrefs({ ...prefs, [k]: v });
  return (
    <>
      <h1 className="inst-h">{modify ? "Change options" : "Choose your options"}</h1>
      <div className="inst-prefs">
        <section>
          <h2 className="inst-h2">Shortcuts</h2>
          <PrefRow label="Create a desktop shortcut" checked={prefs.desktop_shortcut} onChange={set("desktop_shortcut")} />
          <PrefRow label="Add Peripheral Studio to the Start menu" checked={prefs.menu_shortcut} onChange={set("menu_shortcut")} />
        </section>
        <section>
          <h2 className="inst-h2">Startup</h2>
          <PrefRow label="Start Peripheral Studio with Windows" hint="Restores your lighting as soon as you sign in." checked={prefs.launch_at_login} onChange={set("launch_at_login")} />
          <PrefRow label="Start in the background" hint="No window at sign-in: Peripheral Studio waits in the tray." checked={prefs.start_silently} onChange={set("start_silently")} disabled={!prefs.launch_at_login} />
        </section>
      </div>
      <div className="inst-foot">
        <span className="muted small">{modify ? "Applied to the installed copy." : "Automatic updates are on. You can change every option later in Settings."}</span>
        <Button primary onClick={onDone}>{modify ? "Apply" : "Install"}</Button>
      </div>
    </>
  );
}

function Maintain({ env, existing, onAction }: { env: Env; existing: Existing; onAction: (a: Action) => void }) {
  const newerInstalled = env.mode === "install" && !env.actions.includes("update") && !env.actions.includes("repair");
  return (
    <>
      <h1 className="inst-h">Peripheral Studio is installed</h1>
      <Facts rows={[
        ["Installed version", existing.version || "Unknown"],
        ...(env.version ? [["This installer", env.version] as [string, string]] : []),
        ["Location", <span className="inst-path">{existing.location}</span>],
        ["Your settings", existing.has_settings ? "Found, and kept unless you remove them when uninstalling" : "None saved yet"],
      ]} />
      {newerInstalled && <p className="inst-warn">The installed version is newer than this installer, so it cannot be replaced by it.</p>}
      <div className="inst-actions">
        {env.actions.map((a, i) => (
          <button key={a} className={`inst-action${i === 0 ? " primary" : ""}`} onClick={() => onAction(a)}>
            <span className="inst-action-label">{ACTION[a].label}{a === "update" ? ` to ${env.version}` : ""}</span>
            <span className="inst-action-hint">{ACTION[a].hint}</span>
          </button>
        ))}
      </div>
    </>
  );
}

function UninstallScreen({ existing, remove, onRemove, onConfirm, onCancel, cancelLabel }: { existing: Existing; remove: boolean; onRemove: (v: boolean) => void; onConfirm: () => void; onCancel: () => void; cancelLabel: string }) {
  return (
    <>
      <h1 className="inst-h">Uninstall Peripheral Studio {existing.version}</h1>
      <p className="inst-lead">The program, its shortcuts, its start-up entry and its entry in Settings › Apps are removed. If it is running, it is asked to exit first, and your devices return to their own lighting.</p>
      <div className="inst-checkrow">
        <Check checked={remove} onChange={onRemove} label="Also remove my settings, profiles, effects and calibration" />
        <p className="muted small">{remove ? "These cannot be recovered after uninstalling." : "Kept for a later installation."}</p>
      </div>
      <div className="inst-foot">
        <Button onClick={onCancel}>{cancelLabel}</Button>
        <Button primary onClick={onConfirm}>Uninstall</Button>
      </div>
    </>
  );
}

/** Speed and remaining time from measured bytes only: shown once they are steady. */
function useRate(snap: Snapshot | null) {
  const samples = useRef<{ t: number; d: number; stage: number }[]>([]);
  const [rate, setRate] = useState<number | null>(null);
  useEffect(() => {
    if (!snap || snap.done == null || snap.unit !== "bytes") {
      samples.current = [];
      setRate(null);
      return;
    }
    const now = performance.now();
    const s = samples.current.filter((x) => x.stage === snap.stage && now - x.t < 3000);
    s.push({ t: now, d: snap.done, stage: snap.stage });
    samples.current = s;
    const first = s[0];
    const span = (now - first.t) / 1000;
    setRate(span >= 1 && snap.done > first.d ? (snap.done - first.d) / span : null);
  }, [snap]);
  return rate;
}

function ProgressScreen({ action, snap, onCancel }: { action: Action; snap: Snapshot | null; onCancel: () => void }) {
  const [now, setNow] = useState(Date.now());
  const [details, setDetails] = useState(false);
  const [log, setLog] = useState("");
  const logRef = useRef<HTMLPreElement>(null);
  const rate = useRate(snap);
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(id);
  }, []);
  useEffect(() => {
    if (details) api.log().then(setLog);
  }, [details, snap?.log_len]);
  useEffect(() => {
    const el = logRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [log]);

  const steps: Step[] = useMemo(() => (snap?.stages ?? []).map((label, i) => ({
    id: `${i}`,
    label,
    state: i < snap!.stage ? "ok" : i === snap!.stage ? "running" : "pending",
  })), [snap]);
  const measured = snap?.total != null && snap.done != null && snap.total > 0;
  const pct = measured ? Math.min(100, Math.floor((snap!.done! / snap!.total!) * 100)) : null;
  const remaining = measured && rate && rate > 0 ? (snap!.total! - snap!.done!) / rate : null;
  const title = action === "uninstall" ? "Uninstalling Peripheral Studio" : action === "update" ? "Updating Peripheral Studio" : action === "repair" ? "Repairing Peripheral Studio" : action === "modify" ? "Applying your changes" : "Installing Peripheral Studio";

  return (
    <>
      <h1 className="inst-h">{title}</h1>
      <div className="inst-progress">
        <div className="inst-op">
          <span className="inst-stage">{snap?.stages[snap.stage] ?? "Starting"}</span>
          {pct != null && <span className="inst-pct">{pct}%</span>}
        </div>
        <Progress done={measured ? snap!.done! : undefined} total={measured ? snap!.total! : undefined} label={title} />
        <div className="inst-meta">
          <span className="inst-opline">{snap?.op || "Starting"}</span>
          <span className="inst-nums">
            {measured && snap!.unit === "bytes" && <span>{fmtBytes(snap!.done!)} of {fmtBytes(snap!.total!)}</span>}
            {measured && snap!.unit === "files" && <span>{snap!.done} of {snap!.total} files</span>}
            {rate != null && <span>{fmtBytes(rate)}/s</span>}
            {remaining != null && remaining > 2 && <span>About {fmtClock(remaining * 1000)} left</span>}
            <span>Elapsed {fmtClock(snap ? now - snap.started : 0)}</span>
          </span>
        </div>
      </div>
      <div className="inst-steps"><ActivityFeed steps={steps} /></div>
      <button className="inst-details-toggle" aria-expanded={details} onClick={() => setDetails(!details)}>
        <ChevronDown size={14} style={{ transform: details ? "rotate(180deg)" : undefined }} /> {details ? "Hide details" : "Show details"}
      </button>
      {details && <pre className="inst-log" ref={logRef}>{log || "Nothing yet."}</pre>}
      <div className="inst-foot">
        <span className="muted small">{snap && !snap.cancellable ? "Files are being changed: please wait until this finishes." : ""}</span>
        <Button onClick={onCancel} disabled={!snap?.cancellable || snap.cancelled}>{snap?.cancelled ? "Cancelling" : "Cancel"}</Button>
      </div>
    </>
  );
}

function Done({ env, action, snap, onClose, onRetry }: { env: Env; action: Action; snap: Snapshot; onClose: () => void; onRetry: () => void }) {
  const o = snap.outcome!;
  const [open, setOpen] = useState(true);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [details, setDetails] = useState(false);
  const [log, setLog] = useState("");
  useEffect(() => { if (details) api.log().then(setLog); }, [details]);
  const cancelled = !o.ok && snap.cancelled;

  async function finish() {
    setBusy(true);
    try {
      if (o.launch && open) await api.launch(o.launch, false);
      await onClose();
    } catch (e) {
      setErr(String(e));
      setBusy(false);
    }
  }

  if (!o.ok) {
    return (
      <>
        <h1 className="inst-h">{cancelled ? "Installation cancelled" : action === "uninstall" ? "Uninstalling did not finish" : action === "update" ? "The update did not finish" : "Installation did not finish"}</h1>
        <p className="inst-lead">{cancelled ? "Nothing was changed. Any files already unpacked were removed." : o.message}</p>
        <button className="inst-details-toggle" aria-expanded={details} onClick={() => setDetails(!details)}>
          <ChevronDown size={14} style={{ transform: details ? "rotate(180deg)" : undefined }} /> {details ? "Hide details" : "Show details"}
        </button>
        {details && <pre className="inst-log">{log}</pre>}
        <div className="inst-foot">
          <Button onClick={onClose}>Close</Button>
          {env.mode !== "update" && <Button primary onClick={onRetry}>Back to start</Button>}
        </div>
      </>
    );
  }
  if (action === "uninstall") {
    return (
      <>
        <h1 className="inst-h">Peripheral Studio was removed</h1>
        <p className="inst-lead">{o.message}</p>
        <div className="inst-foot"><span /><Button primary onClick={onClose}>Finish</Button></div>
      </>
    );
  }
  if (env.mode === "update") {
    return (
      <>
        <Hero version={o.version} />
        <h1 className="inst-h">Peripheral Studio is up to date.</h1>
        <p className="inst-lead">Your settings, profiles and lighting were kept. This window closes by itself.</p>
      </>
    );
  }
  return (
    <>
      <Hero version={o.version} />
      <h1 className="inst-h">{action === "modify" ? "Your changes are saved." : "Peripheral Studio is ready."}</h1>
      <p className="inst-lead">{action === "modify" ? "Shortcuts and start-up are set as you chose." : "Your devices and lighting profiles can now be managed from one place."}</p>
      <Facts rows={[["Installed version", o.version], ["Location", <span className="inst-path">{o.location}</span>]]} />
      {o.launch && (
        <div className="inst-checkrow inst-launch">
          <Check checked={open} onChange={setOpen} label="Launch Peripheral Studio" />
        </div>
      )}
      {err && <p className="inst-warn">{err}</p>}
      <div className="inst-foot">
        <span />
        <Button primary onClick={finish} disabled={busy}>Finish</Button>
      </div>
    </>
  );
}
