// LIGHTING page: what the F75 stores and renders by itself (firmware effects or per-key colours).
import { useMemo, useState } from "react";
import { Card, Notice } from "../components/Blocks";
import { ColorPicker } from "../components/ColorPicker";
import { Button, Field, Segmented, Select, Slider, Toggle } from "../components/Controls";
import { applySelection, allSlots, groupSlots, KEY_GROUPS, KeyboardCanvas, type SelectMode } from "../devices/KeyboardCanvas";
import type { HardwareLighting, Hex } from "../lighting/api";
import { defaultHardware, useLighting, usePreviewFrames } from "../lighting/state";

const SPEED_LABEL = ["Slowest", "Slow", "Medium", "Fast", "Fastest"];

export function StatusLine() {
  const L = useLighting();
  if (!L.message) return null;
  return (
    <div className={`statusline ${L.message.tone}`} role="status">
      <span>{L.message.text}</span>
      <button className="iconbtn" aria-label="Dismiss" onClick={() => L.setMessage(null)}>×</button>
    </div>
  );
}

export function OutputCard({ studio }: { studio?: boolean }) {
  const L = useLighting();
  const verified = L.device.capabilities.features.find((f) => f.id === (studio ? "lighting.live" : "lighting.effect"))?.support === "hardware";
  return (
    <Card title="Device output">
      <div className="row between">
        <Toggle
          checked={L.hardwareOutput}
          disabled={!L.backend}
          onChange={(on) => L.setHardwareOutput(on)}
          label={<>Send lighting to the keyboard {!verified && <span className="badge">Pending hardware test</span>}</>}
        />
        <div className="row">
          {!studio && (
            <>
              <Button onClick={L.readFromKeyboard} disabled={!L.backend || L.busy || L.device.identity.state !== "confirmed" || L.device.conflicts.length > 0}
                title="Reads the keyboard's stored lighting. Nothing is changed.">Read from keyboard</Button>
              <Button primary onClick={L.applyToKeyboard} disabled={!L.canSend.ok || L.busy || L.live}
                title={L.live ? "Turn off live Studio output first." : L.canSend.reason || "Stores these settings in the keyboard."}>Save to keyboard</Button>
            </>
          )}
          {studio && (
            <Toggle checked={L.live} disabled={!L.canSend.ok && !L.live} onChange={(on) => L.setLive(on)} label="Live output" />
          )}
        </div>
      </div>
      <p className="muted small">
        {L.hardwareOutput
          ? studio
            ? "While live output is on, Studio frames are streamed to the keyboard (at most 21 per second) and nothing is stored in it. Turning it off, or quitting, restores the keyboard's own effect."
            : "Saving backs up the keyboard's lighting tables first (once per connection), writes only the lighting bytes and reads them back to confirm."
          : "Off by default. These writes follow the official AULA app's captured protocol but have not yet been tested on your keyboard. Editing and preview work without it."}
        {!L.canSend.ok && L.hardwareOutput && <> {L.canSend.reason}</>}
      </p>
    </Card>
  );
}

export function SourceCard() {
  const L = useLighting();
  return (
    <div className="row between sourcebar">
      <span className="muted">This profile uses</span>
      <Segmented
        items={[{ id: "hardware", label: "Hardware lighting", title: "Stored in the keyboard; works without the app" }, { id: "studio", label: "Studio", title: "Layers rendered by the app while it runs" }]}
        value={L.source}
        onChange={L.setSource}
      />
    </div>
  );
}

