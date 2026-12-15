// LIGHTING page in the Synapse 4 layout: the keyboard on top, then BRIGHTNESS, COLOR CALIBRATION
// and SWITCH OFF LIGHTING on the left and EFFECTS (Quick Effects | Advanced Effects) on the right. Every change
// shows on the keyboard at once; there is no Save button.
import { useMemo, useRef, useState } from "react";
import { Card } from "../components/Blocks";
import { ColorDropdown } from "../components/ColorPicker";
import { BubbleSlider, Check, PillSwitch, Select, Toggle } from "../components/Controls";
import { allSlots, applySelection, groupSlots, KEY_GROUPS, KeyboardCanvas, type SelectMode } from "../devices/KeyboardCanvas";
import { effectLabel, isStaticScene, type HardwareLighting, type Hex } from "../lighting/api";
import { CapsCard } from "../lighting/CapsCard";
import { CalibrationCard } from "../lighting/CalibrationCard";
import { defaultHardware, useLighting, usePreviewFrames } from "../lighting/state";
import { SoftLightingPage } from "./SoftLightingPage";

type EffectHw = Extract<HardwareLighting, { mode: "effect" }>;

const SPEED_LABEL = ["Slowest", "Slow", "Medium", "Fast", "Fastest"];
const PER_KEY = 21;
const OFF = 0;

/** Sync state under the keyboard: what the keyboard is doing right now, and the sync switch. */
/** `toggle` = false: status only (the calibration wizard), without the Sync with keyboard switch. */
export function SyncBar({ toggle = true }: { toggle?: boolean }) {
  const L = useLighting();
  const st = L.status;
  let tone: "ok" | "warn" | "idle" | "busy" = "idle";
  let text: string;
  if (!L.backend) text = "Preview only: the Peripheral Studio core is not running.";
  else if (!L.canSend.ok) text = L.canSend.reason;
  else if (!st) text = `Waiting for the ${L.device.kind === "mouse" ? "mouse" : "keyboard"}…`;
  else {
    text = st.message;
    tone = st.state === "error" ? "warn" : st.state === "pending" ? "busy" : st.state === "preview_only" ? "idle" : "ok";
  }
  return (
    <div className="syncbar">
      <span className={`syncdot ${tone}`} aria-hidden />
      <span className="synctext" role="status">{text}</span>
      {L.pendingSave && <span className="muted small">Saving profile…</span>}
      {toggle && <Toggle checked={L.hardwareOutput} disabled={!L.backend} onChange={(on) => L.setHardwareOutput(on)}
        label={`Sync with ${L.device.kind === "mouse" ? "mouse" : "keyboard"}`} />}
    </div>
  );
}

export function MessageLine() {
  const L = useLighting();
  if (!L.message) return null;
  return (
    <div className={`statusline ${L.message.tone}`} role="status">
      <span>{L.message.text}</span>
      <button className="iconbtn" aria-label="Dismiss" onClick={() => L.setMessage(null)}>×</button>
    </div>
  );
}

export function LightingPage({ onOpenStudio }: { onOpenStudio: () => void }) {
  const L = useLighting();
  if (L.software) return <SoftLightingPage onOpenStudio={onOpenStudio} />;
  return <F75LightingPage onOpenStudio={onOpenStudio} />;
}

