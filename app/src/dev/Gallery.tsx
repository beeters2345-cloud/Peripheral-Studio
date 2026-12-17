// Development only (`vite dev` with `?gallery`): every device in the database drawn with the
// same canvases the app uses, at three widths, for checking drawings against reference photos
// and dimensions without hardware. Never part of the production build (main.tsx imports it only
// when import.meta.env.DEV).
import { useMemo, useState } from "react";
import generated from "./devices.generated.json";
import { KeyboardCanvas } from "../devices/KeyboardCanvas";
import { ZoneCanvas } from "../devices/ZoneCanvas";
import type { Layout } from "../types";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Any = any;

const RAINBOW = (n: number) => Array.from({ length: n }, (_, i) => `hsl(${Math.round((i / Math.max(1, n)) * 300)} 90% 55%)`);
const hex = (hsl: string) => {
  const el = document.createElement("canvas").getContext("2d")!;
  el.fillStyle = hsl;
  return el.fillStyle as string;
};

function Drawing({ g, width, lit }: { g: Any; width: number; lit: boolean }) {
  const layout = g.layout as Layout;
  const colors = useMemo(() => (lit ? RAINBOW(layout.led_slots).map(hex) : undefined), [lit, layout.led_slots]);
  if (layout.art?.kind === "keyboard") return <KeyboardCanvas layout={layout} chassis="definition" width={width} colors={colors} labels label={g.model} />;
  return <div style={{ width }}><ZoneCanvas layout={layout} colors={colors} label={g.model} /></div>;
}

export function Gallery() {
  const [filter, setFilter] = useState(new URLSearchParams(location.search).get("gallery") ?? "");
  const [lit, setLit] = useState(true);
  const list = (generated as Any[]).filter((g) => g.layout && `${g.vendor} ${g.model} ${g.id}`.toLowerCase().includes(filter.toLowerCase()));
  return (
    <div style={{ padding: 24, overflow: "auto", height: "100vh", background: "var(--bg)" }}>
      <div className="row" style={{ gap: 12, marginBottom: 16 }}>
        <strong>Device drawings (development)</strong>
        <input className="input" placeholder="Filter" value={filter} onChange={(e) => setFilter(e.target.value)} style={{ width: 240 }} />
        <label className="row"><input type="checkbox" checked={lit} onChange={(e) => setLit(e.target.checked)} /> LED order (red → violet)</label>
        <span className="muted">{list.length} drawings</span>
      </div>
      {list.map((g) => (
        <section key={g.id} data-device={g.id} style={{ marginBottom: 32 }}>
          <div className="row" style={{ gap: 12 }}>
            <strong>{g.vendor} {g.model}</strong>
            <span className="muted">{g.id} · {g.status} · drawing {g.layout.art?.accuracy ?? "adapter"} · {g.layout.keys.length} {g.kind === "keyboard" ? "keys" : "LEDs"}</span>
          </div>
          <div className="row" style={{ gap: 24, alignItems: "flex-start", marginTop: 8 }}>
            {(g.kind === "keyboard" ? [900, 560] : g.kind === "mousepad" ? [520, 300] : [220, 140, 90]).map((w) => <Drawing key={w} g={g} width={w} lit={lit} />)}
          </div>
        </section>
      ))}
    </div>
  );
}
