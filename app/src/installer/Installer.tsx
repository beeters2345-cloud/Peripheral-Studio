// Peripheral Studio Setup: the same design language as the app (tokens, toggles, buttons,
// progress bar and step list), in a compact window. Every number shown comes from the backend.
import { useEffect, useMemo, useRef, useState } from "react";
import { Button, Check, Toggle } from "../components/Controls";
import { ActivityFeed, Progress, type Step } from "../components/Activity";
import { ChevronDown, ChevronLeft, Close, Folder, Logo, Minimize } from "../components/Icons";
import { api, type Action, type Env, type Existing, type Method, type MethodId, type Prefs, type Snapshot } from "./api";

type Screen = "welcome" | "maintain" | "type" | "prefs" | "uninstall" | "progress" | "done";

const fmtBytes = (b: number) => (b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1e3))} KB`);
const fmtClock = (ms: number) => {
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
};
const METHOD_NAME: Record<MethodId, string> = { standard: "Standard installation", custom: "Custom installation", portable: "Portable", appimage: "AppImage", deb: "DEB package", rpm: "RPM package", app: "Applications" };
const ACTION: Record<Action, { label: string; hint: string }> = {
  install: { label: "Install", hint: "" },
  update: { label: "Update", hint: "Install the newer version in the same place. Your settings, profiles and calibration stay as they are." },
  repair: { label: "Repair", hint: "Put back missing or damaged program files. Your settings are not touched." },
  modify: { label: "Modify", hint: "Change shortcuts, start-up and update choices." },
  reinstall: { label: "Reinstall", hint: "Install this version again from scratch. Your settings are kept." },
  uninstall: { label: "Uninstall", hint: "Remove Peripheral Studio. You choose whether your settings go too." },
};

export function Installer() {
  const [env, setEnv] = useState<Env | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [screen, setScreen] = useState<Screen>("welcome");
  const [history, setHistory] = useState<Screen[]>([]);
  const [action, setAction] = useState<Action>("install");
  const [method, setMethod] = useState<MethodId>("standard");
  const [dir, setDir] = useState<string | null>(null);
  const [prefs, setPrefs] = useState<Prefs | null>(null);
  const [removeData, setRemoveData] = useState(false);
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    const t0 = performance.now();
    api.environment().then(
      (e) => {
        setEnv(e);
        setPrefs(e.defaults);
        const rec = e.methods.find((m) => m.recommended && m.available) ?? e.methods.find((m) => m.available);
        if (rec) {
          setMethod(rec.id);
          setDir(rec.default_dir);
        }
        if (e.existing) setScreen("maintain");
        console.info(`environment read in ${Math.round(performance.now() - t0)} ms`);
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

  const m = env?.methods.find((x) => x.id === method);

  async function begin(a: Action, mid: MethodId, p: Prefs, folder: string | null, remove = false) {
    setNotice(null);
    setAction(a);
    setSnap(null);
    setScreen("progress");
    setHistory([]);
    try {
      await api.start({ action: a, method: mid, dir: folder, prefs: p, remove_data: remove });
      const s = await api.progress();
      if (s) setSnap(s);
    } catch (e) {
      setSnap({ stages: [], stage: 0, op: "", done: null, total: null, unit: null, started: Date.now(), stage_started: Date.now(), cancellable: false, cancelled: false, log_len: 0, outcome: { ok: false, message: String(e), version: env?.version ?? "", location: null, launch: null } });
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

  const canBack = history.length > 0 && screen !== "progress" && screen !== "done";

  return (
    <div className="inst">
      <TitleBar beta={env?.system.beta} onBack={canBack ? back : undefined} onClose={close} />
      <main className="inst-main">
        {loadError && <Fatal message={loadError} onClose={close} />}
        {!loadError && !env && <Reading />}
        {env && prefs && (
          <div className="inst-screen" key={screen}>
            {screen === "welcome" && (
              <Welcome env={env} method={m} onInstall={() => m && begin("install", m.id, m.id === "portable" ? portablePrefs(prefs) : prefs, m.default_dir)} onCustomise={() => go("type")} onClose={close} />
            )}
            {screen === "maintain" && env.existing && (
              <Maintain env={env} existing={env.existing} onAction={(a) => {
                const ex = env.existing!;
                setAction(a);
                if (a === "uninstall") return go("uninstall");
                const p = { ...prefs, desktop_shortcut: ex.desktop_shortcut, menu_shortcut: ex.menu_shortcut };
                setPrefs(p);
                setMethod(ex.method);
                setDir(ex.method === "appimage" ? null : ex.location);
                if (a === "modify") return go("prefs");
                begin(a, ex.method, p, ex.location);
              }} />
            )}
            {screen === "type" && (
              <TypeScreen env={env} value={method} onChange={(id) => {
                const nm = env.methods.find((x) => x.id === id)!;
                setMethod(id);
                setDir(nm.default_dir);
              }} onNext={() => go("prefs")} />
            )}
            {screen === "prefs" && m && (
              <PrefsScreen env={env} method={m} action={action === "modify" ? "modify" : "install"} dir={dir} onDir={setDir} prefs={prefs} onPrefs={setPrefs}
                onInstall={() => begin(action === "modify" ? "modify" : "install", m.id, m.id === "portable" ? portablePrefs(prefs) : prefs, dir)} />
            )}
            {screen === "uninstall" && env.existing && (
              <UninstallScreen existing={env.existing} remove={removeData} onRemove={setRemoveData} onConfirm={() => begin("uninstall", env.existing!.method, prefs, null, removeData)} onCancel={back} />
            )}
            {screen === "progress" && <ProgressScreen action={action} snap={snap} onCancel={() => api.cancel()} />}
            {screen === "done" && snap?.outcome && (
              <Done env={env} action={action} snap={snap} prefs={prefs} onClose={close} onRetry={() => { setSnap(null); setScreen(env.existing ? "maintain" : "welcome"); setHistory([]); }} />
            )}
          </div>
        )}
        {notice && <div className="inst-notice" role="status">{notice}</div>}
      </main>
    </div>
  );
}

const portablePrefs = (p: Prefs): Prefs => ({ ...p, desktop_shortcut: false, menu_shortcut: false, launch_at_login: false, auto_download: false });

function TitleBar({ beta, onBack, onClose }: { beta?: boolean; onBack?: () => void; onClose: () => void }) {
  return (
    <div className="inst-title" data-tauri-drag-region>
      {onBack ? (
        <button className="iconbtn" aria-label="Back" onClick={onBack}><ChevronLeft /></button>
      ) : (
        <span className="inst-title-logo" data-tauri-drag-region><Logo size={16} /></span>
      )}
      <span className="inst-title-text" data-tauri-drag-region>Peripheral Studio Setup</span>
      {beta && <span className="beta-badge">Beta</span>}
      <div className="drag" data-tauri-drag-region />
      <div className="winctl">
        <button aria-label="Minimize" onClick={() => api.minimize()}><Minimize /></button>
        <button className="close" aria-label="Close" onClick={onClose}><Close /></button>
      </div>
    </div>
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

function Facts({ rows }: { rows: [string, React.ReactNode][] }) {
  return (
    <dl className="inst-facts">
      {rows.map(([k, v]) => (
        <div key={k}><dt>{k}</dt><dd>{v}</dd></div>
      ))}
    </dl>
  );
}

function Welcome({ env, method, onInstall, onCustomise, onClose }: { env: Env; method?: Method; onInstall: () => void; onCustomise: () => void; onClose: () => void }) {
  const sys = env.system;
  const blocked = !sys.supported || !method;
  return (
    <>
      <div className="inst-hero">
        <Logo size={44} />
        <div>
          <div className="inst-word">Peripheral Studio</div>
          <div className="inst-ver">
            Version {env.version}
            <span className={`badge${sys.beta ? "" : " usable"}`}>{sys.beta ? "Beta" : "Stable"}</span>
          </div>
        </div>
      </div>
      <h1 className="inst-h">Take control of your peripherals.</h1>
      <p className="inst-lead">Manage lighting, hardware profiles and device settings from one place.</p>
      <Facts rows={[
        ["System", sys.os_label],
        ["Architecture", sys.arch_label],
        ["Installation", method ? `${method.label}${method.recommended ? " (recommended)" : ""}` : "None available"],
        ["Size on disk", method?.installed_size ? `About ${fmtBytes(method.installed_size)}` : "Unknown"],
      ]} />
      {sys.reason && <p className="inst-warn">{sys.reason}</p>}
      {!sys.reason && sys.note && <p className="muted small inst-note">{sys.note}</p>}
      <div className="inst-foot">
        <Button onClick={onClose}>Close</Button>
        <div className="inst-foot-r">
          <Button onClick={onCustomise} disabled={!sys.supported}>Customise installation</Button>
          <Button primary onClick={onInstall} disabled={blocked}>Install</Button>
        </div>
      </div>
    </>
  );
}

function Maintain({ env, existing, onAction }: { env: Env; existing: Existing; onAction: (a: Action) => void }) {
  const newerInstalled = !env.actions.includes("update") && !env.actions.includes("repair");
  return (
    <>
      <h1 className="inst-h">Peripheral Studio is installed</h1>
      <Facts rows={[
        ["Installed version", existing.version || "Unknown"],
        ["This installer", env.version],
        ["Location", <span className="inst-path">{existing.location}</span>],
        ["Installation type", METHOD_NAME[existing.method]],
        ["Your settings", existing.has_settings ? "Found, and kept by every option except a full uninstall" : "None saved yet"],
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

function TypeScreen({ env, value, onChange, onNext }: { env: Env; value: MethodId; onChange: (m: MethodId) => void; onNext: () => void }) {
  return (
    <>
      <h1 className="inst-h">Installation type</h1>
      <div className="inst-methods" role="radiogroup">
        {env.methods.map((m) => (
          <button key={m.id} role="radio" aria-checked={value === m.id} disabled={!m.available}
            className={`inst-method${value === m.id ? " on" : ""}`} onClick={() => onChange(m.id)}>
            <span className="inst-radio" aria-hidden />
            <span className="inst-method-body">
              <span className="inst-method-title">
                {m.label}
                {m.recommended && <span className="badge usable">Recommended</span>}
                {m.needs_admin && <span className="badge">Password</span>}
              </span>
              <span className="inst-method-desc">{m.available ? m.description : m.reason}</span>
            </span>
            {m.installed_size > 0 && <span className="inst-method-size">{fmtBytes(m.installed_size)}</span>}
          </button>
        ))}
      </div>
      <div className="inst-foot"><span /><Button primary onClick={onNext} disabled={!env.methods.find((m) => m.id === value)?.available}>Next</Button></div>
    </>
  );
}

function PrefRow({ label, hint, checked, onChange, disabled }: { label: string; hint?: string; checked: boolean; onChange: (v: boolean) => void; disabled?: boolean }) {
  return (
    <div className="inst-pref">
      <div><div>{label}</div>{hint && <div className="muted small">{hint}</div>}</div>
      <Toggle checked={checked} onChange={onChange} disabled={disabled} />
    </div>
  );
}

function PrefsScreen({ env, method, action, dir, onDir, prefs, onPrefs, onInstall }: {
  env: Env; method: Method; action: "install" | "modify"; dir: string | null; onDir: (d: string) => void; prefs: Prefs; onPrefs: (p: Prefs) => void; onInstall: () => void;
}) {
  const [free, setFree] = useState<number | null>(null);
  useEffect(() => {
    if (!dir) return setFree(null);
    let live = true;
    api.freeSpace(dir).then((f) => live && setFree(f ?? null));
    return () => { live = false; };
  }, [dir]);
  const set = (k: keyof Prefs) => (v: boolean) => onPrefs({ ...prefs, [k]: v });
  const g = (x: string) => method.groups.includes(x);
  const portable = method.id === "portable";
  const need = method.installed_size;
  const short = free != null && need > 0 && free < need * 1.5;
  const fileManager = env.system.os === "macos" ? "Finder" : env.system.os === "linux" ? "your application menu" : "the Start menu";
  return (
    <>
      <h1 className="inst-h">{action === "modify" ? "Change your choices" : method.label}</h1>
      <div className="inst-prefs">
        {action === "install" && dir && (
          <section>
            <h2 className="inst-h2">General</h2>
            <div className="inst-loc">
              <span className="inst-path" title={dir}>{dir}</span>
              {method.choose_dir && <Button onClick={async () => { const d = await api.browse(dir); if (d) onDir(portable || d.toLowerCase().endsWith("peripheral studio") ? d : `${d}${env.system.os === "windows" ? "\\" : "/"}Peripheral Studio`); }}><Folder size={14} /> Browse</Button>}
            </div>
            <div className="inst-space">
              <span>Required <b>{need ? fmtBytes(need) : "unknown"}</b></span>
              <span className={short ? "inst-bad" : ""}>Available <b>{free != null ? fmtBytes(free) : "unknown"}</b></span>
            </div>
          </section>
        )}
        {g("shortcuts") && (
          <section>
            <h2 className="inst-h2">Shortcuts</h2>
            <PrefRow label="Create a desktop shortcut" checked={prefs.desktop_shortcut} onChange={set("desktop_shortcut")} />
            <PrefRow label={`Add Peripheral Studio to ${fileManager}`} checked={prefs.menu_shortcut} onChange={set("menu_shortcut")} />
          </section>
        )}
        {g("menu") && (
          <section>
            <h2 className="inst-h2">Desktop integration</h2>
            <PrefRow label="Add Peripheral Studio to the application menu" checked={prefs.menu_shortcut} onChange={set("menu_shortcut")} />
          </section>
        )}
        {g("udev") && (
          <section>
            <h2 className="inst-h2">Device access</h2>
            <PrefRow label="Allow access to supported peripherals" hint="Installs a rule for Peripheral Studio's supported devices only. Asks for your password once." checked={prefs.udev_rules} onChange={set("udev_rules")} />
          </section>
        )}
        {(g("startup") || portable) && (
          <section>
            <h2 className="inst-h2">Startup</h2>
            {g("startup") && <PrefRow label="Launch Peripheral Studio when I sign in" checked={prefs.launch_at_login} onChange={set("launch_at_login")} />}
            {g("startup") && <PrefRow label="Start silently in the background" hint="No window at sign-in: your lighting is restored and the app waits in the tray." checked={prefs.start_silently} onChange={set("start_silently")} disabled={!prefs.launch_at_login} />}
            <PrefRow label="Minimise to the tray when closed" checked={prefs.close_to_tray} onChange={set("close_to_tray")} />
            <PrefRow label="Automatically restore my previous lighting profile" checked={prefs.restore_lighting} onChange={set("restore_lighting")} />
          </section>
        )}
        {(g("updates") || g("updates-check")) && (
          <section>
            <h2 className="inst-h2">Updates</h2>
            <PrefRow label="Automatically check for updates" checked={prefs.auto_check} onChange={set("auto_check")} />
            {g("updates") && <PrefRow label="Automatically download updates" hint={method.id === "deb" || method.id === "rpm" ? "Downloaded and verified in the background, then installed through your package manager when you approve it." : undefined} checked={prefs.auto_download} onChange={set("auto_download")} disabled={!prefs.auto_check} />}
            <PrefRow label={portable ? "Tell me when a new version is out" : "Notify me when an update is ready"} checked={prefs.notify_ready} onChange={set("notify_ready")} disabled={!prefs.auto_check} />
            <PrefRow label="Show release notes after updating" checked={prefs.show_notes} onChange={set("show_notes")} />
            <PrefRow label="Receive prerelease versions" hint="Betas arrive earlier and may be less stable." checked={prefs.prereleases} onChange={set("prereleases")} />
          </section>
        )}
      </div>
      {short && <p className="inst-warn">Not enough free space on this drive.</p>}
      <div className="inst-foot">
        <span className="muted small">{method.needs_admin ? "Your system asks for your password during installation." : "No administrator rights needed."}</span>
        <Button primary onClick={onInstall} disabled={short}>{action === "modify" ? "Apply" : "Install"}</Button>
      </div>
    </>
  );
}

function UninstallScreen({ existing, remove, onRemove, onConfirm, onCancel }: { existing: Existing; remove: boolean; onRemove: (v: boolean) => void; onConfirm: () => void; onCancel: () => void }) {
  return (
    <>
      <h1 className="inst-h">Uninstall Peripheral Studio {existing.version}</h1>
      <p className="inst-lead">The program, its shortcuts and its start-up entry are removed. If it is running, it is asked to exit first, and your devices return to their own lighting.</p>
      <div className="inst-checkrow">
        <Check checked={remove} onChange={onRemove} label="Also remove my settings, profiles, effects and calibration" />
        <p className="muted small">{remove ? "These cannot be recovered after uninstalling." : "Kept for a later installation."}</p>
      </div>
      <div className="inst-foot">
        <Button onClick={onCancel}>Cancel</Button>
        <Button primary onClick={onConfirm}>Uninstall</Button>
      </div>
    </>
  );
}

/** Speed and remaining time from measured progress only: shown once it is steady. */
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
          <span className="inst-stage">{snap ? `${snap.stages[snap.stage] ?? "Preparing installation"}` : "Preparing installation"}</span>
          {pct != null && <span className="inst-pct">{pct}%</span>}
        </div>
        <Progress done={measured ? snap!.done! : undefined} total={measured ? snap!.total! : undefined} label={title} />
        <div className="inst-meta">
          <span className="inst-opline">{snap?.op || "Starting"}</span>
          <span className="inst-nums">
            {measured && snap!.unit === "bytes" && <span>{fmtBytes(snap!.done!)} of {fmtBytes(snap!.total!)}</span>}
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

function Done({ env, action, snap, prefs, onClose, onRetry }: { env: Env; action: Action; snap: Snapshot; prefs: Prefs; onClose: () => void; onRetry: () => void }) {
  const o = snap.outcome!;
  const [background, setBackground] = useState(prefs.start_silently && action !== "uninstall");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [details, setDetails] = useState(false);
  const [log, setLog] = useState("");
  useEffect(() => { if (details) api.log().then(setLog); }, [details]);
  const cancelled = !o.ok && snap.cancelled;

  async function finish(open: boolean) {
    setBusy(true);
    try {
      if (o.launch && (open || background)) await api.launch(o.launch, !open);
      await onClose();
    } catch (e) {
      setErr(String(e));
      setBusy(false);
    }
  }

  if (!o.ok) {
    return (
      <>
        <h1 className="inst-h">{cancelled ? "Installation cancelled" : action === "uninstall" ? "Uninstalling did not finish" : "Installation did not finish"}</h1>
        <p className="inst-lead">{cancelled ? "Nothing was changed. Any files already unpacked were removed." : o.message}</p>
        <button className="inst-details-toggle" aria-expanded={details} onClick={() => setDetails(!details)}>
          <ChevronDown size={14} style={{ transform: details ? "rotate(180deg)" : undefined }} /> {details ? "Hide details" : "Show details"}
        </button>
        {details && <pre className="inst-log">{log}</pre>}
        <div className="inst-foot">
          <Button onClick={onClose}>Close</Button>
          <Button primary onClick={onRetry}>Back to start</Button>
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
  return (
    <>
      <div className="inst-hero">
        <Logo size={44} />
        <div>
          <div className="inst-word">Peripheral Studio</div>
          <div className="inst-ver">Version {o.version}<span className={`badge${env.system.beta ? "" : " usable"}`}>{env.system.beta ? "Beta" : "Stable"}</span></div>
        </div>
      </div>
      <h1 className="inst-h">{action === "modify" ? "Your changes are saved." : "Peripheral Studio is ready."}</h1>
      <p className="inst-lead">Your devices and lighting profiles can now be managed from one place.</p>
      <Facts rows={[["Installed version", o.version], ["Location", <span className="inst-path">{o.location}</span>]]} />
      {o.launch && (
        <div className="inst-pref inst-bg">
          <div><div>Start in the background when I click Finish</div><div className="muted small">Restores your lighting without opening a window.</div></div>
          <Toggle checked={background} onChange={setBackground} />
        </div>
      )}
      {err && <p className="inst-warn">{err}</p>}
      <div className="inst-foot">
        {o.launch ? <Button onClick={() => finish(true)} disabled={busy}>Open Peripheral Studio</Button> : <span />}
        <Button primary onClick={() => finish(false)} disabled={busy}>Finish</Button>
      </div>
    </>
  );
}
