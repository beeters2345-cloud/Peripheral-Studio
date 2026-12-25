// Sensitivity stages, polling rate, sleep and low battery: settings the mouse keeps itself. They
// belong to the mouse, whatever it is connected through; one connection can differ on purpose.
import { useState } from "react";
import { Card, Notice } from "../components/Blocks";
import { Button, Field, PillSwitch, Select, Slider } from "../components/Controls";
import { Progress } from "../components/Activity";
import { CONNECTION_LABEL, type DeviceInfo } from "../types";
import { buttons, EVIDENCE, usePeripheral, type OnBoard, type SettingId, type Wanted } from "./api";

const NAMES: Record<SettingId, string> = { dpi_stages: "sensitivity", polling: "polling rate", sleep: "sleep timer", low_battery: "low battery level" };

export function SettingsCards({ device, page }: { device: DeviceInfo; page: "performance" | "power" }) {
  const { state: st, error } = usePeripheral(device.id, device.connection);
  const [scope, setScope] = useState<"all" | "here">("all");
  const [edit, setEdit] = useState<OnBoard>({});
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const ids = (["dpi_stages", "polling", "sleep", "low_battery"] as SettingId[]).filter((s) => st?.settings[s] && (page === "performance") === (s === "dpi_stages" || s === "polling"));
  if (error) return <Notice tone="warn"><span>{error}</span></Notice>;
  if (!st || !ids.length) return null;

  const conn = device.connection;
  const only = st.wanted.only?.[conn] ?? {};
  const { only: _, ...all } = st.wanted;
  const saved: OnBoard = scope === "here" ? { ...all, ...only } : all;
  const now = st.settings_now ?? {};
  const v = <K extends keyof OnBoard>(k: K): OnBoard[K] => edit[k] ?? saved[k] ?? now[k];
  const set = (o: OnBoard) => { setFailed(null); setEdit({ ...edit, ...o }); };
  const off = (s: SettingId) => st.settings[s] === "unsupported";
  const save = async (w: Wanted) => {
    setBusy(true);
    setFailed(null);
    try { await buttons.saveSettings(device.id, w); setEdit({}); } catch (e) { setFailed(String((e as Error)?.message ?? e)); } finally { setBusy(false); }
  };
  const apply = () => save(scope === "here" ? { ...st.wanted, only: { ...st.wanted.only, [conn]: { ...only, ...edit } } } : { ...st.wanted, ...edit });
  const dirty = Object.keys(edit).length > 0;
  const own = ids.filter((s) => (s === "dpi_stages" ? only.stages : only[s]) !== undefined);
  const stages = v("stages") ?? { active: 0, dpi: [[800, 800]] as [number, number][] };
  const waiting = st.waiting.filter((s) => ids.includes(s));

  return (
    <>
      {waiting.length > 0 && st.evidence === "experimental" && !st.experimental ? <Notice><span>These commands are not confirmed on this model. Your choice is kept; allow the model on the Customize page to send it.</span></Notice>
        : waiting.length > 0 && <Notice><span>The {waiting.map((s) => NAMES[s]).join(", ")} cannot be set over {CONNECTION_LABEL[conn]}. Your choice is kept and applied over the cable or receiver.</span></Notice>}
      {(failed ?? st.settings_error) && <Notice tone="warn"><span>{failed ?? st.settings_error}</span></Notice>}
      <Card title={page === "performance" ? "Sensitivity and polling" : "Power"} help={EVIDENCE.protocol_verified.text}>
        <Field label="Applies to" hint={scope === "here" ? `Only while connected with ${CONNECTION_LABEL[conn]}.` : "Every connection of this mouse, unless one has its own value."}>
          <PillSwitch value={scope} onChange={(s) => { setScope(s); setEdit({}); }} items={[{ id: "all", label: "All connections" }, { id: "here", label: `${CONNECTION_LABEL[conn]} only` }]} />
        </Field>
        {ids.includes("dpi_stages") && (
          <Field label="Sensitivity stages" hint="The mouse's sensitivity buttons step through these.">
            <div className="mm-stages">
              {stages.dpi.map(([x], i) => (
                <div key={i} className="mm-stage">
                  <button className={`mm-dot${i === stages.active ? " on" : ""}`} aria-pressed={i === stages.active} aria-label={`Use stage ${i + 1} now`} onClick={() => set({ stages: { ...stages, active: i } })}>{i + 1}</button>
                  <Slider value={x} min={100} max={st.max_dpi} step={50} disabled={busy} onChange={(d) => set({ stages: { ...stages, dpi: stages.dpi.map((s, n) => (n === i ? [d, d] : s)) } })} format={(d) => `${d}`} />
                </div>
              ))}
              <div className="row">
                <Button disabled={stages.dpi.length >= 5} onClick={() => set({ stages: { ...stages, dpi: [...stages.dpi, stages.dpi[stages.dpi.length - 1]] } })}>Add stage</Button>
                <Button disabled={stages.dpi.length <= 1} onClick={() => set({ stages: { active: Math.min(stages.active, stages.dpi.length - 2), dpi: stages.dpi.slice(0, -1) } })}>Remove last</Button>
              </div>
            </div>
          </Field>
        )}
        {ids.includes("polling") && (
          <Field label="Polling rate" hint="How often the mouse reports. Higher rates use more battery.">
            <Select label="Polling rate" width={160} value={v("polling") ?? 0} disabled={busy} onChange={(hz) => set({ polling: hz })}
              options={[...(v("polling") ? [] : [{ value: 0, label: "Not read" }]), ...st.rates.map((r) => ({ value: r, label: `${r} Hz` }))]} />
          </Field>
        )}
        {ids.includes("sleep") && (
          <Field label="Sleep after"><Slider value={Math.round((v("sleep") ?? 300) / 60)} min={1} max={15} disabled={busy} onChange={(m) => set({ sleep: m * 60 })} format={(m) => `${m} min`} /></Field>
        )}
        {ids.includes("low_battery") && (
          <Field label="Save power below"><Slider value={v("low_battery") ?? 15} min={5} max={25} step={5} disabled={busy} onChange={(p) => set({ low_battery: p })} format={(p) => `${p} %`} /></Field>
        )}
        <div className="row wrap">
          <Button primary disabled={!dirty || busy} onClick={() => void apply()}>{ids.every(off) ? "Save" : "Apply"}</Button>
          <Button disabled={!dirty || busy} onClick={() => setEdit({})}>Discard</Button>
          {scope === "here" && own.length > 0 && <Button disabled={busy} onClick={() => { const o = { ...st.wanted.only }; const rest = { ...only }; own.forEach((s) => delete rest[s === "dpi_stages" ? "stages" : s]); o[conn] = rest; void save({ ...st.wanted, only: o }); }}>Same as the others again</Button>}
          {!st.settings_now && !st.blocked && !busy && <Button onClick={() => { setBusy(true); buttons.read(device.id).catch((e) => setFailed(String((e as Error)?.message ?? e))).finally(() => setBusy(false)); }}>Read from the mouse</Button>}
          {busy && <Progress label="Talking to the mouse" />}
        </div>
      </Card>
    </>
  );
}
