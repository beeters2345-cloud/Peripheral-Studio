// The first-run guide: shown once, the first time the window is opened on a new installation
// (never after an update or a restart, never for a copy that had settings already). Steps the
// installer already asked are left out; every step can be skipped. No account, no internet.
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button, Select, Toggle } from "./Controls";
import { Logo } from "./Icons";
import { api } from "../lighting/api";
import { shell, type ShellState } from "../shell";
import { updates, type Prefs } from "../updates/api";
import { identityLabel, type DeviceInfo } from "../types";

type Step = "welcome" | "devices" | "startup" | "updates" | "lighting";

export function Onboarding({ devices, onDone, onOpenHardwareTests }: { devices: DeviceInfo[]; onDone: () => void; onOpenHardwareTests: () => void }) {
  const [st, setSt] = useState<ShellState | null>(null);
  const [prefs, setPrefs] = useState<Prefs | null>(null);
  const [step, setStep] = useState<Step>("welcome");
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    shell.state().then(setSt).catch(() => setSt(null));
    updates.state().then((s) => setPrefs(s?.stored.prefs ?? null)).catch(() => setPrefs(null));
  }, []);

  const lit = devices.filter((d) => d.layout && d.adapter);
  const steps: Step[] = ["welcome", "devices",
    ...(st && !st.prefs.installer_answered ? (["startup", "updates"] as Step[]) : []),
    ...(lit.length ? (["lighting"] as Step[]) : [])];
  const at = Math.max(0, steps.indexOf(step));
  const finish = async () => {
    try {
      const s = st ?? (await shell.state());
      await shell.setPrefs({ ...s.prefs, onboarded: true });
    } catch { /* shown again next time: nothing is lost */ }
    onDone();
  };
  const next = () => (at + 1 < steps.length ? setStep(steps[at + 1]) : finish());
  const fail = (e: unknown) => setErr(String((e as Error)?.message ?? e));

  let body: React.ReactNode = null;
  if (step === "welcome") {
    body = (
      <div className="onb-welcome">
        <Logo size={40} />
        <div className="onb-word">Peripheral Studio</div>
        <p>Take control of your peripherals.</p>
        <p className="muted small">Manage lighting, hardware profiles and device settings from one place. Everything stays on this computer: there is no account.</p>
      </div>
    );
  } else if (step === "devices") {
    body = (
      <>
        <div className="card-title">Connected devices</div>
        <p className="small muted">Found automatically, and again whenever a device is plugged in, wakes up or reconnects.</p>
        {devices.length === 0 ? <p className="small">No supported device is connected right now. You can connect one at any time.</p> : (
          <ul className="onb-list">
            {devices.map((d) => <li key={d.id}><span>{d.name}</span><span className="muted small">{identityLabel(d)}</span></li>)}
          </ul>
        )}
        <p className="small muted">
          Some devices receive nothing, not even an identity check, until you allow them.
          {" "}<button className="link" onClick={() => { finish(); onOpenHardwareTests(); }}>Settings › Hardware tests</button> lists them.
        </p>
      </>
    );
  } else if (step === "startup" && st) {
    const p = st.prefs;
    const save = (n: Partial<typeof p>) => shell.setPrefs({ ...p, ...n }).then(setSt).catch(fail);
    body = (
      <>
        <div className="card-title">Start-up</div>
        <Row label="Launch Peripheral Studio when I sign in" on={!!st.login} set={(v) => shell.setLogin(v).then((on) => setSt({ ...st, login: on })).catch(fail)} />
        <Row label="Start silently in the background" on={p.start_silently} set={(v) => save({ start_silently: v })} disabled={!st.login} />
        <Row label="Keep running in the tray when the window is closed" on={p.close_to_tray} set={(v) => save({ close_to_tray: v })} />
        <Row label="Restore my lighting automatically" on={p.restore_lighting} set={(v) => save({ restore_lighting: v })} />
      </>
    );
  } else if (step === "updates") {
    const save = (n: Partial<Prefs>) => prefs && updates.setPrefs({ ...prefs, ...n }).then((s) => s && setPrefs(s.stored.prefs)).catch(fail);
    body = (
      <>
        <div className="card-title">Updates</div>
        <p className="small muted">Only GitHub is contacted, and nothing about you or your devices is sent. Peripheral Studio works without internet.</p>
        {prefs ? <>
          <Row label="Check for updates automatically" on={prefs.auto_check} set={(v) => save({ auto_check: v })} />
          <Row label="Download updates automatically" on={prefs.auto_download} set={(v) => save({ auto_download: v })} />
        </> : <p className="small muted">This copy does not update itself.</p>}
      </>
    );
  } else if (step === "lighting") {
    body = (
      <>
        <div className="card-title">Lighting profiles</div>
        <p className="small muted">The active profile is applied now and restored whenever the device connects.</p>
        {[...new Map(lit.map((d) => [d.adapter!, d])).values()].map((d) => <ProfileRow key={d.adapter} device={d} onError={fail} />)}
      </>
    );
  }

  return (
    <div className="modal-back">
      <div className="modal onb" role="dialog" aria-label="Welcome to Peripheral Studio">
        <div className="onb-body" key={step}>{body}</div>
        {err && <p className="small upd-err">{err}</p>}
        <div className="onb-foot">
          <span className="onb-dots" aria-hidden>{steps.map((s, i) => <span key={s} className={i === at ? "on" : ""} />)}</span>
          <div className="modal-actions">
            {step === "welcome" ? <Button onClick={finish}>Skip</Button> : <Button onClick={() => setStep(steps[at - 1])}>Back</Button>}
            <Button primary onClick={next}>{at + 1 < steps.length ? (step === "welcome" ? "Get started" : "Next") : "Done"}</Button>
          </div>
        </div>
      </div>
    </div>
  );
}

function Row({ label, on, set, disabled }: { label: string; on: boolean; set: (v: boolean) => void; disabled?: boolean }) {
  return (
    <div className="setting-row">
      <div className="setting-text"><span className="flabel">{label}</span></div>
      <Toggle checked={on} disabled={disabled} onChange={set} />
    </div>
  );
}

function ProfileRow({ device, onError }: { device: DeviceInfo; onError: (e: unknown) => void }) {
  const [list, setList] = useState<{ profiles: { id: string; name: string }[]; active: string | null } | null>(null);
  useEffect(() => { api.profiles(device.adapter!).then(setList).catch(() => setList(null)); }, [device.adapter]);
  if (!list || list.profiles.length === 0) {
    return <div className="setting-row"><div className="setting-text"><span className="flabel">{device.name}</span><span className="fnote">No profiles yet: create one on the device's Lighting page.</span></div></div>;
  }
  const choose = (id: string) =>
    invoke("profile_apply", { adapter: device.adapter, id }).then(() => setList({ ...list, active: id })).catch(onError);
  return (
    <div className="setting-row">
      <div className="setting-text"><span className="flabel">{device.name}</span></div>
      <Select value={list.active ?? ""} width={200}
        options={[...(list.active ? [] : [{ value: "", label: "No active profile" }]), ...list.profiles.map((p) => ({ value: p.id, label: p.name }))]}
        onChange={(v) => v && choose(v)} />
    </div>
  );
}
