// CHROMA STUDIO · DESK: every lighting device on one canvas, as Razer's Chroma Studio does with
// its device layout. Devices are placed on the desk (drag to move, corner to resize); shared layers
// play across all of them in desk coordinates on one clock, so a wave runs from the keyboard on to
// the mouse. A device can also take its own layers on top, or leave the shared ones. Each device
// shows what it can: per-key colour on the F75, three zones on the Naga Pro, a white level on the
// ASUS keyboard. Desks are saved; Apply makes the desk each device's Advanced Effects.
import { useReorder } from "../components/Motion";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Check, PillSwitch, Select, Toggle } from "../components/Controls";
import { EffectIcon, Eye, EyeOff, Minus, Plus, Reset, Trash } from "../components/Icons";
import { DeviceCanvas } from "../devices/DeviceCanvas";
import { api, EFFECT_TYPES, effectLabel, newLayer, type Desk, type DeskDevice, type EffectType, type Layer } from "../lighting/api";
import { EffectEditor } from "../lighting/EffectEditor";
import { resetEffect, scriptEffect } from "../community/ScriptEditor";
import { useCommunityEffects } from "../community/state";
import { defaultPower, usePreviewFrames } from "../lighting/state";
import type { DeviceInfo } from "../types";
import { capabilityNote, clampRect, deskScene, newDesk, onDesk, placeNew } from "./desk";

type Owner = "shared" | string; // "shared" or a device id

