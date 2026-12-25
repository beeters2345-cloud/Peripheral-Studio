import { useEffect, useState } from "react";
import { hasBackend } from "../backend";
import { shortcuts, type Shortcut, type Shortcuts } from "../shell";
import { Card, Notice, Section } from "../components/Blocks";
import { Close, Lock } from "../components/Icons";
import { ConnectionIcon } from "../identity/LinkDialog";
import { DeviceArt } from "../devices/Illustrations";
import { CONNECTION_LABEL, hex4, identityLabel, type DeviceInfo } from "../types";

export type HomeTab = "dashboard" | "devices" | "desk" | "shortcuts";
export const HOME_TABS: { id: HomeTab; label: string }[] = [
  { id: "dashboard", label: "Dashboard" },
  { id: "devices", label: "Devices" },
  { id: "desk", label: "Chroma Studio" },
  { id: "shortcuts", label: "Global Shortcuts" },
];

/** Charge as a number and a small bar that moves to a new level when one is read. */
function BatteryLevel({ level }: { level: number }) {
  return (
    <span className={`batt${level <= 15 ? " low" : ""}`} aria-label={`Battery ${level}%`}>
      <span className="batt-num">{level}%</span>
      <span className="batt-bar" aria-hidden><span style={{ transform: `scaleX(${Math.min(100, Math.max(0, level)) / 100})` }} /></span>
    </span>
  );
}

function Tile({ d, onOpen }: { d: DeviceInfo; onOpen: () => void }) {
  const writable = d.identity.state === "confirmed";
  return (
    <button className="tile" onClick={onOpen}>
      <span className="corner">
        {d.battery !== null && <BatteryLevel level={d.battery} />}
        {!writable && <span className="tooltip" data-tip={d.identity.detail}><Lock size={15} /></span>}
        <span className="tooltip" data-tip={CONNECTION_LABEL[d.connection]}><ConnectionIcon c={d.connection} /></span>
        {d.standby?.map((c) => <span key={c} className="tooltip standby" data-tip={`${CONNECTION_LABEL[c]}: also connected, not in use`}><ConnectionIcon c={c} /></span>)}
      </span>
      <span className="art"><DeviceArt device={d} /></span>
      <span className="name">{d.name}</span>
      <span className="sub">{CONNECTION_LABEL[d.connection]} · {identityLabel(d)}</span>
    </button>
  );
}

function NoDevices({ backend }: { backend: boolean }) {
  return (
    <div className="empty">
      <div className="big">{backend ? "No peripherals connected" : "Device service not running"}</div>
      {backend
        ? "Keyboards, mice and other peripherals appear here as soon as Windows reports them, with or without lighting support. Settings → Diagnostics shows everything discovery saw."
        : "This window is not connected to the Peripheral Studio core, so no hardware can be shown."}
    </div>
  );
}

export function Dashboard({ devices, backend, onOpen }: { devices: DeviceInfo[]; backend: boolean; onOpen: (id: string) => void }) {
  return (
    <>
      <Section title="Devices">
        {devices.length === 0 ? (
          <NoDevices backend={backend} />
        ) : (
          <div className="grid">
            {devices.map((d) => <Tile key={d.id} d={d} onOpen={() => onOpen(d.id)} />)}
          </div>
        )}
      </Section>
    </>
  );
}

export function DeviceList({ devices, backend, onOpen }: { devices: DeviceInfo[]; backend: boolean; onOpen: (id: string) => void }) {
  if (devices.length === 0) return <NoDevices backend={backend} />;
  return (
    <div className="stack">
      {devices.map((d) => (
        <Card key={d.id} title={d.name}>
          <dl className="kv">
            <dt>Connection</dt><dd>{CONNECTION_LABEL[d.connection]}</dd>
            <dt>USB ids</dt><dd>{hex4(d.vid)}:{hex4(d.pid)}</dd>
            <dt>Firmware</dt><dd>{d.firmware ?? "Not read"}</dd>
            <dt>Identity</dt><dd>{identityLabel(d)}. {d.identity.detail}</dd>
            <dt>HID interfaces</dt><dd>{d.interfaces} grouped into this device</dd>
            <dt>Also controlled by</dt><dd>{d.conflicts.length ? d.conflicts.join(", ") : "Nothing detected"}</dd>
            <dt>Device id</dt><dd>{d.id}</dd>
          </dl>
          <p style={{ marginTop: 16 }}>
            <button className="pill active" onClick={() => onOpen(d.id)}>Open</button>
          </p>
        </Card>
      ))}
    </div>
  );
}

