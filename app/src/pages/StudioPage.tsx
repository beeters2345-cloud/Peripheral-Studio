// CHROMA STUDIO: layered lighting rendered by Peripheral Studio and streamed to the keyboard.
// Layout after Razer Chroma Studio: EFFECT LAYERS and ADD EFFECT on the left, the keyboard canvas
// with its tools in the centre, the selected effect's properties on the right. Every edit shows
// on the keyboard at once; the profile saves itself.
import { Collapse, useReorder } from "../components/Motion";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Select } from "../components/Controls";
import { Popover } from "../components/Popover";
import {
  Brush, Bucket, ChevronDown, Cursor, Duplicate, EffectIcon, Eraser, Eye, EyeOff, Folder, FolderPlus, Grip, Hand, KeyboardIcon, Minus,
  More, Pause, Play, Plus, Redo, Reset, Target, Trash, Undo,
} from "../components/Icons";
import { DeviceCanvas, deviceNoun, drawingAspect, isMouse } from "../devices/DeviceCanvas";
import { allSlots, applySelection, groupSlots, KEY_GROUPS, type SelectMode } from "../devices/KeyboardCanvas";
import { api, defaultEffect, effectTypesFor, effectLabel, newId, newLayer, type Effect, type EffectType, type Group, type Hex, type Layer, type Scene } from "../lighting/api";
import { EffectEditor } from "../lighting/EffectEditor";
import { resetEffect, scriptEffect } from "../community/ScriptEditor";
import { useCommunityEffects } from "../community/state";
import { useLighting, usePreviewFrames } from "../lighting/state";
import { MessageLine, SyncBar } from "./LightingPage";

type Tool = "select" | "brush" | "fill" | "erase" | "pan";
type Sel = { kind: "layer" | "group"; id: string } | null;

const TOOLS: { id: Tool; label: string; icon: ReactNode }[] = [
  { id: "select", label: "Select keys (drag a rectangle; Shift adds, Ctrl toggles)", icon: <Cursor size={18} /> },
  { id: "brush", label: "Brush: add keys to the layer (paints on Paint layers)", icon: <Brush size={18} /> },
  { id: "fill", label: "Fill: the layer covers every key", icon: <Bucket size={18} /> },
  { id: "erase", label: "Eraser: remove keys from the layer", icon: <Eraser size={18} /> },
  { id: "pan", label: "Move the view", icon: <Hand size={18} /> },
];