export function DeskPage({ devices, backend }: { devices: DeviceInfo[]; backend: boolean }) {
  const eligible = devices.filter(onDesk);
  const [desks, setDesks] = useState<Desk[]>([]);
  const [desk, setDeskRaw] = useState<Desk>(() => newDesk(eligible));
  const [owner, setOwner] = useState<Owner>("shared");
  const [selLayer, setSelLayer] = useState<string | null>(null);
  const [selDevice, setSelDevice] = useState<string | null>(null);
  const [scale, setScale] = useState(1);
  const [msg, setMsg] = useState<{ tone: "ok" | "warn" | "info"; text: string } | null>(null);
  const [dirty, setDirty] = useState(false);

  useEffect(() => {
    if (!backend) return;
    api.desks().then((d) => { setDesks(d); if (d.length) setDeskRaw(d[0]); }).catch(() => {});
  }, [backend]);

  // Newly connected devices join the open desk.
  useEffect(() => {
    const missing = eligible.filter((d) => !desk.devices.some((x) => x.device === d.id));
    if (missing.length) setDeskRaw((cur) => missing.reduce((acc, d) => ({ ...acc, devices: [...acc.devices, placeNew(acc, d)] }), cur));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [eligible.map((d) => d.id).join(",")]);

  const setDesk = useCallback((d: Desk) => { setDeskRaw(d); setDirty(true); }, []);
  const ownerDev = owner === "shared" ? null : desk.devices.find((x) => x.device === owner) ?? null;
  const layers = ownerDev ? ownerDev.layers : desk.layers;
  const setLayers = (ls: Layer[]) =>
    ownerDev ? setDesk({ ...desk, devices: desk.devices.map((x) => (x.device === owner ? { ...x, layers: ls } : x)) }) : setDesk({ ...desk, layers: ls });
  const layer = layers.find((l) => l.id === selLayer) ?? layers[layers.length - 1];
  const patchDevice = (id: string, p: Partial<DeskDevice>) => setDesk({ ...desk, devices: desk.devices.map((x) => (x.device === id ? { ...x, ...p } : x)) });

  const addEffect = (t: EffectType) => {
    const l = newLayer(t);
    setLayers([...layers, l]);
    setSelLayer(l.id);
  };
  const communityEffects = useCommunityEffects();
  const addCommunity = (e: (typeof communityEffects)[number]) => {
    const l = { ...newLayer("script", e.name), effect: scriptEffect(e) };
    setLayers([...layers, l]);
    setSelLayer(l.id);
  };

  const save = async () => {
    if (!backend) return;
    try {
      const s = await api.saveDesk(desk);
      setDeskRaw(s);
      setDesks(await api.desks());
      setDirty(false);
      setMsg({ tone: "ok", text: `Saved "${s.name}".` });
    } catch (e) { setMsg({ tone: "warn", text: e instanceof Error ? e.message : String(e) }); }
  };

  /** Makes this desk every placed device's Advanced Effects (its active profile's Chroma Studio scene). */
  const apply = async () => {
    if (!backend) return;
    let done = 0;
    const failed: string[] = [];
    for (const dd of desk.devices.filter((x) => x.visible)) {
      const dev = eligible.find((d) => d.id === dd.device);
      if (!dev) continue;
      try {
        const scene = deskScene(desk, dd);
        const list = await api.profiles(dd.adapter);
        const activeId = list.active ?? list.profiles[0]?.id ?? null;
        const base = list.profiles.find((p) => p.id === activeId);
        const prof = await api.saveProfile(base
          ? { ...base, lighting: { ...base.lighting, source: "studio", studio: scene } }
          : { id: "", name: "Desk", adapter: dd.adapter, modified: 0, lighting: { source: "studio", hardware: null, studio: scene, ...defaultPower() } });
        if (!base) await api.activateProfile(dd.adapter, prof.id);
        await api.set(dd.device, { kind: "scene", scene }, { lights_on: prof.lighting.lights_on, switch_off: prof.lighting.switch_off });
        done++;
      } catch (e) {
        failed.push(`${dd.name}: ${e instanceof Error ? e.message : String(e)}`);
      }
    }
    setMsg(failed.length ? { tone: "warn", text: `Applied to ${done} device(s). ${failed.join(" ")}` }
      : { tone: "ok", text: `Applied to ${done} device(s). Each device's own sync switch still decides whether it receives the lighting.` });
  };

  const layerList = useReorder<HTMLDivElement>(`${owner} ${layers.map((l) => l.id).join()}`);
  return (
    <div className="cs desk">
      {/* ---------------- left: desks and devices ---------------- */}
      <aside className="cs-left">
        <div className="cs-head"><span>Desk</span></div>
        <div className="desk-configs">
          <Select value={desk.id} width={200} label="Desk"
            options={[...(desk.id ? [] : [{ value: "", label: `${desk.name} (not saved)` }]), ...desks.map((d) => ({ value: d.id, label: d.name }))]}
            onChange={(id) => { const d = desks.find((x) => x.id === id); if (d) { setDeskRaw(d); setDirty(false); setOwner("shared"); } }} />
          <input className="desk-name" value={desk.name} maxLength={40} aria-label="Desk name" onChange={(e) => setDesk({ ...desk, name: e.target.value })} />
          <div className="row wrap">
            <button className="btn" disabled={!backend} onClick={save}>{dirty || !desk.id ? "Save" : "Saved"}</button>
            <button className="btn" onClick={() => { setDeskRaw(newDesk(eligible, "New desk")); setDirty(true); setOwner("shared"); }}>New</button>
            {desk.id && (
              <button className="iconbtn" title="Delete this desk" aria-label="Delete this desk" disabled={!backend}
                onClick={async () => { await api.deleteDesk(desk.id).catch(() => {}); const d = await api.desks().catch(() => []); setDesks(d); setDeskRaw(d[0] ?? newDesk(eligible)); }}>
                <Trash size={16} />
              </button>
            )}
          </div>
          <Toggle checked={desk.synchronised} onChange={(v) => setDesk({ ...desk, synchronised: v })} label="Synchronise devices" />
          <p className="muted small">{desk.synchronised
            ? "Shared effects run across the desk on one clock: a wave moves from one device to the next."
            : "Each device plays the effects on its own, as on its own Studio page."}</p>
        </div>

        <div className="cs-head"><span>Devices</span></div>
        <div className="desk-devices">
          {!desk.devices.length && <p className="muted small">No lighting devices connected.</p>}
          {desk.devices.map((dd) => {
            const dev = eligible.find((d) => d.id === dd.device);
            return (
              <div key={dd.device} className={`desk-dev${selDevice === dd.device ? " on" : ""}${dev ? "" : " gone"}`} onClick={() => setSelDevice(dd.device)}>
                <div className="desk-dev-row">
                  <button className="cs-eye" aria-label={dd.visible ? "Hide on desk" : "Show on desk"} onClick={(e) => { e.stopPropagation(); patchDevice(dd.device, { visible: !dd.visible }); }}>
                    {dd.visible ? <Eye size={15} /> : <EyeOff size={15} />}
                  </button>
                  <span className="desk-dev-name">{dd.name}</span>
                  {!dev && <span className="badge">Not connected</span>}
                </div>
                <Check checked={dd.shared} label="Shared effects" onChange={(v) => patchDevice(dd.device, { shared: v })} />
                {dev && <p className="muted small">{capabilityNote(dev)}</p>}
              </div>
            );
          })}
        </div>
      </aside>

      {/* ---------------- centre: the desk ---------------- */}
      <section className="cs-center">
        {msg && (
          <div className={`statusline ${msg.tone}`} role="status">
            <span>{msg.text}</span>
            <button className="iconbtn" aria-label="Dismiss" onClick={() => setMsg(null)}>×</button>
          </div>
        )}
        <div className="desk-view">
          <DeskCanvas desk={desk} devices={eligible} scale={scale} selected={selDevice} onSelect={setSelDevice}
            onMove={(id, r) => patchDevice(id, clampRect(desk, r))} />
        </div>
        <div className="cs-bottom">
          <div className="cs-bottom-left">
            <button className="btn primary" disabled={!backend || !desk.devices.length} onClick={apply}
              title="Make this desk the Advanced Effects of every device shown on it">Apply to devices</button>
            <span className="muted small">{backend ? "The desk previews live; Apply sends it to the devices whose sync is on." : "Preview only: the Peripheral Studio core is not running."}</span>
          </div>
          <div className="cs-tools">
            <button className="cs-tool" title="Smaller" onClick={() => setScale((s) => Math.max(0.5, s / 1.2))}><Minus size={16} /></button>
            <button className="cs-tool" title="Larger" onClick={() => setScale((s) => Math.min(3, s * 1.2))}><Plus size={16} /></button>
            <span className="cs-zoom">{Math.round(scale * 100)}%</span>
          </div>
        </div>
      </section>

      {/* ---------------- right: layers and properties ---------------- */}
      <aside className="cs-right">
        <div className="cs-head"><span>Effects</span></div>
        <div className="desk-owner">
          <PillSwitch items={[{ id: "shared", label: "Shared" }, ...desk.devices.map((d) => ({ id: d.device, label: short(d.name), title: `${d.name}: its own layers` }))]}
            value={owner} onChange={(o) => { setOwner(o); setSelLayer(null); }} />
        </div>
        <div className="desk-layers" ref={layerList}>
          {[...layers].reverse().map((l) => (
            <div key={l.id} data-row={l.id} className={`desk-layer${layer?.id === l.id ? " on" : ""}`} onClick={() => setSelLayer(l.id)}>
              <EffectIcon type={l.effect.type} size={16} />
              <span>{l.name || effectLabel(l.effect.type)}</span>
              <button className="cs-eye" aria-label={l.visible ? "Hide layer" : "Show layer"}
                onClick={(e) => { e.stopPropagation(); setLayers(layers.map((x) => (x.id === l.id ? { ...x, visible: !x.visible } : x))); }}>
                {l.visible ? <Eye size={14} /> : <EyeOff size={14} />}
              </button>
              <button className="cs-eye" aria-label="Delete layer" onClick={(e) => { e.stopPropagation(); setLayers(layers.filter((x) => x.id !== l.id)); }}><Trash size={14} /></button>
            </div>
          ))}
          {!layers.length && <p className="muted small">{owner === "shared" ? "No shared effects yet." : "No layers of its own: this device shows the shared effects only."}</p>}
        </div>
        <div className="desk-add">
          <Select value="" width={220} options={[{ value: "", label: "Add effect…" }, ...EFFECT_TYPES.filter((t) => t.type !== "paint").map((t) => ({ value: t.type, label: t.label })),
            ...communityEffects.map((e, i) => ({ value: `community:${i}`, label: `${e.name} (community)` }))]}
            onChange={(t) => {
              if (!t) return;
              if (t.startsWith("community:")) { const e = communityEffects[Number(t.slice(10))]; if (e) addCommunity(e); }
              else addEffect(t as EffectType);
            }} />
        </div>
        <div className="cs-scroll">
          {layer ? (
            <>
              <div className="cs-effecthead">
                <EffectIcon type={layer.effect.type} size={20} />
                <input className="cs-name" value={layer.name} maxLength={40} aria-label="Layer name"
                  onChange={(e) => setLayers(layers.map((x) => (x.id === layer.id ? { ...x, name: e.target.value } : x)))} />
                <button className="iconbtn" title="Reset effect settings" onClick={() => setLayers(layers.map((x) => (x.id === layer.id ? { ...newLayer(layer.effect.type), effect: resetEffect(layer.effect, communityEffects, (t) => newLayer(t).effect), id: x.id, name: x.name } : x)))}><Reset size={16} /></button>
              </div>
              <EffectEditor layer={layer} embedded brush="#ffffff" onBrush={() => {}} desk={!ownerDev}
                devices={ownerDev ? eligible.filter((d) => d.id === ownerDev.device) : eligible.filter((d) => desk.devices.some((x) => x.device === d.id))}
                mono={!!ownerDev && eligible.find((d) => d.id === ownerDev.device)?.lighting?.kind === "monochrome"}
                onChange={(p) => setLayers(layers.map((x) => (x.id === layer.id ? { ...x, ...p } : x)))} />
            </>
          ) : <div className="cs-empty"><p>Add an effect to light the desk.</p></div>}
          <section className="cs-section">
            <h4>Desk</h4>
            <div className="cs-prop">
              <span className="cs-prop-label">Master brightness</span>
              <input type="range" className="cs-range" min={0} max={100} value={Math.round(desk.brightness * 100)} style={{ ["--pct" as string]: `${desk.brightness * 100}%` }}
                onChange={(e) => setDesk({ ...desk, brightness: Number(e.target.value) / 100 })} />
            </div>
          </section>
        </div>
      </aside>
    </div>
  );
}

const short = (n: string) => n.replace(/^(Razer|AULA|ASUS)\s+/i, "").split(" ").slice(0, 2).join(" ");

/** The desk surface with each device drawn at its place, lit by its live preview. Sizes are
 *  real CSS sizes (no transform scaling), so the desk stays sharp at any display scaling. */
function DeskCanvas({ desk, devices, scale, selected, onSelect, onMove }: {
  desk: Desk;
  devices: DeviceInfo[];
  scale: number;
  selected: string | null;
  onSelect: (id: string) => void;
  onMove: (id: string, r: { x: number; y: number; w: number; h: number }) => void;
}) {
  const surface = useRef<HTMLDivElement>(null);
  const drag = (dd: DeskDevice, resize: boolean) => (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    onSelect(dd.device);
    const r = surface.current!.getBoundingClientRect();
    const k = desk.width / r.width; // desk units per pixel
    const start = { x: e.clientX, y: e.clientY };
    const aspect = dd.w / dd.h;
    const move = (ev: PointerEvent) => {
      const dx = (ev.clientX - start.x) * k, dy = (ev.clientY - start.y) * k;
      if (resize) { const w = dd.w + dx; onMove(dd.device, { x: dd.x, y: dd.y, w, h: w / aspect }); }
      else onMove(dd.device, { x: dd.x + dx, y: dd.y + dy, w: dd.w, h: dd.h });
    };
    const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };
  return (
    <div className="desk-surface" ref={surface} style={{ width: `min(${100 * scale}%, ${(100 * scale * desk.width) / desk.height}vh)`, aspectRatio: `${desk.width} / ${desk.height}` }}>
      {desk.devices.filter((d) => d.visible).map((dd) => {
        const dev = devices.find((d) => d.id === dd.device);
        return (
          <div key={dd.device} className={`desk-item${selected === dd.device ? " on" : ""}`} onPointerDown={drag(dd, false)}
            style={{ left: `${(dd.x / desk.width) * 100}%`, top: `${(dd.y / desk.height) * 100}%`, width: `${(dd.w / desk.width) * 100}%`, height: `${(dd.h / desk.height) * 100}%` }}>
            {dev ? <DeskDeviceView device={dev} desk={desk} dd={dd} /> : <div className="desk-missing">{dd.name}</div>}
            <span className="desk-label">{dd.name}</span>
            <span className="desk-resize" aria-label={`Resize ${dd.name}`} onPointerDown={drag(dd, true)} />
          </div>
        );
      })}
    </div>
  );
}

function DeskDeviceView({ device, desk, dd }: { device: DeviceInfo; desk: Desk; dd: DeskDevice }) {
  const scene = useMemo(() => deskScene(desk, dd), [desk, dd]);
  const frame = usePreviewFrames(device.id, scene);
  return <DeviceCanvas device={device} colors={frame?.colors} width="100%" tint={0.4} labels={false} />;
}
