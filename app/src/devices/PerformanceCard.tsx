// PERFORMANCE page for database-driven Razer mice: sensitivity (DPI), polling rate and battery,
// read from the mouse. Changes are sent only when the owner presses Apply; nothing is sent while
// a slider moves. Every operation shows what it is doing and for how long, never a made-up figure.
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Card, Notice } from "../components/Blocks";
import { Button, Check, Field, Select, Slider } from "../components/Controls";
import { Progress, useElapsed } from "../components/Activity";
import type { DeviceInfo } from "../types";

export interface Performance {
  dpi: [number, number] | null;
  max_dpi: number;
  polling: number | null;
  rates: number[];
  battery: number | null;
  charging: boolean | null;
  errors: string[];
}

const fmt = (ms: number) => {
  const s = Math.floor(ms / 1000);
  return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
};

function Busy({ label, since }: { label: string; since: number }) {
  const ms = useElapsed(since, true);
  return (
    <div className="stack" style={{ gap: 6 }}>
      <Progress label={label} />
      <span className="muted">{label} · Elapsed time {fmt(ms)}</span>
    </div>
  );
}

export function PerformanceCard({ device }: { device: DeviceInfo }) {
  const [perf, setPerf] = useState<Performance | null>(null);
  const [busy, setBusy] = useState<{ label: string; since: number } | null>({ label: "Reading sensitivity and polling rate from the mouse", since: performance.now() });
  const [error, setError] = useState<string | null>(null);
  const [x, setX] = useState(800);
  const [y, setY] = useState(800);
  const [linked, setLinked] = useState(true);
  const [rate, setRate] = useState<number | null>(null);

  const run = async (label: string, cmd: string, args: Record<string, unknown>) => {
    setBusy({ label, since: performance.now() });
    setError(null);
    try {
      const p = await invoke<Performance>(cmd, { device: device.id, ...args });
      setPerf(p);
      if (p.dpi) {
        setX(p.dpi[0]);
        setY(p.dpi[1]);
        setLinked(p.dpi[0] === p.dpi[1]);
      }
      setRate(p.polling);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  };

  useEffect(() => {
    void run("Reading sensitivity and polling rate from the mouse", "device_performance", {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [device.id]);

  const dpiChanged = !!perf?.dpi && (perf.dpi[0] !== x || perf.dpi[1] !== (linked ? x : y));
  const max = perf?.max_dpi ?? 0;

  return (
    <>
      {error && <Notice tone="warn"><span>{error}</span></Notice>}
      <Card title="Sensitivity" help="DPI is stored in the mouse, as Razer Synapse does. Peripheral Studio sends it only when you press Apply.">
        {busy ? <Busy label={busy.label} since={busy.since} /> : !perf ? (
          <span className="muted">Not read yet.</span>
        ) : perf.dpi && max > 0 ? (
          <>
            <Field label={linked ? "DPI" : "DPI (X)"}>
              <Slider value={x} min={100} max={max} step={50} onChange={(v) => { setX(v); if (linked) setY(v); }} format={(v) => `${v}`} />
            </Field>
            {!linked && (
              <Field label="DPI (Y)">
                <Slider value={y} min={100} max={max} step={50} onChange={setY} format={(v) => `${v}`} />
              </Field>
            )}
            <Check checked={!linked} onChange={(v) => { setLinked(!v); if (!v) setY(x); }} label="Separate X and Y sensitivity" />
            <div className="row" style={{ gap: 8, marginTop: 8 }}>
              <Button primary disabled={!dpiChanged} onClick={() => run(`Setting ${x}${linked ? "" : ` × ${y}`} DPI`, "device_dpi_set", { x, y: linked ? x : y })}>Apply</Button>
              <span className="muted">Current: {perf.dpi[0]}{perf.dpi[0] !== perf.dpi[1] ? ` × ${perf.dpi[1]}` : ""} DPI</span>
            </div>
          </>
        ) : (
          <span className="muted">This mouse's sensitivity is not controlled by Peripheral Studio.</span>
        )}
      </Card>
      <Card title="Polling rate" help="How often the mouse reports to the computer. Higher rates use more CPU time.">
        {busy ? null : perf && perf.rates.length ? (
          <div className="row" style={{ gap: 8 }}>
            <Select value={rate ?? perf.rates[perf.rates.length - 1]} width={160}
              options={perf.rates.map((r) => ({ value: r, label: `${r} Hz` }))} onChange={(v) => setRate(v)} />
            <Button primary disabled={rate == null || rate === perf.polling} onClick={() => run(`Setting the polling rate to ${rate} Hz`, "device_polling_set", { hz: rate })}>Apply</Button>
            {perf.polling != null && <span className="muted">Current: {perf.polling} Hz</span>}
          </div>
        ) : (
          <span className="muted">{perf ? "Not controlled on this mouse." : ""}</span>
        )}
      </Card>
      {perf && perf.battery != null && (
        <Card title="Battery">
          <dl className="kv">
            <dt>Level</dt><dd>{perf.battery} %</dd>
            <dt>Charging</dt><dd>{perf.charging ? "Yes" : "No"}</dd>
          </dl>
        </Card>
      )}
      {perf && perf.errors.length > 0 && <Notice tone="warn"><span>Could not read: {perf.errors.join("; ")}</span></Notice>}
      {!busy && <div><Button onClick={() => run("Reading sensitivity and polling rate from the mouse", "device_performance", {})}>Read again</Button></div>}
    </>
  );
}

interface DbEntry { id: string; vendor: string; model: string; status: string }

/** Several products share these USB ids: the owner says which one it is. */
export function ModelChooser({ device }: { device: DeviceInfo }) {
  const [db, setDb] = useState<DbEntry[]>([]);
  const [saving, setSaving] = useState<{ since: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => { invoke<DbEntry[]>("device_database").then(setDb).catch(() => setDb([])); }, []);
  const ids = [device.definition, ...(device.alternatives ?? [])].filter((x): x is string => !!x);
  if (ids.length < 2) return null;
  const label = (id: string) => {
    const d = db.find((x) => x.id === id);
    return d ? `${d.vendor} ${d.model}` : id;
  };
  const choose = async (id: string) => {
    setSaving({ since: performance.now() });
    setError(null);
    try {
      await invoke("device_model_set", { vid: device.vid, pid: device.pid, definition: id });
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(null);
    }
  };
  return (
    <Card title="Which model is this?" help="Several products use the same USB ids over this connection, and the device cannot be asked safely. Pick yours: the drawing and controls follow your choice.">
      <div className="row" style={{ gap: 8 }}>
        <Select value={device.definition ?? ids[0]} width={240} options={ids.map((id) => ({ value: id, label: label(id) }))} onChange={(v) => void choose(v)} disabled={!!saving} />
        {saving && <Busy label="Saving your choice and checking the device again" since={saving.since} />}
      </div>
      {error && <Notice tone="warn"><span>{error}</span></Notice>}
    </Card>
  );
}

/** A second connection of the same model is there, and nothing over USB tells whether it is this
 *  device's own receiver or another unit: only the owner knows. */
export function TwinChooser({ device }: { device: DeviceInfo }) {
  const [saving, setSaving] = useState<{ since: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const twin = device.twin;
  const model = device.definition ?? device.adapter;
  if (!twin || !model) return null;
  const via = twin.connection === "bluetooth" ? "Bluetooth" : "its wireless receiver";
  const choose = async (on: boolean) => {
    setSaving({ since: performance.now() });
    setError(null);
    try {
      await invoke("device_separate_set", { definition: model, on });
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(null);
    }
  };
  return (
    <Card title="Do you own one or two of these?" help="Two units of one model look the same over USB. Peripheral Studio lists one device per model and connection unless you say you have two.">
      <p className="muted">{twin.separate
        ? "You said you have two: the cable and the wireless connection are listed as separate devices."
        : `This model is also connected through ${via}. It is shown as one device, because a receiver usually stays plugged in while the cable is used.`}</p>
      <div className="row" style={{ gap: 8 }}>
        <button className="btn" onClick={() => void choose(!twin.separate)} disabled={!!saving}>{twin.separate ? "I have only one" : "I have two"}</button>
        {saving && <Busy label="Saving your choice and checking the devices again" since={saving.since} />}
      </div>
      {error && <Notice tone="warn"><span>{error}</span></Notice>}
    </Card>
  );
}

const ARRANGEMENT: Record<string, string> = { ANSI: "ANSI (US)", ISO: "ISO (European)", ABNT2: "ABNT2 (Brazilian)", JIS: "JIS (Japanese)" };

/** Regional versions of a keyboard cannot be told apart over USB, so the owner picks theirs. */
export function ArrangementChooser({ device }: { device: DeviceInfo }) {
  const [saving, setSaving] = useState<{ since: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const model = device.definition ?? device.adapter;
  const options = device.layout?.variants ?? [];
  if (!model || options.length < 2) return null;
  const choose = async (v: string) => {
    setSaving({ since: performance.now() });
    setError(null);
    try {
      await invoke("device_arrangement_set", { definition: model, variant: v === options[0] ? null : v });
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(null);
    }
  };
  return (
    <Card title="Keyboard layout" help="The keyboard does not report its regional version. Your choice changes the drawing and adds the lights of the extra keys. Those are estimated until an owner confirms them.">
      <div className="row" style={{ gap: 8 }}>
        <Select value={device.layout?.variant || options[0]} width={240} options={options.map((v) => ({ value: v, label: ARRANGEMENT[v] ?? v }))} onChange={(v) => void choose(v)} disabled={!!saving} />
        {saving && <Busy label="Saving your choice and drawing the keyboard again" since={saving.since} />}
      </div>
      {error && <Notice tone="warn"><span>{error}</span></Notice>}
    </Card>
  );
}
