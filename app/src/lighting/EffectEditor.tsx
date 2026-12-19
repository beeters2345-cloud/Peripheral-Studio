// Chroma Studio's right panel for one layer: COLOR, PROPERTIES, PLAYBACK, LAYER. Only the
// properties the selected effect has are shown.
import type { ReactNode } from "react";
import { ColorPicker, GradientEditor } from "../components/ColorPicker";
import { BubbleSlider, PillSwitch, Select } from "../components/Controls";
import type { AmbientParams, BlendMode, Direction, Effect, Hex, KeyframeParams, Layer, Rotation } from "./api";
import { AmbientEditor } from "./AmbientEditor";
import type { DeviceInfo } from "../types";
import { KeyframeEditor } from "./KeyframeEditor";
import { ScriptSettings } from "../community/ScriptEditor";

const DIRECTIONS: { id: Direction; label: string; title: string }[] = [
  { id: "right", label: "→", title: "Left to right" },
  { id: "left", label: "←", title: "Right to left" },
  { id: "down", label: "↓", title: "Top to bottom" },
  { id: "up", label: "↑", title: "Bottom to top" },
  { id: "out", label: "⤢", title: "Centre outwards" },
  { id: "in", label: "⤡", title: "Edges inwards" },
];

const BLENDS: { value: BlendMode; label: string }[] = [
  { value: "normal", label: "Normal" },
  { value: "add", label: "Add" },
  { value: "screen", label: "Screen" },
  { value: "lighten", label: "Lighten" },
  { value: "multiply", label: "Multiply" },
];

const pct = (v: number) => `${Math.round(v * 100)}`;

export function PanelSection({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="cs-section">
      <h4>{title}</h4>
      {children}
    </section>
  );
}

function Prop({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="cs-prop">
      <span className="cs-prop-label">{label}</span>
      {children}
    </div>
  );
}