export function LightingPage() {
  const L = useLighting();
  const layout = L.device.layout!;
  const hw = L.hw;
  const frame = usePreviewFrames(L.device.id, { kind: "hardware", lighting: hw });
  const [sel, setSel] = useState<Set<number>>(new Set());
  const [tool, setTool] = useState<"select" | "paint" | "erase">("select");
  const [brush, setBrush] = useState<Hex>("#ffffff");
  const [slot, setSlot] = useState(0);

  const mode = hw.mode;
  const toMode = (m: HardwareLighting["mode"]) => {
    if (m === mode) return;
    if (m === "off") L.setHw({ mode: "off" });
    else if (m === "per_key") L.setHw({ mode: "per_key", colors: {} });
    else L.setHw(defaultHardware());
  };

  const perKeyColors = useMemo(() => {
    if (hw.mode !== "per_key") return undefined;
    const a: (string | undefined)[] = [];
    for (const [k, v] of Object.entries(hw.colors)) a[Number(k)] = v;
    return a;
  }, [hw]);

  const paint = (slots: number[], color: Hex | null) => {
    if (hw.mode !== "per_key") return;
    const colors = { ...hw.colors };
    for (const s of slots) {
      if (color && color !== "#000000") colors[String(s)] = color;
      else delete colors[String(s)];
    }
    L.setHw({ mode: "per_key", colors });
  };

  const onSelect = (slots: number[], how: SelectMode) => {
    if (tool === "paint") paint(slots, brush);
    else if (tool === "erase") paint(slots, null);
    else setSel((cur) => applySelection(cur, slots, how));
  };

  const colors = perKeyColors ?? frame?.colors;
  const info = hw.mode === "effect" ? L.effects.find((e) => e.id === hw.effect) : undefined;
  const selectable = L.effects.filter((e) => e.id !== 0 && e.id !== 21);

  return (
    <div className="stack wide">
      <StatusLine />
      <SourceCard />
      <div className="preview">
        <KeyboardCanvas layout={layout} colors={colors} selected={hw.mode === "per_key" && tool === "select" ? sel : undefined}
          mode={hw.mode === "per_key" ? "select" : "none"} onSelect={onSelect} />
        <div className="preview-note">
          {hw.mode === "per_key" ? "Exact colours as they will be stored."
            : hw.mode === "off" ? "Lighting off."
            : !L.backend ? "Preview needs the Peripheral Studio core."
            : frame?.approximate ? "Preview is an approximation: the keyboard draws this effect itself." : "Preview"}
        </div>
      </div>

      <Card title="Lighting">
        <Field label="Mode">
          <Segmented items={[{ id: "effect", label: "Effect" }, { id: "per_key", label: "Per-key colours" }, { id: "off", label: "Off" }]} value={mode} onChange={toMode} />
        </Field>

        {hw.mode === "effect" && (
          <>
            <Field label="Effect">
              <Select value={hw.effect} width={260} options={selectable.map((e) => ({ value: e.id, label: e.label, title: `AULA app: ${e.app_name}` }))}
                onChange={(id) => {
                  const fx = L.effects.find((e) => e.id === id);
                  L.setHw({ ...hw, effect: id, colour: fx?.colour ? (hw.colour === 7 ? 7 : hw.colour) : 7 });
                }} />
            </Field>
            <Field label="Brightness">
              <Slider value={hw.brightness} min={0} max={9} onChange={(v) => L.setHw({ ...hw, brightness: v })} format={(v) => `${v} / 9`} />
            </Field>
            <Field label="Speed">
              <Slider value={hw.speed} min={0} max={4} disabled={!info?.speed} reason="This effect has no speed setting." onChange={(v) => L.setHw({ ...hw, speed: v })} format={(v) => SPEED_LABEL[v]} />
            </Field>
            <Field label="Direction" hint="The F75 firmware has no direction setting for any effect. Directional effects are available in Studio.">
              <Select value="fixed" disabled options={[{ value: "fixed", label: "Set by the keyboard" }]} onChange={() => {}} width={260} />
            </Field>
            <Field label="Colour" hint={info?.colour ? undefined : "This effect always uses its own colours."}>
              <Segmented
                items={[{ id: "single", label: "Single colour" }, { id: "colourful", label: "Colourful" }]}
                value={hw.colour === 7 || !info?.colour ? "colourful" : "single"}
                onChange={(v) => info?.colour && L.setHw({ ...hw, colour: v === "colourful" ? 7 : slot })}
              />
            </Field>
            <Field label="Palette" hint={hw.colour === 7 ? "Colourful cycles through these seven colours." : "Click a colour to use it; edit it below."}>
              <div className="cp-row">
                {hw.palette.map((c, i) => (
                  <button key={i} className={`swatch big${i === slot ? " on" : ""}${hw.colour === i ? " used" : ""}`} style={{ background: c }} aria-label={`Palette colour ${i + 1}`}
                    onClick={() => { setSlot(i); if (info?.colour && hw.colour !== 7) L.setHw({ ...hw, colour: i }); }} />
                ))}
              </div>
              <ColorPicker value={hw.palette[slot]} onChange={(c) => L.setHw({ ...hw, palette: hw.palette.map((x, i) => (i === slot ? c : x)) })} />
            </Field>
          </>
        )}

        {hw.mode === "per_key" && (
          <>
            <Field label="Tool">
              <Segmented items={[{ id: "select", label: "Select" }, { id: "paint", label: "Paint" }, { id: "erase", label: "Erase" }]} value={tool} onChange={setTool} />
            </Field>
            <Field label="Keys" hint="Click a key, drag a rectangle, Ctrl+click to add or remove, Shift+drag to add.">
              <div className="row wrap">
                {KEY_GROUPS.map((g) => (
                  <Button key={g.id} onClick={() => (tool === "select" ? setSel(new Set(groupSlots(layout, g.keys))) : paint(groupSlots(layout, g.keys), tool === "paint" ? brush : null))}>{g.label}</Button>
                ))}
                <Button onClick={() => setSel(new Set(allSlots(layout)))}>All</Button>
                <Button onClick={() => setSel(new Set())}>None</Button>
              </div>
            </Field>
            <Field label={tool === "select" ? `Colour (${sel.size} selected)` : "Brush colour"}>
              <ColorPicker value={brush} onChange={(c) => { setBrush(c); if (tool === "select") paint([...sel], c); }} />
              <div className="row">
                <Button disabled={!sel.size || tool !== "select"} onClick={() => paint([...sel], brush)}>Apply to selection</Button>
                <Button disabled={!sel.size || tool !== "select"} onClick={() => paint([...sel], null)}>Turn selection off</Button>
                <Button onClick={() => paint(allSlots(layout), brush)}>Fill all</Button>
                <Button onClick={() => L.setHw({ mode: "per_key", colors: {} })}>Clear all</Button>
              </div>
            </Field>
          </>
        )}
      </Card>

      <OutputCard />
      {L.device.connection !== "wired" && (
        <Notice tone="warn"><span>Lighting control is verified for the cable connection only. Connect the keyboard with the USB cable.</span></Notice>
      )}
    </div>
  );
}