/** The combination a key press stands for, named as shortcuts.rs reads it. */
function combination(e: KeyboardEvent): { text: string; key: boolean } {
  const c = e.code;
  const named: Record<string, string> = { Space: "Space", PageUp: "PageUp", PageDown: "PageDown", End: "End", Home: "Home", ArrowLeft: "Left", ArrowUp: "Up", ArrowRight: "Right", ArrowDown: "Down", Insert: "Insert", Delete: "Delete", Pause: "Pause" };
  const key = /^Key[A-Z]$/.test(c) ? c[3] : /^Digit\d$/.test(c) ? c[5] : /^F\d{1,2}$/.test(c) ? c : named[c];
  return { text: [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Win", key].filter(Boolean).join("+"), key: !!key };
}

function ShortcutRow({ s, onChange }: { s: Shortcut; onChange: (keys: string | null) => Promise<void> }) {
  const [recording, setRecording] = useState(false);
  const [held, setHeld] = useState("");
  const [error, setError] = useState<string | null>(null);
  const save = (keys: string | null) => { setRecording(false); setHeld(""); onChange(keys).then(() => setError(null)).catch((e) => setError(String((e as Error)?.message ?? e))); };
  useEffect(() => {
    if (!recording) return;
    const stop = () => { setRecording(false); setHeld(""); };
    const key = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.type === "keydown" && e.key === "Escape") return stop();
      const c = combination(e);
      if (e.type === "keydown" && c.key) save(c.text); else setHeld(c.text);
    };
    window.addEventListener("keydown", key, true);
    window.addEventListener("keyup", key, true);
    window.addEventListener("blur", stop);
    return () => { window.removeEventListener("keydown", key, true); window.removeEventListener("keyup", key, true); window.removeEventListener("blur", stop); };
  });
  return (
    <div className="setting-row">
      <div className="setting-text">
        <span className="flabel">{s.label}</span>
        {(error ?? s.error) && <span className="fnote warn-text" role="alert">{error ?? s.error}</span>}
      </div>
      <div className="row">
        <button className={`shortcut${recording ? " recording" : ""}`} aria-label={`Shortcut for ${s.label}`} onClick={() => { setError(null); setRecording(!recording); }}>
          {recording ? (held ? `${held}+…` : "Press the keys") : s.keys?.split("+").map((k) => <kbd key={k}>{k}</kbd>) ?? <span className="muted">Not set</span>}
        </button>
        <button className="iconbtn" aria-label={`Remove the shortcut for ${s.label}`} title="Remove" disabled={!s.keys} onClick={() => save(null)}><Close /></button>
      </div>
    </div>
  );
}

export function GlobalShortcuts() {
  const [st, setSt] = useState<Shortcuts | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => { if (hasBackend()) shortcuts.get().then(setSt).catch((e) => setError(String(e?.message ?? e))); }, []);
  return (
    <div className="stack">
      <Card title="Global shortcuts">
        <p className="card-desc">
          These work while a game or another program is in front. Click a field and press the keys; Esc cancels. Switching profiles moves every
          connected device to its next saved profile. Windows reports only the combinations you choose here, never other typing.
        </p>
        {error && <p className="small upd-err">{error}</p>}
        {st && !st.available && <Notice><span>Global shortcuts are available on Windows only for now.</span></Notice>}
        {st?.available && st.actions.map((s) => <ShortcutRow key={s.id} s={s} onChange={(keys) => shortcuts.set(s.id, keys).then(setSt)} />)}
      </Card>
    </div>
  );
}
