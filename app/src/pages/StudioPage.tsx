// STUDIO page: Chroma-style layered lighting rendered by Peripheral Studio and, when live output is
// on, streamed to the keyboard. Layers are listed top first; the bottom layer is drawn first.
import { useEffect, useState } from "react";
import { Card } from "../components/Blocks";
import { ColorPicker } from "../components/ColorPicker";
import { Button, Field, Segmented, Select, Slider, Toggle } from "../components/Controls";
import { applySelection, allSlots, groupSlots, KEY_GROUPS, KeyboardCanvas, type SelectMode } from "../devices/KeyboardCanvas";
import { api, defaultEffect, EFFECT_TYPES, newId, newLayer, type BlendMode, type EffectType, type Hex, type Layer } from "../lighting/api";
import { EffectEditor } from "../lighting/EffectEditor";
import { useLighting, usePreviewFrames } from "../lighting/state";
import { OutputCard, SourceCard, StatusLine } from "./LightingPage";

const BLENDS: { value: BlendMode; label: string }[] = [
  { value: "normal", label: "Normal" },
  { value: "add", label: "Add" },
  { value: "screen", label: "Screen" },
  { value: "lighten", label: "Lighten" },
  { value: "multiply", label: "Multiply" },
];

export function StudioPage() {
  const L = useLighting();
  const layout = L.device.layout!;
  const scene = L.scene;
  const frame = usePreviewFrames(L.device.id, { kind: "studio", scene });
  const [selId, setSelId] = useState<string | null>(scene.layers[scene.layers.length - 1]?.id ?? null);
  const [tool, setTool] = useState<"select" | "paint" | "erase" | "test">("select");
  const [sel, setSel] = useState<Set<number>>(new Set());
  const [brush, setBrush] = useState<Hex>("#ffffff");
  const [addType, setAddType] = useState<EffectType>("static");

  const idx = scene.layers.findIndex((l) => l.id === selId);
  const layer = idx >= 0 ? scene.layers[idx] : undefined;

  useEffect(() => {
    if (!layer && scene.layers.length) setSelId(scene.layers[scene.layers.length - 1].id);
  }, [layer, scene.layers]);

  // Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) while this page is shown, unless typing in a field.
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || (e.target as HTMLElement).closest("input, textarea, select")) return;
      const key = e.key.toLowerCase();
      if (key === "z" && !e.shiftKey) { e.preventDefault(); L.undo(); }
      else if (key === "y" || (key === "z" && e.shiftKey)) { e.preventDefault(); L.redo(); }
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [L]);

  const setLayers = (layers: Layer[], commit = true) => L.setScene({ ...scene, layers }, commit);
  const updateLayer = (patch: Partial<Layer>, commit = true) => {
    if (idx < 0) return;
    setLayers(scene.layers.map((l, i) => (i === idx ? { ...l, ...patch } : l)), commit);
  };

  const add = () => {
    const l = newLayer(addType);
    // New layers go above the selected one (or on top).
    const at = idx >= 0 ? idx + 1 : scene.layers.length;
    setLayers([...scene.layers.slice(0, at), l, ...scene.layers.slice(at)]);
    setSelId(l.id);
  };
  const duplicate = () => {
    if (!layer) return;
    const l = { ...structuredClone(layer), id: newId(), name: `${layer.name} copy` };
    setLayers([...scene.layers.slice(0, idx + 1), l, ...scene.layers.slice(idx + 1)]);
    setSelId(l.id);
  };
  const remove = () => {
    if (!layer) return;
    setLayers(scene.layers.filter((l) => l.id !== layer.id));
    setSelId(scene.layers[idx - 1]?.id ?? scene.layers[idx + 1]?.id ?? null);
  };
  const move = (d: 1 | -1) => {
    const j = idx + d;
    if (idx < 0 || j < 0 || j >= scene.layers.length) return;
    const n = [...scene.layers];
    [n[idx], n[j]] = [n[j], n[idx]];
    setLayers(n);
  };

  const paint = (slots: number[], color: Hex | null) => {
    if (!layer || layer.effect.type !== "paint") return;
    const colors = { ...layer.effect.colors };
    for (const s of slots) {
      if (color) colors[String(s)] = color;
      else delete colors[String(s)];
    }
    updateLayer({ effect: { type: "paint", colors } });
  };

  const onSelect = (slots: number[], how: SelectMode) => {
    if (tool === "paint") paint(slots, brush);
    else if (tool === "erase") paint(slots, null);
    else setSel((cur) => applySelection(cur, slots, how));
  };

  const isPaint = layer?.effect.type === "paint";
  const usesKeys = layer && EFFECT_TYPES.find((t) => t.type === layer.effect.type)?.keys;

  return (
    <div className="stack wide">
      <StatusLine />
      <SourceCard />
      <div className="preview">
        <KeyboardCanvas
          layout={layout}
          colors={frame?.colors}
          selected={tool === "select" ? sel : undefined}
          mode={tool === "test" ? "press" : "select"}
          onSelect={onSelect}
          onPress={(slot) => L.backend && api.previewKey(L.device.id, slot).catch(() => {})}
        />
        <div className="preview-note">
          {!L.backend ? "Preview needs the Peripheral Studio core." : frame?.live ? "Live: the keyboard shows this preview." : "Preview"}
          {usesKeys && " · Reactive layers respond to keys pressed on the F75 and to the Test keys tool."}
        </div>
      </div>

      <div className="studio">
        <Card title="Layers">
          <div className="layers" role="listbox" aria-label="Layers, top first">
            {[...scene.layers].reverse().map((l) => (
              <div key={l.id} role="option" aria-selected={l.id === selId} className={`layer${l.id === selId ? " on" : ""}${l.visible ? "" : " hidden"}`} onClick={() => setSelId(l.id)}>
                <input type="checkbox" checked={l.visible} title={l.visible ? "Hide layer" : "Show layer"} aria-label="Visible"
                  onClick={(e) => e.stopPropagation()} onChange={(e) => setLayers(scene.layers.map((x) => (x.id === l.id ? { ...x, visible: e.target.checked } : x)))} />
                <span className="ellipsis">{l.name}</span>
                <span className="menu-meta">{l.mask ? `${l.mask.length} keys` : ""}</span>
              </div>
            ))}
            {!scene.layers.length && <div className="muted small">No layers. Add one below.</div>}
          </div>
          <div className="row wrap">
            <Select value={addType} options={EFFECT_TYPES.map((t) => ({ value: t.type, label: t.label }))} onChange={setAddType} width={150} />
            <Button primary onClick={add}>Add</Button>
          </div>
          <div className="row wrap">
            <Button onClick={() => move(1)} disabled={idx < 0 || idx === scene.layers.length - 1} title="Move up">Up</Button>
            <Button onClick={() => move(-1)} disabled={idx <= 0} title="Move down">Down</Button>
            <Button onClick={duplicate} disabled={!layer}>Duplicate</Button>
            <Button onClick={remove} disabled={!layer}>Delete</Button>
          </div>
          <div className="row wrap">
            <Button onClick={L.undo} disabled={!L.canUndo} title="Ctrl+Z">Undo</Button>
            <Button onClick={L.redo} disabled={!L.canRedo} title="Ctrl+Y">Redo</Button>
          </div>
          <Field label="Master brightness">
            <Slider value={scene.brightness} min={0} max={1} step={0.01} format={(v) => `${Math.round(v * 100)} %`} onChange={(v) => L.setScene({ ...scene, brightness: v }, false)} />
          </Field>
        </Card>

        <div>
          {layer ? (
            <Card title="Layer">
              <Field label="Name">
                <input className="text" value={layer.name} maxLength={40} onChange={(e) => updateLayer({ name: e.target.value }, false)} />
              </Field>
              <Field label="Effect">
                <Select value={layer.effect.type} width={220} options={EFFECT_TYPES.map((t) => ({ value: t.type, label: t.label }))}
                  onChange={(t) => updateLayer({ effect: defaultEffect(t), name: layer.name === EFFECT_TYPES.find((x) => x.type === layer.effect.type)?.label ? EFFECT_TYPES.find((x) => x.type === t)!.label : layer.name })} />
              </Field>
              <EffectEditor effect={layer.effect} onChange={(e, commit) => updateLayer({ effect: e }, commit)} />
              <Field label="Opacity">
                <Slider value={layer.opacity} min={0} max={1} step={0.01} format={(v) => `${Math.round(v * 100)} %`} onChange={(v) => updateLayer({ opacity: v }, false)} />
              </Field>
              <Field label="Blend">
                <Select value={layer.blend} options={BLENDS} onChange={(b) => updateLayer({ blend: b })} width={220} />
              </Field>
              <Field label="Applies to" hint={layer.mask ? `${layer.mask.length} keys` : "Every key"}>
                <div className="row wrap">
                  <Button onClick={() => updateLayer({ mask: null })} disabled={!layer.mask}>All keys</Button>
                  <Button onClick={() => updateLayer({ mask: [...sel].sort((a, b) => a - b) })} disabled={!sel.size} title="Select keys with the Select tool first">
                    Selected keys ({sel.size})
                  </Button>
                  <Button onClick={() => setSel(new Set(layer.mask ?? []))} disabled={!layer.mask}>Show mask</Button>
                </div>
              </Field>
            </Card>
          ) : (
            <Card title="Layer"><p className="muted">Select or add a layer.</p></Card>
          )}

          <Card title="Keyboard tools">
            <Field label="Tool">
              <Segmented
                items={[
                  { id: "select", label: "Select" },
                  { id: "paint", label: "Paint", title: isPaint ? undefined : "Select a Paint layer to paint keys" },
                  { id: "erase", label: "Erase", title: isPaint ? undefined : "Select a Paint layer to erase keys" },
                  { id: "test", label: "Test keys", title: "Click keys to trigger reactive layers in the preview" },
                ]}
                value={tool}
                onChange={setTool}
              />
            </Field>
            {(tool === "paint" || tool === "erase") && !isPaint && <p className="muted small">Paint and Erase work on Paint layers. Add a “Paint (per key)” layer or select one.</p>}
            <Field label="Quick select">
              <div className="row wrap">
                {KEY_GROUPS.map((g) => <Button key={g.id} onClick={() => (tool === "paint" || tool === "erase" ? paint(groupSlots(layout, g.keys), tool === "paint" ? brush : null) : setSel(new Set(groupSlots(layout, g.keys))))}>{g.label}</Button>)}
                <Button onClick={() => setSel(new Set(allSlots(layout)))}>All</Button>
                <Button onClick={() => setSel(new Set())}>None</Button>
              </div>
            </Field>
            {isPaint && (
              <Field label="Brush colour">
                <ColorPicker value={brush} onChange={setBrush} />
                <div className="row">
                  <Button disabled={!sel.size} onClick={() => paint([...sel], brush)}>Paint selection</Button>
                  <Button disabled={!sel.size} onClick={() => paint([...sel], null)}>Erase selection</Button>
                </div>
              </Field>
            )}
          </Card>
        </div>
      </div>

      <OutputCard studio />
      <Card title="About Studio lighting">
        <p className="muted small">
          Studio effects, directions, layers and blending are rendered by Peripheral Studio, so they run only while the app is open (also when closed to the tray).
          The keyboard's own memory is not changed by Studio, except that live output switches it to per-key mode and back.
        </p>
        <Toggle checked={L.source === "studio"} onChange={(on) => L.setSource(on ? "studio" : "hardware")} label="Use Studio for this profile" />
      </Card>
    </div>
  );
}
