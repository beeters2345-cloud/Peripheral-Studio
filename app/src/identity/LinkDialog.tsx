// "Is this the same device?": asked once when a known model appears on a new connection and
// nothing proves whether it is the device the owner already has.
import { useEffect, useRef, useState } from "react";
import { Button } from "../components/Controls";
import { Bluetooth, Cable, MouseIcon, Wireless } from "../components/Icons";
import { DeviceArt } from "../devices/Illustrations";
import { CONNECTION_LABEL, hex4, type DeviceInfo } from "../types";
import { identity, useIdentity, when, type Conn, type Question } from "./api";

export const ConnectionIcon = ({ c, size = 15 }: { c: Conn; size?: number }) => (c === "wired" ? <Cable size={size} /> : c === "bluetooth" ? <Bluetooth size={size} /> : <Wireless size={size} />);
const THROUGH: Record<Conn, string> = { wired: "the USB cable", receiver: "its 2.4 GHz receiver", bluetooth: "Bluetooth" };
const list = (c: Conn[]) => c.map((x) => THROUGH[x]).join(" and ");

function Art({ devices, uuid, model }: { devices: DeviceInfo[]; uuid: string; model: string }) {
  const d = devices.find((x) => x.physical === uuid) ?? devices.find((x) => (x.definition ?? x.adapter) === model);
  return <span className="idl-art">{d ? <DeviceArt device={d} /> : <MouseIcon size={56} color="var(--text-3)" />}</span>;
}

export function LinkDialog({ devices }: { devices: DeviceInfo[] }) {
  const { state, setState } = useIdentity();
  const q = state?.questions[0];
  return q ? <Ask key={q.key} q={q} devices={devices} onDone={setState} /> : null;
}

function Ask({ q, devices, onDone }: { q: Question; devices: DeviceInfo[]; onDone: (s: Awaited<ReturnType<typeof identity.state>>) => void }) {
  const [pick, setPick] = useState(q.candidates[0].uuid);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { box.current?.focus(); }, []);
  const many = q.candidates.length > 1;
  const c = q.candidates.find((x) => x.uuid === pick) ?? q.candidates[0];
  const run = async (f: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);
    try { await f(); onDone(await identity.state()); } catch (e) { setError(String((e as Error)?.message ?? e)); setBusy(false); }
  };
  return (
    <div className="modal-back">
      <div className="modal idl" ref={box} tabIndex={-1} role="dialog" aria-modal="true" aria-labelledby="idl-title" aria-describedby="idl-text"
        onKeyDown={(e) => { if (e.key === "Escape" && !busy) void run(() => identity.later(q.key)); }}>
        <h3 className="card-title" id="idl-title">Is this the same device?</h3>
        <p className="card-desc" id="idl-text">
          We detected a {q.name} connected through {THROUGH[q.connection]}. {many ? `You already have ${q.candidates.length} devices of this model.` : `You already have a ${c.name} saved through ${list(c.connections)}.`} Would you like to link these connections and share your existing settings?
        </p>
        <div className="idl-pair">
          <div className="idl-dev">
            <Art devices={devices} uuid={q.uuid} model={q.model} />
            <strong>{q.name}</strong>
            <span className="idl-conn"><ConnectionIcon c={q.connection} /> {CONNECTION_LABEL[q.connection]}</span>
            <span className="muted small">New · {hex4(q.vid)}:{hex4(q.pid)}</span>
          </div>
          <span className="idl-link" aria-hidden />
          <div className={`idl-dev${many ? " many" : ""}`} role={many ? "radiogroup" : undefined} aria-label={many ? "Which device is it?" : undefined}>
            {many ? q.candidates.map((x) => (
              <button key={x.uuid} role="radio" aria-checked={x.uuid === pick} className={`idl-pick${x.uuid === pick ? " on" : ""}`} onClick={() => setPick(x.uuid)}>
                <strong>{x.name}</strong>
                <span className="idl-conn">{x.connections.map((k) => <ConnectionIcon key={k} c={k} />)} {x.present ? "Connected now" : `Last seen ${when(x.last_seen)}`}</span>
              </button>
            )) : (
              <>
                <Art devices={devices} uuid={c.uuid} model={c.model} />
                <strong>{c.name}</strong>
                <span className="idl-conn">{c.connections.map((k) => <span key={k} className="idl-conn"><ConnectionIcon c={k} /> {CONNECTION_LABEL[k]}</span>)}</span>
                <span className="muted small">{c.present ? "Connected now" : `Last seen ${when(c.last_seen)}`}</span>
              </>
            )}
          </div>
        </div>
        <p className="muted small">The mouse gave no serial number that settles it. Either answer is remembered and can be changed under Connections.</p>
        {error && <p className="small warn-text" role="alert">{error}</p>}
        <div className="modal-actions">
          <Button disabled={busy} onClick={() => void run(() => identity.later(q.key))}>Ask me later</Button>
          <Button disabled={busy} onClick={() => void run(() => identity.change({ op: "reject", key: q.key }))}>No, keep separate</Button>
          <Button primary disabled={busy} onClick={() => void run(() => identity.change({ op: "link", key: q.key, uuid: pick }))}>Yes, link devices</Button>
        </div>
      </div>
    </div>
  );
}