function F75LightingPage({ onOpenStudio }: { onOpenStudio: () => void }) {
  const L = useLighting();
  const layout = L.device.layout!;
  const frame = usePreviewFrames(L.device.id);
  const hw = L.hw;
  const studio = L.source === "studio";
  const [tool, setTool] = useState<"brush" | "erase" | "select">("brush");
  const [brush, setBrush] = useState<Hex>("#ffffff");
  const [sel, setSel] = useState<Set<number>>(new Set());
  const lastPerKey = useRef<Record<string, Hex>>(hw.mode === "per_key" ? hw.colors : {});
  if (hw.mode === "per_key") lastPerKey.current = hw.colors;
  const lastEffect = useRef<EffectHw>(hw.mode === "effect" ? hw : (defaultHardware() as EffectHw));
  if (hw.mode === "effect") lastEffect.current = hw;

  const selected = hw.mode === "effect" ? hw.effect : hw.mode === "per_key" ? PER_KEY : OFF;
  const info = hw.mode === "effect" ? L.effects.find((e) => e.id === hw.effect) : undefined;
  const editingKeys = !studio && hw.mode === "per_key";

  const chooseEffect = (id: number) => {
    if (id === PER_KEY) return L.setHw({ mode: "per_key", colors: lastPerKey.current });
    if (id === OFF) return L.setHw({ mode: "off" });
    const fx = L.effects.find((e) => e.id === id);
    const prev = lastEffect.current;
    L.setHw({ ...prev, mode: "effect", effect: id, colour: fx?.colour ? (prev.colour === 7 ? 7 : prev.colour) : 7 });
  };

  const paint = (slots: number[], color: Hex | null) => {
    if (hw.mode !== "per_key") return;
    const colors = { ...hw.colors };
    for (const s of slots) {
      if (color && color !== "#000000") colors[String(s)] = color;
      else delete colors[String(s)];
    }
    L.setHw({ mode: "per_key", colors });
  };

  const perKeyColors = useMemo(() => {
    if (hw.mode !== "per_key" || studio) return undefined;
    const a: (string | undefined)[] = [];
    for (const [k, v] of Object.entries(hw.colors)) a[Number(k)] = v;
    return a;
  }, [hw, studio]);

  // Brightness: Synapse shows 0–100; the F75 stores 0–9 per effect, Studio scenes 0–1.
  const brightness = studio ? Math.round(L.scene.brightness * 100) : hw.mode === "effect" ? Math.round((hw.brightness * 100) / 9) : 100;
  const setBrightness = (v: number) => {
    if (studio) L.setScene({ ...L.scene, brightness: v / 100 }, false);
    else if (hw.mode === "effect") L.setHw({ ...hw, brightness: Math.round((v * 9) / 100) });
  };
  const brightnessReason = hw.mode === "per_key" ? "Per-key colours are stored at full brightness. Choose darker colours to dim keys." : "Lighting is off.";

  const nativeOptions = L.effects
    .filter((e) => e.id !== OFF && e.id !== PER_KEY)
    .map((e) => ({ value: e.id, label: e.label, title: `AULA app: ${e.app_name}` }))
    .concat([{ value: PER_KEY, label: "Custom (per key)", title: "AULA app: Self-define" }, { value: OFF, label: "Off", title: "AULA app: OFF" }]);

  return (
    <div className="lighting">
      <MessageLine />
      <div className="kbstage">
        <KeyboardCanvas
          layout={layout}
          colors={perKeyColors ?? frame?.colors}
          width="100%"
          tint={0.28}
          mode={editingKeys ? (tool === "select" ? "select" : "brush") : "none"}
          outlined={editingKeys && tool === "select" ? sel : undefined}
          onStroke={(slot) => paint([slot], tool === "erase" ? null : brush)}
          onSelect={(slots: number[], how: SelectMode) => setSel((cur) => applySelection(cur, slots, how))}
        />
        {frame?.approximate && <div className="preview-note">Preview approximates this effect: the keyboard draws it itself.</div>}
      </div>
      <SyncBar />

      <div className="cardgrid">
        <div className="cardcol">
          <Card title="Brightness" help="Lighting brightness for this profile. The toggle switches the lighting off without losing the effect."
            extra={<Toggle checked={L.power.lights_on} onChange={(on) => L.setPower({ ...L.power, lights_on: on })} />}>
            <BubbleSlider value={brightness} min={0} max={100} onChange={setBrightness}
              disabled={!L.power.lights_on || (!studio && hw.mode !== "effect")} reason={!L.power.lights_on ? "Lighting is switched off." : brightnessReason} />
          </Card>

          <CalibrationCard />

          <CapsCard />

          <Card title="Switch off lighting" help="Peripheral Studio turns the lighting off and back on while it is running (also from the tray).">
            <div className="checks">
              <Check checked={L.power.switch_off.display_off} label="When display is turned off"
                onChange={(v) => L.setPower({ ...L.power, switch_off: { ...L.power.switch_off, display_off: v } })} />
              <Check checked={L.power.switch_off.idle} label="When idle for (minutes)"
                onChange={(v) => L.setPower({ ...L.power, switch_off: { ...L.power.switch_off, idle: v } })} />
            </div>
            <div className="indent">
              <BubbleSlider value={L.power.switch_off.idle_minutes} min={1} max={15} disabled={!L.power.switch_off.idle}
                onChange={(v) => L.setPower({ ...L.power, switch_off: { ...L.power.switch_off, idle_minutes: v } })} />
            </div>
          </Card>
        </div>

        <div className="cardcol">
          <Card title="Effects" help="Quick Effects run on the keyboard itself and stay after Peripheral Studio closes. Advanced Effects are your Chroma Studio layers, streamed live while Peripheral Studio runs.">
            <PillSwitch
              items={[{ id: "hardware", label: "Quick Effects" }, { id: "studio", label: "Advanced Effects" }]}
              value={L.source}
              onChange={L.setSource}
            />
            {!studio ? (
              <>
                <p className="card-desc">Quick effects are built into the keyboard. They are stored in the F75 and keep running without Peripheral Studio.</p>
                <div className="effectrow">
                  <Select value={selected} width={240} options={nativeOptions} onChange={chooseEffect} />
                  <span className="badge">On keyboard</span>
                </div>

                {hw.mode === "effect" && info && (
                  <>
                    {info.colour ? (
                      <div className="prop">
                        <span className="prop-label">Color</span>
                        <div className="row">
                          <ColorDropdown value={hw.palette[hw.colour === 7 ? 0 : hw.colour]} disabled={hw.colour === 7}
                            onChange={(c) => { const slot = hw.colour === 7 ? 0 : hw.colour; L.setHw({ ...hw, palette: hw.palette.map((x, i) => (i === slot ? c : x)) }); }} />
                          <Check checked={hw.colour === 7} label="Random Color" onChange={(v) => L.setHw({ ...hw, colour: v ? 7 : 0 })} />
                        </div>
                      </div>
                    ) : (
                      <p className="card-desc">{info.label} uses its own colours.</p>
                    )}
                    {info.colour && (
                      <div className="prop">
                        <span className="prop-label">Keyboard palette</span>
                        <div className="cp-row">
                          {hw.palette.map((c, i) => (
                            <button key={i} className={`swatch big${hw.colour === i ? " on" : ""}`} style={{ background: c }}
                              aria-label={`Palette colour ${i + 1}`} onClick={() => L.setHw({ ...hw, colour: i })} />
                          ))}
                        </div>
                        <span className="prop-hint">{hw.colour === 7 ? "Random Color cycles through these seven colours." : "Click a colour to use it; Color edits the one in use."}</span>
                      </div>
                    )}
                    {info.speed && (
                      <div className="prop">
                        <span className="prop-label">Speed</span>
                        <BubbleSlider value={hw.speed} min={0} max={4} onChange={(v) => L.setHw({ ...hw, speed: v })}
                          format={(v) => SPEED_LABEL[v]} minLabel="Slow" maxLabel="Fast" />
                      </div>
                    )}
                  </>
                )}

                {hw.mode === "per_key" && (
                  <>
                    <p className="card-desc">Paint keys on the keyboard above. The colours are stored in the F75 and stay without Peripheral Studio.</p>
                    <div className="prop">
                      <span className="prop-label">Tool</span>
                      <PillSwitch items={[{ id: "brush", label: "Brush" }, { id: "erase", label: "Eraser" }, { id: "select", label: "Select" }]} value={tool} onChange={setTool} />
                    </div>
                    <div className="prop">
                      <span className="prop-label">Color</span>
                      <div className="row">
                        <ColorDropdown value={brush} onChange={(c) => { setBrush(c); if (tool === "select" && sel.size) paint([...sel], c); }} />
                        {tool === "select" && <span className="muted small">{sel.size} keys selected</span>}
                      </div>
                    </div>
                    <div className="prop">
                      <span className="prop-label">Quick selections</span>
                      <Select value="" width={240} options={[{ value: "", label: "Choose keys…" }, ...KEY_GROUPS.map((g) => ({ value: g.id, label: g.label })), { value: "all", label: "All keys" }]}
                        onChange={(id) => {
                          if (!id) return;
                          const slots = id === "all" ? allSlots(layout) : groupSlots(layout, KEY_GROUPS.find((g) => g.id === id)!.keys);
                          if (tool === "select") setSel(new Set(slots)); else paint(slots, tool === "erase" ? null : brush);
                        }} />
                    </div>
                    <div className="row wrap">
                      <button className="btn" onClick={() => paint(allSlots(layout), brush)}>Fill all</button>
                      {tool === "select" && <button className="btn" disabled={!sel.size} onClick={() => paint([...sel], null)}>Turn off selected</button>}
                      <button className="btn" onClick={() => L.setHw({ mode: "per_key", colors: {} })}>Clear all</button>
                    </div>
                  </>
                )}
                {hw.mode === "off" && <p className="card-desc">The keyboard's lighting is off.</p>}
              </>
            ) : (
              <>
                <p className="card-desc">Advanced effects are layered effects made in Chroma Studio. Peripheral Studio renders them and streams them to the keyboard while it runs; when it closes, the keyboard returns to its Quick Effect.</p>
                <div className="effectrow">
                  <span className="scene-name">Chroma Studio effect</span>
                  <span className="badge">Software</span>
                </div>
                <div className="chips">
                  {[...L.scene.layers].reverse().map((l) => (
                    <span key={l.id} className={`chip${l.visible ? "" : " off"}`}>{l.name || effectLabel(l.effect.type)}</span>
                  ))}
                  {!L.scene.layers.length && <span className="muted small">No layers yet.</span>}
                </div>
                <div className="row wrap">
                  <button className="btn primary" onClick={onOpenStudio}>Open Chroma Studio</button>
                  {isStaticScene(L.scene) && (
                    <button className="btn" disabled={!L.canSend.ok || L.busy || !frame}
                      title={L.canSend.reason || "Writes these colours to the keyboard's per-key memory so they stay without Peripheral Studio."}
                      onClick={() => frame && L.storeInKeyboard(Object.fromEntries(frame.colors.map((c, i) => [String(i), c] as const).filter(([, c]) => c !== "#000000")))}>
                      Store in keyboard
                    </button>
                  )}
                </div>
              </>
            )}
          </Card>
        </div>
      </div>
    </div>
  );
}
