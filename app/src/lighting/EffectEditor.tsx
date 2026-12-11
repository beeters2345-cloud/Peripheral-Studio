// Parameter editor for one software (Studio) effect.
import { ColorList, ColorPicker } from "../components/ColorPicker";
import { Field, Select, Slider } from "../components/Controls";
import type { Direction, Effect, Rotation } from "./api";

const DIRECTIONS: { value: Direction; label: string }[] = [
  { value: "right", label: "Left to right" },
  { value: "left", label: "Right to left" },
  { value: "down", label: "Top to bottom" },
  { value: "up", label: "Bottom to top" },
  { value: "out", label: "Centre outwards" },
  { value: "in", label: "Edges inwards" },
];

const pct = (v: number) => `${Math.round(v * 100)} %`;

export function EffectEditor({ effect, onChange }: { effect: Effect; onChange: (e: Effect, commit?: boolean) => void }) {
  // Sliders send continuous edits; the history merges them into one undo step.
  const set = <K extends string>(k: K, v: unknown, commit = true) => onChange({ ...effect, [k]: v } as Effect, commit);
  const e = effect as Record<string, unknown> & Effect;
  const speed = "speed" in effect && (
    <Field label="Speed"><Slider value={effect.speed} min={0} max={1} step={0.01} format={pct} onChange={(v) => set("speed", v, false)} /></Field>
  );
  const direction = "direction" in effect && (
    <Field label="Direction"><Select value={effect.direction} options={DIRECTIONS} onChange={(v) => set("direction", v)} width={220} /></Field>
  );
  const colors = "colors" in effect && Array.isArray(e.colors) && (
    <Field label="Colours">
      <ColorList
        colors={e.colors as string[]}
        onChange={(c) => set("colors", c)}
        allowEmpty={effect.type === "wave" || effect.type === "wheel"}
        min={1}
        max={8}
      />
    </Field>
  );
  const color = "color" in effect && (
    <Field label="Colour"><ColorPicker value={effect.color} onChange={(c) => set("color", c)} /></Field>
  );

  switch (effect.type) {
    case "static":
      return <>{color}</>;
    case "spectrum":
      return <>{speed}</>;
    case "breathing":
      return <>{speed}{colors}</>;
    case "wave":
      return (
        <>
          {speed}{direction}
          <Field label="Band width"><Slider value={effect.width} min={0.2} max={3} step={0.05} format={(v) => `${v.toFixed(2)}×`} onChange={(v) => set("width", v, false)} /></Field>
          {colors}
        </>
      );
    case "gradient":
      return <>{direction}{colors}</>;
    case "reactive":
      return (
        <>
          <Field label="Fade time"><Slider value={effect.duration} min={0.1} max={3} step={0.05} format={(v) => `${v.toFixed(2)} s`} onChange={(v) => set("duration", v, false)} /></Field>
          {color}
        </>
      );
    case "ripple":
      return (
        <>
          {speed}
          <Field label="Ring width"><Slider value={effect.width} min={0.03} max={0.4} step={0.01} format={pct} onChange={(v) => set("width", v, false)} /></Field>
          {color}
        </>
      );
    case "starlight":
      return (
        <>
          {speed}
          <Field label="Density"><Slider value={effect.density} min={0.05} max={1} step={0.01} format={pct} onChange={(v) => set("density", v, false)} /></Field>
          {colors}
        </>
      );
    case "fire":
      return (
        <>
          {speed}
          <Field label="Intensity"><Slider value={effect.intensity} min={0.2} max={1.5} step={0.01} format={pct} onChange={(v) => set("intensity", v, false)} /></Field>
        </>
      );
    case "wheel":
      return (
        <>
          {speed}
          <Field label="Rotation">
            <Select<Rotation> value={effect.rotation} options={[{ value: "clockwise", label: "Clockwise" }, { value: "counterclockwise", label: "Anticlockwise" }]} onChange={(v) => set("rotation", v)} width={220} />
          </Field>
          {colors}
        </>
      );
    case "rain":
      return (
        <>
          {speed}
          <Field label="Density"><Slider value={effect.density} min={0.05} max={1} step={0.01} format={pct} onChange={(v) => set("density", v, false)} /></Field>
          {colors}
        </>
      );
    case "snake":
      return (
        <>
          {speed}
          <Field label="Length"><Slider value={effect.length} min={0.05} max={0.8} step={0.01} format={pct} onChange={(v) => set("length", v, false)} /></Field>
          {colors}
        </>
      );
    case "paint":
      return (
        <p className="muted small">
          {Object.keys(effect.colors).length} keys painted. Use the Paint and Erase tools on the keyboard above. Unpainted keys show the layers below.
        </p>
      );
  }
}