export function StudioPage() {
  const L = useLighting();
  const layout = L.device.layout!;
  const scene = L.scene;
  const mono = L.model?.kind === "monochrome";
  const mouse = isMouse(L.device);
  const EFFECT_TYPES = effectTypesFor(L.model);
  // Key groups on any keyboard drawing that has those keys; a mouse has zones instead.
  const keyGroups = mouse ? [] : KEY_GROUPS.filter((g) => groupSlots(layout, g.keys).length >= 2);
  // Drawing width / height, so the canvas fits the view's height as well as its width.
  const aspect = drawingAspect(L.device);
  const live = L.source === "studio";
  const frame = usePreviewFrames(L.device.id, live ? null : scene);
  const [sel, setSel] = useState<Sel>(() => (scene.layers.length ? { kind: "layer", id: scene.layers[scene.layers.length - 1].id } : null));
  const [tool, setTool] = useState<Tool>("select");
  const [brush, setBrush] = useState<Hex>("#ffffff");
  const [keyInput, setKeyInput] = useState(false);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [menu, setMenu] = useState<{ id: string; kind: "layer" | "group"; x: number; y: number } | null>(null);
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });

  const idx = sel?.kind === "layer" ? scene.layers.findIndex((l) => l.id === sel.id) : -1;
  const layer = idx >= 0 ? scene.layers[idx] : undefined;

  useEffect(() => {
    if (sel === null && scene.layers.length) setSel({ kind: "layer", id: scene.layers[scene.layers.length - 1].id });
    if (sel?.kind === "layer" && !scene.layers.some((l) => l.id === sel.id)) setSel(scene.layers.length ? { kind: "layer", id: scene.layers[scene.layers.length - 1].id } : null);
    if (sel?.kind === "group" && !scene.groups.some((g) => g.id === sel.id)) setSel(null);
  }, [sel, scene]);

  // Editing a scene makes it the profile's lighting (Advanced Effects), so the keyboard shows it.
  const edit = useCallback((s: Scene, commit = true) => {
    L.setScene(s, commit);
    if (L.source !== "studio") {
      L.setSource("studio");
      L.setMessage({ tone: "info", text: "This profile now uses Advanced Effects: the keyboard shows your Chroma Studio layers." });
    }
  }, [L]);
  const setLayers = (layers: Layer[], commit = true) => edit({ ...scene, layers }, commit);
  const setGroups = (groups: Group[], commit = true) => edit({ ...scene, groups }, commit);
  const patchLayer = (id: string, patch: Partial<Layer>, commit = true) => setLayers(scene.layers.map((l) => (l.id === id ? { ...l, ...patch } : l)), commit);

  // ---- layer operations ----
  const communityEffects = useCommunityEffects();
  const addEffect = (type: EffectType, effect?: Effect, name?: string) => {
    const l = { ...newLayer(type, name), ...(effect ? { effect } : {}), group: layer?.group ?? null };
    // New effects go above the selected layer (or on top), as in Chroma Studio.
    const at = idx >= 0 ? idx + 1 : scene.layers.length;
    setLayers([...scene.layers.slice(0, at), l, ...scene.layers.slice(at)]);
    setSel({ kind: "layer", id: l.id });
  };
  const duplicate = (id = sel?.id) => {
    const i = scene.layers.findIndex((l) => l.id === id);
    if (i < 0) return;
    const src = scene.layers[i];
    const l = { ...structuredClone(src), id: newId(), name: `${src.name} copy` };
    setLayers([...scene.layers.slice(0, i + 1), l, ...scene.layers.slice(i + 1)]);
    setSel({ kind: "layer", id: l.id });
  };
  const removeLayer = (id: string) => setLayers(scene.layers.filter((l) => l.id !== id));
  const addGroup = () => {
    const g: Group = { id: newId(), name: `Group ${scene.groups.length + 1}`, visible: true, collapsed: false };
    const layers = layer ? scene.layers.map((l) => (l.id === layer.id ? { ...l, group: g.id } : l)) : scene.layers;
    edit({ ...scene, groups: [...scene.groups, g], layers });
    setSel({ kind: "group", id: g.id });
    setRenaming(g.id);
  };
  const ungroup = (gid: string) => edit({ ...scene, groups: scene.groups.filter((g) => g.id !== gid), layers: scene.layers.map((l) => (l.group === gid ? { ...l, group: null } : l)) });
  const deleteGroup = (gid: string) => edit({ ...scene, groups: scene.groups.filter((g) => g.id !== gid), layers: scene.layers.filter((l) => l.group !== gid) });
  const deleteSelected = () => {
    if (sel?.kind === "layer") removeLayer(sel.id);
    else if (sel?.kind === "group") deleteGroup(sel.id);
  };
  const rename = (id: string, name: string) => {
    if (scene.groups.some((g) => g.id === id)) setGroups(scene.groups.map((g) => (g.id === id ? { ...g, name } : g)));
    else patchLayer(id, { name });
  };
  const changeEffect = (id: string, type: EffectType) => {
    const l = scene.layers.find((x) => x.id === id);
    if (!l) return;
    patchLayer(id, { effect: defaultEffect(type), name: l.name === effectLabel(l.effect.type) ? effectLabel(type) : l.name });
  };

  /** Drag and drop: `dragId` goes directly above `targetId` (a layer) or to the top of a group. */
  const drop = (dragId: string, target: { layer?: string; group?: string; bottom?: boolean }) => {
    const moving = scene.layers.find((l) => l.id === dragId);
    if (!moving || dragId === target.layer) return;
    const rest = scene.layers.filter((l) => l.id !== dragId);
    let at: number;
    let group: string | null;
    if (target.layer) {
      const t = rest.findIndex((l) => l.id === target.layer);
      at = t + 1;
      group = rest[t]?.group ?? null;
    } else if (target.group) {
      const members = rest.map((l, i) => [l, i] as const).filter(([l]) => l.group === target.group);
      at = members.length ? members[members.length - 1][1] + 1 : rest.length;
      group = target.group;
    } else {
      at = 0;
      group = null;
    }
    setLayers([...rest.slice(0, at), { ...moving, group }, ...rest.slice(at)]);
  };

  // ---- keys covered by the selected layer ----
  const coverage = useMemo(() => (layer ? new Set(layer.mask ?? allSlots(layout)) : new Set<number>()), [layer, layout]);
  const setMask = (slots: Set<number>, commit = true) => {
    if (!layer) return;
    const all = allSlots(layout);
    const mask = slots.size === all.length && all.every((s) => slots.has(s)) ? null : [...slots].sort((a, b) => a - b);
    patchLayer(layer.id, { mask }, commit);
  };
  const paintKeys = (slots: number[], color: Hex | null, commit = true) => {
    if (!layer || layer.effect.type !== "paint") return;
    const colors = { ...layer.effect.colors };
    for (const s of slots) {
      if (color) colors[String(s)] = color;
      else delete colors[String(s)];
    }
    patchLayer(layer.id, { effect: { type: "paint", colors } }, commit);
  };
  const isPaint = layer?.effect.type === "paint";

  // Brush strokes merge into one undo step: collect keys and apply them as one continuous edit.
  const stroke = useRef<Set<number> | null>(null);
  const onStroke = (slot: number) => {
    if (!layer) return;
    if (isPaint) return paintKeys([slot], tool === "erase" ? null : brush, false);
    const cur = stroke.current ?? new Set(coverage);
    if (tool === "erase") cur.delete(slot); else cur.add(slot);
    stroke.current = cur;
    setMask(new Set(cur), false);
  };
  const onSelect = (slots: number[], how: SelectMode) => {
    if (!layer || (how === "replace" && !slots.length)) return;
    if (isPaint) return paintKeys(slots, brush);
    setMask(applySelection(layer.mask ? coverage : new Set(), slots, how));
  };
  const fill = () => (isPaint ? paintKeys(allSlots(layout), brush) : layer && patchLayer(layer.id, { mask: null }));
  const clearKeys = () => (isPaint ? layer && patchLayer(layer.id, { effect: { type: "paint", colors: {} } }) : setMask(new Set()));

  // ---- keyboard shortcuts ----
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement).closest("input, textarea, [role=combobox], [role=dialog]")) return;
      const key = e.key.toLowerCase();
      if (e.ctrlKey || e.metaKey) {
        if (key === "z" && !e.shiftKey) { e.preventDefault(); L.undo(); }
        else if (key === "y" || (key === "z" && e.shiftKey)) { e.preventDefault(); L.redo(); }
        else if (key === "d" && sel?.kind === "layer") { e.preventDefault(); duplicate(); }
        else if (key === "e" && sel) { e.preventDefault(); setRenaming(sel.id); }
      } else if (key === "delete" && sel) { e.preventDefault(); deleteSelected(); }
      else if (key === "v") setTool("select");
      else if (key === "b") setTool("brush");
      else if (key === "g") setTool("fill");
      else if (key === "e") setTool("erase");
      else if (key === "h") setTool("pan");
      else if (key === " ") { e.preventDefault(); L.setPaused(!L.paused); }
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  });

  // ---- canvas view: zoom and pan ----
  const view = useRef<HTMLDivElement>(null);
  const [panning, setPanning] = useState(false);
  const noun = deviceNoun(L.device);
  const clampZoom = (z: number) => Math.min(3, Math.max(0.5, Math.round(z * 100) / 100));
  const onWheel = (e: React.WheelEvent) => setZoom((z) => clampZoom(z * (e.deltaY < 0 ? 1.1 : 1 / 1.1)));
  const onViewDown = (e: React.PointerEvent) => {
    if (!(tool === "pan" || e.button === 1)) return;
    e.preventDefault();
    const start = { x: e.clientX - pan.x, y: e.clientY - pan.y };
    setPanning(true);
    const move = (ev: PointerEvent) => setPan({ x: ev.clientX - start.x, y: ev.clientY - start.y });
    const up = () => { setPanning(false); window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const canvasMode = keyInput ? "press" : tool === "select" ? "select" : tool === "brush" || tool === "erase" ? "brush" : "none";

  return (
    <div className="cs">
      {/* ---------------- left: layers ---------------- */}
      <aside className="cs-left">
        <div className="cs-head">
          <span>Effect layers</span>
          <button className="iconbtn" title="Add group" aria-label="Add group" onClick={addGroup}><FolderPlus size={17} /></button>
        </div>
        <LayerTree
          scene={scene}
          sel={sel}
          renaming={renaming}
          onSelect={setSel}
          onRename={(id, name) => { rename(id, name); setRenaming(null); }}
          onCancelRename={() => setRenaming(null)}
          onStartRename={setRenaming}
          onToggleLayer={(id) => { const l = scene.layers.find((x) => x.id === id)!; patchLayer(id, { visible: !l.visible }); }}
          onToggleGroup={(id, key) => setGroups(scene.groups.map((g) => (g.id === id ? { ...g, [key]: !g[key] } : g)))}
          onMenu={(m) => setMenu(m)}
          onDrop={drop}
        />
        <div className="cs-footer">
          <button className="iconbtn" title="Group (put the selected layer in a new group)" onClick={addGroup}><Folder size={17} /></button>
          <button className="iconbtn" title="Duplicate (Ctrl+D)" disabled={sel?.kind !== "layer"} onClick={() => duplicate()}><Duplicate size={17} /></button>
          <button className="iconbtn" title="Delete (Del)" disabled={!sel} onClick={deleteSelected}><Trash size={17} /></button>
        </div>
        <div className="cs-head"><span>Add effect</span></div>
        <div className="cs-add">
          {EFFECT_TYPES.map((t) => (
            <button key={t.type} className="cs-addbtn" onClick={() => addEffect(t.type)} title={`Add ${t.label}`}>
              <EffectIcon type={t.type} size={26} />
              <span>{t.label}</span>
            </button>
          ))}
        </div>
        {communityEffects.length > 0 && (
          <>
            <div className="cs-head"><span>Community effects</span></div>
            <div className="cs-add">
              {communityEffects.map((e) => (
                <button key={`${e.package}/${e.path}`} className="cs-addbtn" onClick={() => addEffect("script", scriptEffect(e), e.name)} title={`Add ${e.name} (${e.package})`}>
                  <EffectIcon type="script" size={26} />
                  <span>{e.name}</span>
                </button>
              ))}
            </div>
          </>
        )}
      </aside>

      {/* ---------------- centre: canvas ---------------- */}
      <section className="cs-center">
        <div className="cs-toolbar">
          <Select value="" width={180} options={[{ value: "", label: "Quick selections" }, ...keyGroups.map((g) => ({ value: g.id, label: g.label })), { value: "all", label: mouse ? "All zones" : "All keys" }]}
            onChange={(id) => {
              if (!id || !layer) return;
              const slots = id === "all" ? allSlots(layout) : groupSlots(layout, KEY_GROUPS.find((g) => g.id === id)!.keys);
              if (isPaint) paintKeys(slots, brush); else setMask(new Set(slots));
            }} />
          <div className="cs-tools">
            {TOOLS.map((t) => (
              <button key={t.id} className={`cs-tool${tool === t.id && !keyInput ? " on" : ""}`} title={t.label} aria-label={t.label}
                onClick={() => { setKeyInput(false); if (t.id === "fill") fill(); else setTool(t.id); }}>{t.icon}</button>
            ))}
            <span className="cs-sep" />
            <button className="cs-tool" title={isPaint ? "Clear painted keys" : "Clear keys (the layer covers no keys)"} disabled={!layer} onClick={clearKeys}><Trash size={18} /></button>
          </div>
          <div className="cs-tools">
            <button className="cs-tool" title="Undo (Ctrl+Z)" disabled={!L.canUndo} onClick={L.undo}><Undo size={18} /></button>
            <button className="cs-tool" title="Redo (Ctrl+Y)" disabled={!L.canRedo} onClick={L.redo}><Redo size={18} /></button>
          </div>
        </div>

        {!live && (
          <div className="cs-banner">
            <span>The {noun} is showing a Quick Effect. Your first change here switches this profile to Advanced Effects.</span>
            <button className="btn" onClick={() => L.setSource("studio")}>Show on {noun} now</button>
          </div>
        )}
        <MessageLine />

        <div className={`cs-view ${tool === "pan" ? "pan" : ""}`} ref={view} onWheel={onWheel} onPointerDown={onViewDown}>
          <div className="cs-stage" style={{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`, transitionDuration: panning ? "0s" : undefined, ["--aspect" as string]: String(aspect) }}>
            <DeviceCanvas
              device={L.device}
              plate={L.settings?.naga_side_plate ?? "twelve"}
              colors={frame?.colors}
              width="100%"
              tint={0.45}
              mode={tool === "pan" && !keyInput ? "none" : canvasMode}
              outlined={layer?.mask && !keyInput ? coverage : undefined}
              onSelect={onSelect}
              onStroke={onStroke}
              onStrokeEnd={() => { stroke.current = null; }}
              onPress={(slot) => L.backend && api.previewKey(L.device.id, slot).catch(() => {})}
            />
          </div>
        </div>

        <div className="cs-bottom">
          <div className="cs-bottom-left"><SyncBar /></div>
          <div className="cs-tools">
            <button className="cs-tool" title={L.paused ? "Play (Space)" : "Pause (Space)"} onClick={() => L.setPaused(!L.paused)}>{L.paused ? <Play size={16} /> : <Pause size={16} />}</button>
            <button className={`cs-tool${keyInput ? " on" : ""}`} title="Keyboard input: click keys to trigger Reactive and Ripple layers (keys pressed on the F75 always trigger them)"
              onClick={() => setKeyInput(!keyInput)}><KeyboardIcon size={18} /></button>
            <span className="cs-sep" />
            <button className="cs-tool" title="Zoom out" onClick={() => setZoom((z) => clampZoom(z / 1.2))}><Minus size={16} /></button>
            <button className="cs-tool" title="Zoom in" onClick={() => setZoom((z) => clampZoom(z * 1.2))}><Plus size={16} /></button>
            <span className="cs-zoom">{Math.round(zoom * 100)}%</span>
            <button className="cs-tool" title="Recentre" onClick={() => { setZoom(1); setPan({ x: 0, y: 0 }); }}><Target size={16} /></button>
          </div>
        </div>
      </section>

      {/* ---------------- right: properties ---------------- */}
      <aside className="cs-right">
        {layer ? (
          <>
            <div className="cs-effecthead">
              <EffectIcon type={layer.effect.type} size={20} />
              <input className="cs-name" value={layer.name} maxLength={40} aria-label="Layer name" onChange={(e) => patchLayer(layer.id, { name: e.target.value }, false)} />
              <button className="iconbtn" title="Reset effect settings" onClick={() => patchLayer(layer.id, { effect: resetEffect(layer.effect, communityEffects, defaultEffect), opacity: 1, blend: "normal" })}><Reset size={16} /></button>
            </div>
            <div className="cs-type">
              <span className={`badge ${live ? "usable" : ""}`}>Software effect</span>
              <span className="muted small">{effectLabel(layer.effect.type)}</span>
            </div>
            <div className="cs-scroll">
              <EffectEditor layer={layer} mono={mono} devices={[L.device]} onChange={(p, c) => patchLayer(layer.id, p, c)} brush={brush} onBrush={setBrush}
                keyHint={mono ? "Plays when you press any key on the laptop keyboard (or click it with Keyboard input on)." : mouse ? "Plays where you click a zone with Keyboard input on." : undefined} />
              <section className="cs-section">
                <h4>Scene</h4>
                <div className="cs-prop">
                  <span className="cs-prop-label">Master brightness</span>
                  <input type="range" className="cs-range" min={0} max={100} value={Math.round(scene.brightness * 100)} style={{ ["--pct" as string]: `${scene.brightness * 100}%` }}
                    onChange={(e) => edit({ ...scene, brightness: Number(e.target.value) / 100 }, false)} />
                </div>
              </section>
            </div>
          </>
        ) : (
          <div className="cs-empty">
            <p>{sel?.kind === "group" ? "A group: hide it to hide all of its layers." : "Add an effect from the left to start."}</p>
          </div>
        )}
        <div className="cs-autosave">{L.pendingSave ? "Saving…" : "Changes apply and save automatically"}</div>
      </aside>

      {menu && (
        <RowMenu
          menu={menu}
          scene={scene}
          effects={EFFECT_TYPES}
          onClose={() => setMenu(null)}
          onRename={() => setRenaming(menu.id)}
          onDuplicate={() => duplicate(menu.id)}
          onDelete={() => (menu.kind === "layer" ? removeLayer(menu.id) : deleteGroup(menu.id))}
          onUngroup={() => ungroup(menu.id)}
          onChangeEffect={(t) => changeEffect(menu.id, t)}
          onLeaveGroup={() => patchLayer(menu.id, { group: null })}
        />
      )}
    </div>
  );
}

// ---------------------------------------------------------------------------------------------

function LayerTree({ scene, sel, renaming, onSelect, onRename, onCancelRename, onStartRename, onToggleLayer, onToggleGroup, onMenu, onDrop }: {
  scene: Scene;
  sel: Sel;
  renaming: string | null;
  onSelect: (s: Sel) => void;
  onRename: (id: string, name: string) => void;
  onCancelRename: () => void;
  onStartRename: (id: string) => void;
  onToggleLayer: (id: string) => void;
  onToggleGroup: (id: string, key: "visible" | "collapsed") => void;
  onMenu: (m: { id: string; kind: "layer" | "group"; x: number; y: number }) => void;
  onDrop: (dragId: string, target: { layer?: string; group?: string; bottom?: boolean }) => void;
}) {
  const [over, setOver] = useState<string | null>(null);
  const [dragging, setDragging] = useState<string | null>(null);
  // Top first; a group appears where its topmost layer is, followed by its layers.
  const rows: ({ kind: "group"; g: Group } | { kind: "layer"; l: Layer; inGroup: boolean })[] = [];
  const shown = new Set<string>();
  for (const l of [...scene.layers].reverse()) {
    const g = l.group ? scene.groups.find((x) => x.id === l.group) : undefined;
    if (!g) { rows.push({ kind: "layer", l, inGroup: false }); continue; }
    if (shown.has(g.id)) continue;
    shown.add(g.id);
    rows.push({ kind: "group", g });
    if (!g.collapsed) for (const m of [...scene.layers].reverse().filter((x) => x.group === g.id)) rows.push({ kind: "layer", l: m, inGroup: true });
  }
  for (const g of scene.groups.filter((x) => !shown.has(x.id))) rows.push({ kind: "group", g });

  const tree = useReorder<HTMLDivElement>(rows.map((r) => (r.kind === "group" ? r.g.id : r.l.id)).join());

  const dragProps = (target: { layer?: string; group?: string; bottom?: boolean }, key: string) => ({
    onDragOver: (e: React.DragEvent) => { if (e.dataTransfer.types.includes("text/x-layer")) { e.preventDefault(); setOver(key); } },
    onDragLeave: () => setOver((o) => (o === key ? null : o)),
    onDrop: (e: React.DragEvent) => { e.preventDefault(); setOver(null); onDrop(e.dataTransfer.getData("text/x-layer"), target); },
  });

  const name = (id: string, value: string) =>
    renaming === id ? (
      <input className="cs-rename" autoFocus defaultValue={value} maxLength={40} onClick={(e) => e.stopPropagation()}
        onBlur={(e) => onRename(id, e.target.value.trim() || value)}
        onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); if (e.key === "Escape") onCancelRename(); }} />
    ) : <span className="cs-rowname">{value}</span>;

  return (
    <div className="cs-layers" ref={tree} role="tree" aria-label="Effect layers, top first">
      {rows.map((r) => r.kind === "group" ? (
        <div key={r.g.id} data-row={r.g.id} role="treeitem" aria-expanded={!r.g.collapsed} aria-selected={sel?.id === r.g.id}
          className={`cs-row group${r.g.collapsed ? " collapsed" : ""}${sel?.id === r.g.id ? " on" : ""}${r.g.visible ? "" : " hidden"}${over === r.g.id ? " over" : ""}`}
          onClick={() => onSelect({ kind: "group", id: r.g.id })} onDoubleClick={() => onStartRename(r.g.id)}
          {...dragProps({ group: r.g.id }, r.g.id)}>
          <button className="cs-caret" aria-label={r.g.collapsed ? "Expand" : "Collapse"} onClick={(e) => { e.stopPropagation(); onToggleGroup(r.g.id, "collapsed"); }}>
            <ChevronDown size={12} />
          </button>
          <Folder size={16} />
          {name(r.g.id, r.g.name)}
          <button className="cs-eye" aria-label={r.g.visible ? "Hide group" : "Show group"} onClick={(e) => { e.stopPropagation(); onToggleGroup(r.g.id, "visible"); }}>
            {r.g.visible ? <Eye size={15} /> : <EyeOff size={15} />}
          </button>
          <button className="cs-more" aria-label="Group menu" onClick={(e) => { e.stopPropagation(); onMenu({ id: r.g.id, kind: "group", x: e.clientX, y: e.clientY }); }}><More size={15} /></button>
        </div>
      ) : (
        <div key={r.l.id} data-row={r.l.id} role="treeitem" aria-selected={sel?.id === r.l.id} draggable
          onDragStart={(e) => { e.dataTransfer.setData("text/x-layer", r.l.id); e.dataTransfer.effectAllowed = "move"; setDragging(r.l.id); }}
          onDragEnd={() => { setDragging(null); setOver(null); }}
          className={`cs-row${r.inGroup ? " child" : ""}${sel?.id === r.l.id ? " on" : ""}${r.l.visible ? "" : " hidden"}${over === r.l.id && dragging !== r.l.id ? " over" : ""}${dragging === r.l.id ? " dragging" : ""}`}
          onClick={() => onSelect({ kind: "layer", id: r.l.id })} onDoubleClick={() => onStartRename(r.l.id)}
          {...dragProps({ layer: r.l.id }, r.l.id)}>
          <Grip size={14} className="cs-grip" />
          <EffectIcon type={r.l.effect.type} size={17} />
          {name(r.l.id, r.l.name)}
          {r.l.mask && <span className="cs-keys">{r.l.mask.length}</span>}
          <button className="cs-eye" aria-label={r.l.visible ? "Hide layer" : "Show layer"} onClick={(e) => { e.stopPropagation(); onToggleLayer(r.l.id); }}>
            {r.l.visible ? <Eye size={15} /> : <EyeOff size={15} />}
          </button>
          <button className="cs-more" aria-label="Layer menu" onClick={(e) => { e.stopPropagation(); onMenu({ id: r.l.id, kind: "layer", x: e.clientX, y: e.clientY }); }}><More size={15} /></button>
        </div>
      ))}
      <div className={`cs-dropend${over === "__end" ? " over" : ""}`} {...dragProps({ bottom: true }, "__end")}>
        {!scene.layers.length ? "No effects yet. Add one below." : ""}
      </div>
    </div>
  );
}

function RowMenu({ menu, scene, effects: EFFECT_TYPES, onClose, onRename, onDuplicate, onDelete, onUngroup, onChangeEffect, onLeaveGroup }: {
  menu: { id: string; kind: "layer" | "group"; x: number; y: number };
  scene: Scene;
  effects: ReturnType<typeof effectTypesFor>;
  onClose: () => void;
  onRename: () => void;
  onDuplicate: () => void;
  onDelete: () => void;
  onUngroup: () => void;
  onChangeEffect: (t: EffectType) => void;
  onLeaveGroup: () => void;
}) {
  const [sub, setSub] = useState(false);
  const layer = scene.layers.find((l) => l.id === menu.id);
  const item = (label: string, run: () => void, hint?: string) => (
    <button className="menu-item" onClick={() => { run(); onClose(); }}>{label}{hint && <span className="menu-meta">{hint}</span>}</button>
  );
  return (
    <Popover anchor={{ x: menu.x, y: menu.y }} onClose={onClose} className="menu cs-menu" role="menu" width={230}>
      {item("Rename", onRename, "Ctrl+E")}
      {menu.kind === "layer" ? (
        <>
          <button className="menu-item" onClick={() => setSub(!sub)}>Change effect<span className="menu-meta">›</span></button>
          <Collapse open={sub}>
            <div className="cs-submenu">
              {EFFECT_TYPES.map((t) => (
                <button key={t.type} className={`menu-item${layer?.effect.type === t.type ? " on" : ""}`} onClick={() => { onChangeEffect(t.type); onClose(); }}>
                  <span className="row"><EffectIcon type={t.type} size={15} />{t.label}</span>
                </button>
              ))}
            </div>
          </Collapse>
          {item("Duplicate", onDuplicate, "Ctrl+D")}
          {layer?.group && item("Remove from group", onLeaveGroup)}
          <div className="menu-sep" />
          {item("Delete", onDelete, "Del")}
        </>
      ) : (
        <>
          {item("Ungroup", onUngroup)}
          <div className="menu-sep" />
          {item("Delete group and its layers", onDelete)}
        </>
      )}
    </Popover>
  );
}
