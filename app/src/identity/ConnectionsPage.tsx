// CONNECTIONS: the ways one physical device is connected, its name, and corrections.
import { useState } from "react";
import { Card, Notice } from "../components/Blocks";
import { Button, Field, Select, Slider } from "../components/Controls";
import { api, type Settings } from "../lighting/api";
import { CONNECTION_LABEL, hex4, type DeviceInfo } from "../types";
import { identity, useIdentity, when, type Change, type Link } from "./api";
import { ConnectionIcon } from "./LinkDialog";

const BY: Record<Link["by"], string> = { first: "First connection", serial: "Same serial number", owner: "Linked by you" };

export function ConnectionsPage({ device }: { device: DeviceInfo }) {
  const { state, setState } = useIdentity();
  const [name, setName] = useState<string | null>(null);
  const [other, setOther] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [sure, setSure] = useState<{ text: string; go: string; change: Change } | null>(null);
  const me = state?.devices.find((d) => d.uuid === device.physical);
  if (!state || !me) return <div className="stack"><Notice><span>This device is still being identified.</span></Notice></div>;
  const run = async (change: Change) => {
    setError(null);
    setSure(null);
    try { setState(await identity.change(change)); setName(null); setOther(""); } catch (e) { setError(String((e as Error)?.message ?? e)); }
  };
  const using = me.links.find((l) => l.connection === device.connection && me.present.includes(l.key));
  const pick = me.others.find((o) => o.uuid === other);
  return (
    <div className="stack">
      {error && <Notice tone="warn"><span role="alert">{error}</span></Notice>}
      <Card title="Name">
        <form className="row" onSubmit={(e) => { e.preventDefault(); if (name !== null) void run({ op: "rename", uuid: me.uuid, name }); }}>
          <input className="text" aria-label="Device name" maxLength={60} value={name ?? me.title} onChange={(e) => setName(e.target.value)} />
          <Button primary disabled={name === null || name.trim() === me.title} onClick={() => name !== null && void run({ op: "rename", uuid: me.uuid, name })}>Rename</Button>
          {me.name && <Button onClick={() => void run({ op: "rename", uuid: me.uuid, name: "" })}>Use {me.product}</Button>}
        </form>
      </Card>
      <Card title="Connections" help="Every connection listed here is this one device. They share its name, button profiles and on-board settings. Lighting is shared by all devices of the same model.">
        <ul className="idc">
          {me.links.map((l) => {
            const here = me.present.includes(l.key);
            return (
              <li key={l.key}>
                <ConnectionIcon c={l.connection} size={18} />
                <span className="idc-text">
                  <span className="flabel">{CONNECTION_LABEL[l.connection]}</span>
                  <span className="fnote">{hex4(l.vid)}:{hex4(l.pid)} · {BY[l.by]} · {here ? "connected" : `last seen ${when(l.last_seen)}`}</span>
                </span>
                {l === using ? <span className="badge usable">In use</span> : here && <span className="badge tooltip" data-tip="Connected as well. Only the connection in use is sent settings.">Standby</span>}
                <Button disabled={me.links.length < 2} title="Makes this connection a device of its own, with a copy of the settings" onClick={() => setSure({ text: `${CONNECTION_LABEL[l.connection]} becomes a separate device with a copy of the current settings.`, go: "Separate", change: { op: "unlink", key: l.key } })}>Unlink</Button>
                <Button disabled={here} title={here ? "Disconnect it first" : undefined} onClick={() => setSure({ text: me.links.length > 1 ? `${CONNECTION_LABEL[l.connection]} is removed from this device. It is asked about again when it returns.` : "This is the last connection, so the device and its settings are forgotten. A backup of the settings is kept.", go: "Forget", change: { op: "forget", key: l.key } })}>Forget</Button>
              </li>
            );
          })}
        </ul>
        {device.connection === "receiver" && device.identity.state === "deferred" && <p className="muted small">The receiver is plugged in. The device itself is not answering.</p>}
      </Card>
      {me.others.length > 0 && (
        <Card title="Link another connection" help="For a device that shows up twice. Both configurations are backed up and the change can be undone below.">
          <p className="card-desc">Choose the entry that is really this device. Its connections move here; where both have settings, the ones of "{me.title}" are used.</p>
          <div className="row">
            <Select label="Device" width={320} value={other} onChange={setOther} options={[{ value: "", label: "Choose a device" }, ...me.others.map((o) => ({ value: o.uuid, label: `${o.name} (${o.connections.map((c) => CONNECTION_LABEL[c]).join(", ")}${o.present ? ", connected" : ""})` }))]} />
            <Button primary disabled={!pick} onClick={() => pick && setSure({ text: `"${pick.name}" becomes part of "${me.title}".`, go: "Merge", change: { op: "merge", keep: me.uuid, other: pick.uuid } })}>Merge</Button>
          </div>
        </Card>
      )}
      {device.layout && device.lighting && device.kind === "mouse" && <BrightnessLimit device={device} />}
      {state.history.length > 0 && (
        <Card title="Recent changes">
          <ul className="idc">
            {state.history.slice(0, 6).map((h) => (
              <li key={h.id}><span className="idc-text"><span className="flabel">{h.text}</span><span className="fnote">{when(h.time)}</span></span>
                <Button title="Brings back both configurations as they were" onClick={() => setSure({ text: `This takes back "${h.text}" and brings both configurations back as they were then. The current ones are kept as a backup.`, go: "Undo", change: { op: "undo", id: h.id } })}>Undo</Button></li>
            ))}
          </ul>
        </Card>
      )}
      {sure && (
        <div className="modal-back" onClick={() => setSure(null)}>
          <div className="modal" role="dialog" aria-modal="true" aria-label={sure.go} onClick={(e) => e.stopPropagation()} onKeyDown={(e) => { if (e.key === "Escape") setSure(null); }}>
            <h3 className="card-title">{sure.go}?</h3>
            <p className="card-desc">{sure.text}</p>
            <div className="modal-actions"><Button onClick={() => setSure(null)}>Cancel</Button><button className="btn primary" autoFocus onClick={() => void run(sure.change)}>{sure.go}</button></div>
          </div>
        </div>
      )}
    </div>
  );
}

function BrightnessLimit({ device }: { device: DeviceInfo }) {
  const [s, setS] = useState<Settings | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [asked, setAsked] = useState(false);
  if (!asked) { setAsked(true); api.settings().then(setS).catch(() => {}); }
  const id = device.definition ?? device.adapter ?? "";
  const v = s?.connection_brightness?.[id]?.[device.connection] ?? 100;
  return (
    <Card title="Lighting on this connection">
      <Field label={`Brightness limit, ${CONNECTION_LABEL[device.connection]}`} hint={error ?? "Dims the lighting while this connection is in use, for example to save the battery. Colours and calibration stay the same."}>
        <Slider value={v} min={5} max={100} step={5} format={(x) => (x === 100 ? "No limit" : `${x} %`)}
          onChange={(x) => api.setConnectionBrightness(id, device.connection, x).then((n) => { setS(n); setError(null); }).catch((e) => setError(String(e?.message ?? e)))} />
      </Field>
    </Card>
  );
}
