// CAPS LOCK INDICATOR card on the F75 Lighting page.
//
// The F75's Caps Lock light is the firmware's: Windows sets the standard keyboard LED report and
// the keyboard lights the Caps Lock key itself. Its official app never reads the Caps Lock state.
// While Peripheral Studio streams live frames (Chroma Studio effects, Ambient Awareness), those
// frames set the colour of every key, including Caps Lock, which can hide the firmware's
// indicator. So while streaming, Peripheral Studio draws the indicator itself on the Caps Lock
// key's LED, from the Windows Caps Lock state, above every effect. When the keyboard runs its own
// effects nothing is streamed and the firmware's behaviour is left alone. No new keyboard command
// is used: the indicator is one more colour in the live frames already being sent.
import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Card } from "../components/Blocks";
import { ColorDropdown } from "../components/ColorPicker";
import { BubbleSlider, Toggle } from "../components/Controls";
import { api, DEFAULT_CAPS, type CapsIndicator } from "./api";
import { useLighting } from "./state";

/** The Windows Caps Lock state, live (an event from the core; no polling here). */
export function useCapsLock(backend: boolean) {
  const [on, setOn] = useState<boolean | null>(null);
  useEffect(() => {
    if (!backend) return;
    let live = true;
    let off: (() => void) | undefined;
    api.capsLock().then((v) => live && setOn(v)).catch(() => {});
    listen<boolean>("caps-lock", (e) => live && setOn(e.payload)).then((u) => { if (live) off = u; else u(); });
    return () => { live = false; off?.(); };
  }, [backend]);
  return on;
}

export function CapsCard() {
  const L = useLighting();
  const caps = useCapsLock(L.backend);
  const c: CapsIndicator = L.settings?.caps_indicator ?? DEFAULT_CAPS;
  const set = (p: Partial<CapsIndicator>) => L.setCapsIndicator({ ...c, ...p });
  const streaming = L.source === "studio" || L.status?.state === "streaming";

  let where: string;
  if (!c.enabled) where = "Off. While Peripheral Studio streams lighting, the Caps Lock key shows the effect like every other key.";
  else if (streaming) where = "Active: the effect is streamed, so Peripheral Studio lights the Caps Lock key while Caps Lock is on, above the effect, and gives the key back to the effect when it is off.";
  else where = "Standing by: the keyboard is running its own effect, so its firmware shows Caps Lock as it always has. This indicator takes over while Chroma Studio effects or Ambient Awareness are streamed.";

  return (
    <Card title="Caps Lock indicator"
      help="Shows Caps Lock on the Caps Lock key while Peripheral Studio streams lighting to the keyboard. It follows Windows' Caps Lock state; the keyboard's own indicator is never changed."
      extra={<Toggle checked={c.enabled} disabled={!L.backend || !L.settings} onChange={(enabled) => set({ enabled })} />}>
      <div className="capsstate" aria-live="polite">
        <span className={`capskey${caps ? " on" : ""}`} style={caps && c.enabled ? { ["--caps" as string]: c.color } : undefined}>Caps</span>
        <span>{caps === null ? (L.backend ? "Reading Caps Lock…" : "No core: Caps Lock unknown") : `Caps Lock is ${caps ? "on" : "off"} in Windows`}</span>
      </div>
      <p className="card-desc">{where}</p>
      {c.enabled && (
        <>
          <div className="prop">
            <span className="prop-label">Indicator colour</span>
            <ColorDropdown value={c.color} onChange={(color) => set({ color })} label="Indicator colour" />
          </div>
          <div className="prop">
            <span className="prop-label">Indicator brightness</span>
            <BubbleSlider value={Math.round(c.brightness * 100)} min={10} max={100} onChange={(v) => set({ brightness: v / 100 })} format={(v) => `${v}%`} />
          </div>
        </>
      )}
    </Card>
  );
}