export function EffectEditor({ layer, onChange, brush, onBrush, mono = false, embedded = false, keyHint, devices, desk }: {
  layer: Layer;
  /** The devices the layer lights (Ambient Awareness screen mapping). */
  devices?: DeviceInfo[];
  /** A desk scene layer. */
  desk?: boolean;
  /** Single-zone white keyboard: no colour controls; Ambient uses white-area detection. */
  mono?: boolean;
  /** On a Lighting page card: no Layer section. */
  embedded?: boolean;
  /** Where key presses come from, for the Playback note. */
  keyHint?: string;
  onChange: (patch: Partial<Layer>, commit?: boolean) => void;
  /** Paint layers: the brush colour used on the keyboard. */
  brush: Hex;
  onBrush: (c: Hex) => void;
}) {
  const effect = layer.effect;
  const set = (k: string, v: unknown, commit = true) => onChange({ effect: { ...effect, [k]: v } as Effect }, commit);
  const speed = "speed" in effect && (
    <Prop label="Speed">
      <BubbleSlider value={Math.round(effect.speed * 100)} min={0} max={100} onChange={(v) => set("speed", v / 100, false)} minLabel="Slow" maxLabel="Fast" />
    </Prop>
  );
  const direction = "direction" in effect && (
    <Prop label="Direction">
      <PillSwitch items={DIRECTIONS} value={effect.direction} onChange={(v) => set("direction", v)} />
    </Prop>
  );

  let color: ReactNode = null;
  if (mono || effect.type === "keyframes" || effect.type === "script") {
    color = null;
  } else if ("colors" in effect && Array.isArray(effect.colors)) {
    color = (
      <GradientEditor colors={effect.colors as Hex[]} onChange={(c, commit) => set("colors", c, commit)}
        allowEmpty={effect.type === "wave" || effect.type === "wheel"} min={1} max={8} />
    );
  } else if ("color" in effect) {
    color = <ColorPicker value={effect.color} onChange={(c) => set("color", c, false)} />;
  } else if (effect.type === "paint") {
    color = (
      <>
        <p className="muted small">Brush colour for the keyboard. {Object.keys(effect.colors).length} keys painted.</p>
        <ColorPicker value={brush} onChange={onBrush} />
      </>
    );
  } else if (effect.type === "spectrum" || effect.type === "fire") {
    color = <p className="muted small">{effect.type === "fire" ? "Fire uses its own flame colours." : "Cycles through every colour."}</p>;
  }

  let props: ReactNode = null;
  switch (effect.type) {
    case "breathing": case "spectrum": props = speed; break;
    case "wave":
      props = <>{speed}{direction}<Prop label="Band width"><BubbleSlider value={Math.round(effect.width * 100)} min={20} max={300} onChange={(v) => set("width", v / 100, false)} format={(v) => `${v}%`} /></Prop></>;
      break;
    case "gradient": props = direction; break;
    case "reactive":
      props = <Prop label="Duration"><BubbleSlider value={Math.round(effect.duration * 10)} min={1} max={30} onChange={(v) => set("duration", v / 10, false)} format={(v) => `${(v / 10).toFixed(1)}s`} /></Prop>;
      break;
    case "ripple":
      props = <>{speed}<Prop label="Ring width"><BubbleSlider value={Math.round(effect.width * 100)} min={3} max={40} onChange={(v) => set("width", v / 100, false)} format={(v) => `${v}%`} /></Prop></>;
      break;
    case "starlight":
      props = <>{speed}<Prop label="Density"><BubbleSlider value={Math.round(effect.density * 100)} min={5} max={100} onChange={(v) => set("density", v / 100, false)} format={(v) => `${v}%`} /></Prop></>;
      break;
    case "fire":
      props = <>{speed}<Prop label="Intensity"><BubbleSlider value={Math.round(effect.intensity * 100)} min={20} max={150} onChange={(v) => set("intensity", v / 100, false)} format={(v) => `${v}%`} /></Prop></>;
      break;
    case "wheel":
      props = <>{speed}<Prop label="Direction"><PillSwitch<Rotation> items={[{ id: "clockwise", label: "↻", title: "Clockwise" }, { id: "counterclockwise", label: "↺", title: "Anticlockwise" }]} value={effect.rotation} onChange={(v) => set("rotation", v)} /></Prop></>;
      break;
    case "rain":
      props = <>{speed}<Prop label="Density"><BubbleSlider value={Math.round(effect.density * 100)} min={5} max={100} onChange={(v) => set("density", v / 100, false)} format={(v) => `${v}%`} /></Prop></>;
      break;
    case "snake":
      props = <>{speed}<Prop label="Length"><BubbleSlider value={Math.round(effect.length * 100)} min={5} max={80} onChange={(v) => set("length", v / 100, false)} format={(v) => `${v}%`} /></Prop></>;
      break;
    case "audio": {
      const pct = (k: "sensitivity" | "floor" | "min" | "max", lo: number, hi: number, scale = 100) => (
        <BubbleSlider value={Math.round(effect[k] * scale)} min={lo} max={hi} onChange={(v) => set(k, v / scale, false)} format={(v) => `${v}%`} />
      );
      props = (
        <>
          <Prop label="Sensitivity">{pct("sensitivity", 25, 400)}</Prop>
          <Prop label="Noise floor">{pct("floor", 0, 50)}</Prop>
          <Prop label="Minimum brightness">{pct("min", 0, 100)}</Prop>
          <Prop label="Maximum brightness">{pct("max", 0, 100)}</Prop>
          <p className="muted small">Brightness follows how loud the computer's sound output is{mono ? ", rounded to the backlight's levels" : effect.colors.length > 1 ? ", and the colour moves from the first to the last colour as it gets louder" : ""}. Below the noise floor the lighting is off.</p>
        </>
      );
      break;
    }
    case "script":
      props = <ScriptSettings effect={effect} Prop={Prop} onChange={(e, commit) => onChange({ effect: e }, commit)} />;
      break;
    case "static": case "paint": case "ambient": case "keyframes": break;
  }

  const scriptReads = (w: string[]) => effect.type === "script" && effect.source.split(/[^A-Za-z0-9_]+/).some((x) => w.includes(x));
  const keyTriggered = effect.type === "reactive" || effect.type === "ripple" || (effect.type === "keyframes" && effect.trigger === "key_press") || scriptReads(["press", "hit_x", "hit_y", "hit_age"]);
  const ambient = effect.type === "ambient";
  const audio = effect.type === "audio" || scriptReads(["level"]);
  return (
    <>
      {color && <PanelSection title="Color">{color}</PanelSection>}
      {props && <PanelSection title="Properties">{props}</PanelSection>}
      {effect.type === "ambient" && (
        <AmbientEditor mono={mono} devices={devices} desk={desk} params={effect} onChange={(patch: Partial<AmbientParams>, commit = true) => onChange({ effect: { ...effect, ...patch } }, commit)} />
      )}
      {effect.type === "keyframes" && (
        <KeyframeEditor mono={mono} params={effect} onChange={(patch: Partial<KeyframeParams>, commit = true) => onChange({ effect: { ...effect, ...patch } }, commit)} />
      )}
      {effect.type !== "keyframes" && <PanelSection title="Playback">
        <Prop label="Start">
          <Select value={keyTriggered ? "key" : "always"} width={220} onChange={() => {}} disabled
            options={[keyTriggered ? { value: "key", label: "On key press" } : { value: "always", label: "Always" }]} />
        </Prop>
        <p className="muted small">{keyTriggered ? (keyHint ?? "Plays where you press a key on the F75 (or click with Keyboard input on).") : ambient ? "Follows the screen while this layer is visible. Screen sampling stops when no Ambient Awareness layer is visible." : audio ? "Listens to the computer's sound output while this layer is visible. Only a loudness value is computed, on this computer; no sound is recorded. Listening stops when no Audio Meter layer is visible." : "Plays continuously while this layer is visible."}</p>
      </PanelSection>}
      {!embedded && <PanelSection title="Layer">
        <Prop label="Opacity">
          <BubbleSlider value={Math.round(layer.opacity * 100)} min={0} max={100} onChange={(v) => onChange({ opacity: v / 100 }, false)} format={(v) => `${v}%`} />
        </Prop>
        <Prop label="Blend">
          <Select value={layer.blend} options={BLENDS} onChange={(b) => onChange({ blend: b })} width={220} />
        </Prop>
        <Prop label="Keys">
          <span className="muted small">{layer.mask ? `${layer.mask.length} keys. Use the select, brush and eraser tools to change them.` : "All keys. Use the select or brush tools to limit this layer to some keys."}</span>
        </Prop>
      </PanelSection>}
    </>
  );
}

export { pct };
