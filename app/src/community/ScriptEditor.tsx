// Settings of a community effect layer, built from the parameters its package declares
// (effect.json › params). Used by the lighting editors for "script" layers.
import { useMemo, type ReactNode } from "react";
import { ColorPicker, GradientEditor } from "../components/ColorPicker";
import { BubbleSlider, PillSwitch, Select, Toggle } from "../components/Controls";
import type { Effect, Hex, ScriptEffect, ScriptValue } from "../lighting/api";
import { compileEffect } from "./Preview";
import type { EffectEntry, ParamDef } from "./api";
import { useCommunityEffects } from "./state";

/** The installed effect a layer came from (by package and name), if it is installed. */
export function useEffectEntry(e: ScriptEffect): EffectEntry | undefined {
  const all = useCommunityEffects();
  return all.find((x) => x.package === e.package && x.name === e.name) ?? all.find((x) => x.package === e.package);
}

/** A layer for an installed community effect, with every setting at its default. */
export function scriptEffect(entry: EffectEntry): Effect {
  return { type: "script", package: entry.package, name: entry.name, source: entry.source, params: Object.fromEntries(entry.params.map((p) => [p.id, p.default])) };
}

function ParamControl({ def, value, onChange }: { def: ParamDef; value: ScriptValue | undefined; onChange: (v: ScriptValue, commit?: boolean) => void }) {
  switch (def.type) {
    case "number": {
      const step = def.step ?? (def.max - def.min) / 100;
      const digits = step >= 1 ? 0 : step >= 0.1 ? 1 : 2;
      return <BubbleSlider value={typeof value === "number" ? value : def.default} min={def.min} max={def.max} step={step} onChange={(v) => onChange(v, false)} format={(v) => v.toFixed(digits)} />;
    }
    case "color": return <ColorPicker value={typeof value === "string" ? value : def.default} onChange={(c) => onChange(c, false)} />;
    case "palette": return <GradientEditor colors={Array.isArray(value) ? value : def.default} onChange={(c, commit) => onChange(c as Hex[], commit)} min={1} max={16} />;
    case "toggle": return <Toggle checked={typeof value === "boolean" ? value : def.default} onChange={(v) => onChange(v)} />;
    case "choice": {
      const v = typeof value === "number" ? value : def.default;
      return def.options.length <= 4
        ? <PillSwitch items={def.options.map((o) => ({ id: String(o.value), label: o.label }))} value={String(v)} onChange={(x) => onChange(Number(x))} />
        : <Select value={v} width={220} options={def.options.map((o) => ({ value: o.value, label: o.label }))} onChange={(x) => onChange(x)} />;
    }
  }
}

type ScriptLayerEffect = Extract<Effect, { type: "script" }>;

export function ScriptSettings({ effect, onChange, Prop }: {
  effect: ScriptLayerEffect;
  onChange: (e: ScriptLayerEffect, commit?: boolean) => void;
  Prop: (p: { label: string; children: ReactNode }) => ReactNode;
}) {
  const entry = useEffectEntry(effect);
  const error = useMemo(() => compileEffect(effect.source, effect.params).error, [effect.source, effect.params]);
  const set = (id: string, v: ScriptValue, commit = true) => onChange({ ...effect, params: { ...effect.params, [id]: v } }, commit);
  return (
    <>
      {entry?.description && <p className="muted small">{entry.description}</p>}
      {entry ? entry.params.map((p) => (
        <Prop key={p.id} label={p.label}>
          <ParamControl def={p} value={effect.params[p.id]} onChange={(v, commit) => set(p.id, v, commit)} />
          {p.help && <span className="muted small">{p.help}</span>}
        </Prop>
      )) : (
        <p className="muted small">{effect.package ? `Install ${effect.package} from Community to change this effect's settings. It keeps running with the values it was saved with.` : "This effect came with a profile; its settings are kept as they are."}</p>
      )}
      {error && <p className="muted small">This effect does not compile ({error}); the layer stays dark.</p>}
      <p className="muted small">Community effect{effect.package ? ` from ${effect.package}` : ""}. It runs in Peripheral Studio's effect sandbox and cannot reach your files, the network or the device.</p>
    </>
  );
}

/** "Reset effect settings" for any layer: community effects go back to their package's defaults
 *  (or stay as they are when the package is not installed). */
export function resetEffect(effect: Effect, entries: EffectEntry[], fallback: (t: Effect["type"]) => Effect): Effect {
  if (effect.type !== "script") return fallback(effect.type);
  const entry = entries.find((x) => x.package === effect.package && x.name === effect.name);
  return entry ? scriptEffect(entry) : effect;
}
