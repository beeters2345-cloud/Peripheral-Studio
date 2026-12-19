import { Card, Notice, Section } from "../components/Blocks";
import { Cable, Lock, Wireless } from "../components/Icons";
import { DeviceArt } from "../devices/Illustrations";
import { CONNECTION_LABEL, hex4, identityLabel, type DeviceInfo } from "../types";

export type HomeTab = "dashboard" | "devices" | "desk" | "shortcuts";
export const HOME_TABS: { id: HomeTab; label: string }[] = [
  { id: "dashboard", label: "Dashboard" },
  { id: "devices", label: "Devices" },
  { id: "desk", label: "Chroma Studio" },
  { id: "shortcuts", label: "Global Shortcuts" },
];

function ConnIcon({ d }: { d: DeviceInfo }) {
  return d.connection === "wired" ? <Cable size={15} /> : <Wireless size={15} />;
}

function Tile({ d, onOpen }: { d: DeviceInfo; onOpen: () => void }) {
  const writable = d.identity.state === "confirmed";
  return (
    <button className="tile" onClick={onOpen}>
      <span className="corner">
        {d.battery !== null && <span>{d.battery}%</span>}
        {!writable && <span className="tooltip" data-tip={d.identity.detail}><Lock size={15} /></span>}
        <span className="tooltip" data-tip={CONNECTION_LABEL[d.connection]}><ConnIcon d={d} /></span>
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

export function GlobalShortcuts() {
  return (
    <div className="stack">
      <Notice>
        <span><strong>Not yet implemented.</strong> System-wide shortcuts (switch profiles, toggle lighting) need the background service and arrive with profiles in a later stage.</span>
      </Notice>
    </div>
  );
}
