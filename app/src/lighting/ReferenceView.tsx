// The calibration reference window: nothing but the colour (or gradient) the wizard asks for,
// full screen on the chosen display. Click or Esc hides it.
import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { calApi, type ReferencePattern } from "./calibration";

export function ReferenceView() {
  const [p, setP] = useState<ReferencePattern | null>(null);
  useEffect(() => {
    calApi.referencePattern().then((x) => x && setP(x)).catch(() => {});
    let un: (() => void) | undefined;
    let gone = false;
    listen<ReferencePattern>("reference-pattern", (e) => setP(e.payload)).then((u) => (gone ? u() : (un = u)));
    const key = (e: KeyboardEvent) => e.key === "Escape" && calApi.referenceHide().catch(() => {});
    window.addEventListener("keydown", key);
    return () => { gone = true; un?.(); window.removeEventListener("keydown", key); };
  }, []);
  const background = !p ? "#000" : p.kind === "solid" ? p.color : `linear-gradient(90deg, ${p.colors.join(", ")})`;
  return <div className="reference" style={{ background }} onClick={() => calApi.referenceHide().catch(() => {})} />;
}
